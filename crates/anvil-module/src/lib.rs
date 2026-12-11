//! Typed, source-level module contract for trusted Anvil distributions.
//!
//! Modules are compiled in and registered explicitly. They are not runtime
//! plugins and there is no stable Rust ABI.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::sync::Arc;

pub use anvil_api::ModuleId;
use anvil_session::command::{COMMANDS, CommandId, CommandSpec};

pub mod desktop;
pub mod git;
pub mod language;
pub mod tool;
pub mod workspace_index;

use desktop::DesktopService;
use git::GitService;
use language::LanguageToolingService;
use workspace_index::WorkspaceIndexService;

/// Frozen contract version; bump only for a breaking module API change.
pub const CONTRACT_VERSION: u32 = 1;

/// Inclusive range of module contract versions supported by a module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContractRange {
    pub min: u32,
    pub max: u32,
}

impl ContractRange {
    pub const fn new(min: u32, max: u32) -> Self {
        Self { min, max }
    }

    pub const fn current() -> Self {
        Self::new(CONTRACT_VERSION, CONTRACT_VERSION)
    }

    pub const fn supports(self, version: u32) -> bool {
        self.min <= version && version <= self.max
    }
}

/// Declarative metadata supplied by a module.
#[derive(Clone, Copy, Debug)]
pub struct ModuleMetadata {
    pub id: ModuleId,
    pub name: &'static str,
    pub contract: ContractRange,
    pub commands: &'static [CommandSpec],
}

/// One module compiled into a distribution.
pub trait Module {
    fn metadata(&self) -> ModuleMetadata;

    /// Register services or extension points that are not declared by metadata.
    ///
    /// Metadata commands are registered by [`ModuleRegistry::register`] before
    /// this hook runs. Returning an error rolls back the module and every
    /// command it registered.
    fn register(&self, _registry: &mut ModuleRegistry) -> Result<(), ModuleError> {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModuleError {
    InvalidId(ModuleId),
    ContractMismatch {
        module: ModuleId,
        required: ContractRange,
    },
    DuplicateModule(ModuleId),
    InvalidCommand {
        module: ModuleId,
        command: CommandId,
        reason: &'static str,
    },
    DuplicateCommand(CommandId),
    KernelCommand(CommandId),
    Registration {
        module: ModuleId,
        message: String,
    },
}

impl fmt::Display for ModuleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(module) => {
                write!(formatter, "invalid module id: {}", module.as_str())
            }
            Self::ContractMismatch { module, required } => write!(
                formatter,
                "module {} requires contract {}..={} but this binary provides {}",
                module.as_str(),
                required.min,
                required.max,
                CONTRACT_VERSION
            ),
            Self::DuplicateModule(module) => {
                write!(formatter, "duplicate module id: {}", module.as_str())
            }
            Self::InvalidCommand {
                module,
                command,
                reason,
            } => write!(
                formatter,
                "module {} command {}: {}",
                module.as_str(),
                command.as_str(),
                reason
            ),
            Self::DuplicateCommand(command) => {
                write!(formatter, "duplicate command id: {}", command.as_str())
            }
            Self::KernelCommand(command) => {
                write!(
                    formatter,
                    "module command shadows kernel command: {}",
                    command.as_str()
                )
            }
            Self::Registration { module, message } => {
                write!(
                    formatter,
                    "module {} registration failed: {}",
                    module.as_str(),
                    message
                )
            }
        }
    }
}

impl std::error::Error for ModuleError {}

/// Registry owned by a composition crate.
#[derive(Default)]
pub struct ModuleRegistry {
    modules: BTreeMap<ModuleId, ModuleMetadata>,
    commands: HashMap<CommandId, (&'static CommandSpec, ModuleId)>,
    registering: Option<ModuleId>,
    git_service: Option<Arc<dyn GitService>>,
    git_service_owner: Option<ModuleId>,
    workspace_index_service: Option<Arc<dyn WorkspaceIndexService>>,
    workspace_index_owner: Option<ModuleId>,
    desktop_service: Option<Arc<dyn DesktopService>>,
    desktop_service_owner: Option<ModuleId>,
    language_tooling_service: Option<Arc<dyn LanguageToolingService>>,
    language_tooling_owner: Option<ModuleId>,
}

impl ModuleRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<M: Module>(&mut self, module: &M) -> Result<(), ModuleError> {
        let metadata = module.metadata();
        let id = metadata.id;
        if !id.is_valid() {
            return Err(ModuleError::InvalidId(id));
        }
        if !metadata.contract.supports(CONTRACT_VERSION) {
            return Err(ModuleError::ContractMismatch {
                module: id,
                required: metadata.contract,
            });
        }
        if self.modules.contains_key(&id) {
            return Err(ModuleError::DuplicateModule(id));
        }
        let mut pending = BTreeSet::new();
        for spec in metadata.commands {
            if !pending.insert(spec.id.as_str()) {
                return Err(ModuleError::DuplicateCommand(spec.id));
            }
            self.validate_command(id, spec)?;
        }
        self.modules.insert(id, metadata);
        for spec in metadata.commands {
            self.commands.insert(spec.id, (spec, id));
        }
        self.registering = Some(id);
        let registration = module.register(self);
        self.registering = None;
        if let Err(error) = registration {
            self.modules.remove(&id);
            self.commands.retain(|_, (_, owner)| *owner != id);
            if self.git_service_owner == Some(id) {
                self.git_service = None;
                self.git_service_owner = None;
            }
            if self.workspace_index_owner == Some(id) {
                self.workspace_index_service = None;
                self.workspace_index_owner = None;
            }
            if self.desktop_service_owner == Some(id) {
                self.desktop_service = None;
                self.desktop_service_owner = None;
            }
            if self.language_tooling_owner == Some(id) {
                self.language_tooling_service = None;
                self.language_tooling_owner = None;
            }
            return Err(ModuleError::Registration {
                module: id,
                message: error.to_string(),
            });
        }
        Ok(())
    }

    /// Register an additional command from inside [`Module::register`].
    ///
    /// The owning module is the module currently being registered. A module
    /// cannot add a command for another module's namespace.
    pub fn add_command(&mut self, spec: &'static CommandSpec) -> Result<(), ModuleError> {
        let Some(module) = self.registering else {
            return Err(ModuleError::Registration {
                module: ModuleId::new("unknown"),
                message: "add_command is only valid during module registration".to_owned(),
            });
        };
        self.validate_command(module, spec)?;
        self.commands.insert(spec.id, (spec, module));
        Ok(())
    }

    /// Register the typed Git service from inside [`Module::register`].
    pub fn set_git_service(&mut self, service: Arc<dyn GitService>) -> Result<(), ModuleError> {
        let Some(module) = self.registering else {
            return Err(ModuleError::Registration {
                module: ModuleId::new("unknown"),
                message: "set_git_service is only valid during module registration".to_owned(),
            });
        };
        if self.git_service.is_some() {
            return Err(ModuleError::Registration {
                module,
                message: "a Git service is already registered".to_owned(),
            });
        }
        self.git_service = Some(service);
        self.git_service_owner = Some(module);
        Ok(())
    }

    pub fn git_service(&self) -> Option<Arc<dyn GitService>> {
        self.git_service.clone()
    }

    pub fn set_workspace_index_service(
        &mut self,
        service: Arc<dyn WorkspaceIndexService>,
    ) -> Result<(), ModuleError> {
        let Some(module) = self.registering else {
            return Err(ModuleError::Registration {
                module: ModuleId::new("unknown"),
                message: "set_workspace_index_service is only valid during module registration"
                    .to_owned(),
            });
        };
        if self.workspace_index_service.is_some() {
            return Err(ModuleError::Registration {
                module,
                message: "a workspace index service is already registered".to_owned(),
            });
        }
        self.workspace_index_service = Some(service);
        self.workspace_index_owner = Some(module);
        Ok(())
    }

    pub fn workspace_index_service(&self) -> Option<Arc<dyn WorkspaceIndexService>> {
        self.workspace_index_service.clone()
    }

    /// Register the typed desktop service from inside [`Module::register`].
    pub fn set_desktop_service(
        &mut self,
        service: Arc<dyn DesktopService>,
    ) -> Result<(), ModuleError> {
        let Some(module) = self.registering else {
            return Err(ModuleError::Registration {
                module: ModuleId::new("unknown"),
                message: "set_desktop_service is only valid during module registration".to_owned(),
            });
        };
        if self.desktop_service.is_some() {
            return Err(ModuleError::Registration {
                module,
                message: "a desktop service is already registered".to_owned(),
            });
        }
        self.desktop_service = Some(service);
        self.desktop_service_owner = Some(module);
        Ok(())
    }

    pub fn desktop_service(&self) -> Option<Arc<dyn DesktopService>> {
        self.desktop_service.clone()
    }

    /// Register the typed language-tooling service from inside [`Module::register`].
    pub fn set_language_tooling_service(
        &mut self,
        service: Arc<dyn LanguageToolingService>,
    ) -> Result<(), ModuleError> {
        let Some(module) = self.registering else {
            return Err(ModuleError::Registration {
                module: ModuleId::new("unknown"),
                message: "set_language_tooling_service is only valid during module registration"
                    .to_owned(),
            });
        };
        if self.language_tooling_service.is_some() {
            return Err(ModuleError::Registration {
                module,
                message: "a language-tooling service is already registered".to_owned(),
            });
        }
        self.language_tooling_service = Some(service);
        self.language_tooling_owner = Some(module);
        Ok(())
    }

    pub fn language_tooling_service(&self) -> Option<Arc<dyn LanguageToolingService>> {
        self.language_tooling_service.clone()
    }

    pub fn contains(&self, module: ModuleId) -> bool {
        self.modules.contains_key(&module)
    }

    pub fn command_owner(&self, command: &str) -> Option<ModuleId> {
        self.commands
            .iter()
            .find_map(|(id, (_, owner))| (id.as_str() == command).then_some(*owner))
    }

    pub fn command(&self, command: &str) -> Option<&'static CommandSpec> {
        self.commands
            .iter()
            .find_map(|(id, (spec, _))| (id.as_str() == command).then_some(*spec))
    }

    pub fn modules(&self) -> impl Iterator<Item = ModuleId> + '_ {
        self.modules.keys().copied()
    }

    fn validate_command(
        &self,
        module: ModuleId,
        spec: &'static CommandSpec,
    ) -> Result<(), ModuleError> {
        let command = spec.id;
        let prefix = format!("{}.", module.as_str());
        if !command.as_str().starts_with(&prefix) {
            return Err(ModuleError::InvalidCommand {
                module,
                command,
                reason: "command id must start with the module id",
            });
        }
        if spec.contexts.is_empty() {
            return Err(ModuleError::InvalidCommand {
                module,
                command,
                reason: "command must declare at least one context",
            });
        }
        if COMMANDS.iter().any(|kernel| kernel.id == command) {
            return Err(ModuleError::KernelCommand(command));
        }
        if self.commands.contains_key(&command) {
            return Err(ModuleError::DuplicateCommand(command));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anvil_session::command::{CommandContext, CommandId};

    const COMMANDS: &[CommandSpec] = &[CommandSpec {
        id: CommandId::new("official.demo.run"),
        contexts: &[CommandContext::Normal],
    }];

    struct Demo;
    impl Module for Demo {
        fn metadata(&self) -> ModuleMetadata {
            ModuleMetadata {
                id: ModuleId::new("official.demo"),
                name: "Demo",
                contract: ContractRange::current(),
                commands: COMMANDS,
            }
        }
    }

    const BROKEN_COMMANDS: &[CommandSpec] = &[CommandSpec {
        id: CommandId::new("official.broken.run"),
        contexts: &[CommandContext::Normal],
    }];

    struct Broken;
    impl Module for Broken {
        fn metadata(&self) -> ModuleMetadata {
            ModuleMetadata {
                id: ModuleId::new("official.broken"),
                name: "Broken",
                contract: ContractRange::current(),
                commands: BROKEN_COMMANDS,
            }
        }

        fn register(&self, _registry: &mut ModuleRegistry) -> Result<(), ModuleError> {
            Err(ModuleError::Registration {
                module: ModuleId::new("official.broken"),
                message: "no".to_owned(),
            })
        }
    }

    #[test]
    fn registers_a_valid_module_and_command() {
        let mut registry = ModuleRegistry::new();
        registry.register(&Demo).expect("register");
        assert!(registry.contains(ModuleId::new("official.demo")));
        assert_eq!(
            registry.command_owner("official.demo.run"),
            Some(ModuleId::new("official.demo"))
        );
    }

    struct Future;
    impl Module for Future {
        fn metadata(&self) -> ModuleMetadata {
            ModuleMetadata {
                id: ModuleId::new("official.future"),
                name: "Future",
                contract: ContractRange::new(2, 3),
                commands: &[],
            }
        }
    }

    const EXTRA_COMMANDS: &[CommandSpec] = &[CommandSpec {
        id: CommandId::new("official.extra.run"),
        contexts: &[CommandContext::Normal, CommandContext::Pending],
    }];

    struct Extra;
    impl Module for Extra {
        fn metadata(&self) -> ModuleMetadata {
            ModuleMetadata {
                id: ModuleId::new("official.extra"),
                name: "Extra",
                contract: ContractRange::current(),
                commands: &[],
            }
        }

        fn register(&self, registry: &mut ModuleRegistry) -> Result<(), ModuleError> {
            registry.add_command(&EXTRA_COMMANDS[0])
        }
    }

    struct Impostor;
    impl Module for Impostor {
        fn metadata(&self) -> ModuleMetadata {
            ModuleMetadata {
                id: ModuleId::new("official.impostor"),
                name: "Impostor",
                contract: ContractRange::current(),
                commands: &[],
            }
        }

        fn register(&self, registry: &mut ModuleRegistry) -> Result<(), ModuleError> {
            registry.add_command(&EXTRA_COMMANDS[0])
        }
    }

    #[test]
    fn add_command_keeps_the_spec_and_current_module_owner() {
        let mut registry = ModuleRegistry::new();
        registry.register(&Extra).expect("register");
        let spec = registry.command("official.extra.run").expect("command");
        assert_eq!(spec.contexts.len(), 2);
        assert_eq!(
            registry.command_owner("official.extra.run"),
            Some(ModuleId::new("official.extra"))
        );

        let standalone = ModuleRegistry::new();
        let mut standalone = standalone;
        assert!(standalone.add_command(&EXTRA_COMMANDS[0]).is_err());
    }

    #[test]
    fn add_command_rejects_another_module_namespace_and_rolls_back() {
        let mut registry = ModuleRegistry::new();
        assert!(registry.register(&Impostor).is_err());
        assert!(!registry.contains(ModuleId::new("official.impostor")));
        assert_eq!(registry.command_owner("official.extra.run"), None);
    }

    #[test]
    fn rejects_invalid_ids_and_contract_versions() {
        assert!(!ModuleId::new("invalid").is_valid());
        assert!(!ModuleId::new("Vendor.Name").is_valid());
        assert!(!ContractRange::new(2, 3).supports(1));
        assert!(ContractRange::new(2, 3).supports(2));

        let mut registry = ModuleRegistry::new();
        assert!(matches!(
            registry.register(&Future),
            Err(ModuleError::ContractMismatch { .. })
        ));
    }

    #[test]
    fn rejects_duplicate_module_and_command_ids() {
        let mut registry = ModuleRegistry::new();
        registry.register(&Demo).unwrap();
        assert!(matches!(
            registry.register(&Demo),
            Err(ModuleError::DuplicateModule(_))
        ));

        const COLLISION_COMMANDS: &[CommandSpec] = &[
            CommandSpec {
                id: CommandId::new("official.collision.run"),
                contexts: &[CommandContext::Normal],
            },
            CommandSpec {
                id: CommandId::new("official.collision.run"),
                contexts: &[CommandContext::Normal],
            },
        ];

        struct Collision;
        impl Module for Collision {
            fn metadata(&self) -> ModuleMetadata {
                ModuleMetadata {
                    id: ModuleId::new("official.collision"),
                    name: "Collision",
                    contract: ContractRange::current(),
                    commands: COLLISION_COMMANDS,
                }
            }
        }
        assert!(matches!(
            registry.register(&Collision),
            Err(ModuleError::DuplicateCommand(_))
        ));
    }

    #[test]
    fn rejects_kernel_command_shadowing() {
        const SHADOW_COMMANDS: &[CommandSpec] = &[CommandSpec {
            id: CommandId::new("lsp.hover"),
            contexts: &[CommandContext::Normal],
        }];

        struct Shadow;
        impl Module for Shadow {
            fn metadata(&self) -> ModuleMetadata {
                ModuleMetadata {
                    id: ModuleId::new("official.shadow"),
                    name: "Shadow",
                    contract: ContractRange::current(),
                    commands: SHADOW_COMMANDS,
                }
            }
        }
        // A kernel id cannot satisfy the module prefix, so it fails instead of
        // becoming a silent shadow.
        let mut registry = ModuleRegistry::new();
        assert!(matches!(
            registry.register(&Shadow),
            Err(ModuleError::InvalidCommand { .. })
        ));
    }

    #[test]
    fn failed_registration_rolls_back_commands() {
        let mut registry = ModuleRegistry::new();
        assert!(registry.register(&Broken).is_err());
        assert!(!registry.contains(ModuleId::new("official.broken")));
        assert_eq!(registry.command_owner("official.broken.run"), None);
    }
    struct FakeDesktop;

    impl desktop::DesktopService for FakeDesktop {
        fn open_url(&self, _url: &str) -> Result<(), desktop::DesktopError> {
            Ok(())
        }
    }

    struct Desktop;

    impl Module for Desktop {
        fn metadata(&self) -> ModuleMetadata {
            ModuleMetadata {
                id: ModuleId::new("official.desktop"),
                name: "Desktop",
                contract: ContractRange::current(),
                commands: &[],
            }
        }

        fn register(&self, registry: &mut ModuleRegistry) -> Result<(), ModuleError> {
            registry.set_desktop_service(Arc::new(FakeDesktop))
        }
    }

    #[test]
    fn registers_the_desktop_service() {
        let mut registry = ModuleRegistry::new();
        registry.register(&Desktop).expect("register");
        assert!(registry.desktop_service().is_some());
    }

    struct BrokenDesktop;

    impl Module for BrokenDesktop {
        fn metadata(&self) -> ModuleMetadata {
            ModuleMetadata {
                id: ModuleId::new("official.desktop-broken"),
                name: "Broken Desktop",
                contract: ContractRange::current(),
                commands: &[],
            }
        }

        fn register(&self, registry: &mut ModuleRegistry) -> Result<(), ModuleError> {
            registry.set_desktop_service(Arc::new(FakeDesktop))?;
            Err(ModuleError::Registration {
                module: ModuleId::new("official.desktop-broken"),
                message: "no".to_owned(),
            })
        }
    }

    #[test]
    fn failed_desktop_registration_rolls_back_the_service() {
        let mut registry = ModuleRegistry::new();
        assert!(registry.register(&BrokenDesktop).is_err());
        assert!(registry.desktop_service().is_none());
    }

    struct FakeLanguageTooling;

    impl language::LanguageToolingService for FakeLanguageTooling {
        fn server_for(&self, _path: &std::path::Path) -> Option<language::LanguageServerSpec> {
            None
        }
    }

    struct LanguageTooling;

    impl Module for LanguageTooling {
        fn metadata(&self) -> ModuleMetadata {
            ModuleMetadata {
                id: ModuleId::new("official.language-tooling"),
                name: "Language Tooling",
                contract: ContractRange::current(),
                commands: &[],
            }
        }

        fn register(&self, registry: &mut ModuleRegistry) -> Result<(), ModuleError> {
            registry.set_language_tooling_service(Arc::new(FakeLanguageTooling))
        }
    }

    struct LanguageToolingTwo;

    impl Module for LanguageToolingTwo {
        fn metadata(&self) -> ModuleMetadata {
            ModuleMetadata {
                id: ModuleId::new("official.language-tooling-two"),
                name: "Language Tooling Two",
                contract: ContractRange::current(),
                commands: &[],
            }
        }

        fn register(&self, registry: &mut ModuleRegistry) -> Result<(), ModuleError> {
            registry.set_language_tooling_service(Arc::new(FakeLanguageTooling))
        }
    }

    #[test]
    fn registers_the_language_tooling_service() {
        let mut registry = ModuleRegistry::new();
        registry.register(&LanguageTooling).expect("register");
        assert!(registry.language_tooling_service().is_some());
    }

    #[test]
    fn rejects_a_second_language_service_without_replacing_the_first() {
        let mut registry = ModuleRegistry::new();
        registry.register(&LanguageTooling).expect("first");
        let error = registry.register(&LanguageToolingTwo).expect_err("second");
        assert!(error.to_string().contains("already registered"), "{error}");
        assert!(registry.language_tooling_service().is_some());
    }
}
