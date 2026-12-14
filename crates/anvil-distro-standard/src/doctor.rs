//! Environment and installed-layout diagnostics for `anvil doctor`.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use crate::sandbox::{self, SandboxProfile, SandboxReport};
use crate::{Distribution, RunError};

use anvil_tui_theme::theme::ColorProfile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DoctorProfileChoice {
    Auto,
    Dev,
    Installed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DoctorProfile {
    Dev,
    Installed,
}

impl DoctorProfile {
    fn as_str(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Installed => "installed",
        }
    }
}

impl DoctorProfileChoice {
    fn resolve(self) -> DoctorProfile {
        match self {
            Self::Dev => DoctorProfile::Dev,
            Self::Installed => DoctorProfile::Installed,
            Self::Auto if installed_layout_root().is_some() => DoctorProfile::Installed,
            Self::Auto => DoctorProfile::Dev,
        }
    }
}

fn installed_layout_root() -> Option<PathBuf> {
    let executable = env::current_exe().ok()?;
    let bin = executable.parent()?;
    if bin.file_name().and_then(|name| name.to_str()) != Some("bin") {
        return None;
    }
    let prefix = bin.parent()?;
    prefix
        .join("share/anvil")
        .is_dir()
        .then(|| prefix.to_path_buf())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DoctorLevel {
    Ok,
    Warn,
    Error,
}

impl DoctorLevel {
    fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

struct DoctorCheck {
    id: &'static str,
    level: DoctorLevel,
    message: String,
    remediation: String,
}

fn check(
    id: &'static str,
    level: DoctorLevel,
    message: impl Into<String>,
    remediation: impl Into<String>,
) -> DoctorCheck {
    DoctorCheck {
        id,
        level,
        message: message.into(),
        remediation: remediation.into(),
    }
}

pub(super) fn run_doctor(
    distribution: &Distribution,
    json: bool,
    profile_choice: DoctorProfileChoice,
    sandbox_profile: SandboxProfile,
) -> Result<i32, RunError> {
    let profile = profile_choice.resolve();
    let binary_dir = env::current_exe()
        .ok()
        .and_then(|executable| executable.parent().map(Path::to_path_buf));
    let sandbox = sandbox::probe(sandbox_profile, binary_dir.as_deref());
    let checks = doctor_checks(profile, binary_dir.as_deref(), &sandbox);
    let errors = checks
        .iter()
        .filter(|check| check.level == DoctorLevel::Error)
        .count();
    let exit_code = doctor_exit_code(&checks);
    if json {
        println!(
            "{}",
            doctor_json(distribution, profile, &sandbox, &checks, exit_code == 0)
        );
    } else {
        println!("{} doctor ({})", distribution.name, profile.as_str());
        for check in &checks {
            println!(
                "{:<5} {:<16} {}",
                check.level.as_str(),
                check.id,
                check.message
            );
            if !check.remediation.is_empty() {
                println!("      remediation: {}", check.remediation);
            }
        }
        println!();
        if errors > 0 {
            println!("{errors} error(s); fix the failing checks before using Anvil.");
        } else {
            println!("installation checks passed.");
        }
    }
    Ok(exit_code)
}

fn doctor_exit_code(checks: &[DoctorCheck]) -> i32 {
    usize::from(checks.iter().any(|check| check.level == DoctorLevel::Error)) as i32
}

fn doctor_checks(
    profile: DoctorProfile,
    binary_dir: Option<&Path>,
    sandbox: &SandboxReport,
) -> Vec<DoctorCheck> {
    vec![
        check_workspace(),
        check_gateway(profile, binary_dir),
        check_companion(
            "anvil-exec-runner",
            profile,
            binary_dir,
            profile == DoctorProfile::Installed,
        ),
        check_companion("anvil-plugin-host", profile, binary_dir, false),
        check_companion("anvil-ctl", profile, binary_dir, false),
        check_companion("anvil-mcp", profile, binary_dir, false),
        check_locale(),
        check_colors(),
        check_remote(),
        check_runtime_dir(),
        check_config(),
        check_removed_settings_env(
            env::vars_os()
                .filter_map(|(name, _)| name.into_string().ok())
                .filter(|name| removed_settings_env(name)),
        ),
        check_landlock(sandbox),
        check_sandbox(sandbox),
        check_environment_matrix(sandbox),
        check_lsp(),
        check_lsp_catalog(),
        check_tool_catalog(),
    ]
}

fn check_sandbox(sandbox: &SandboxReport) -> DoctorCheck {
    if let Some(error) = sandbox.policy_error() {
        return check("sandbox", DoctorLevel::Error, error, "");
    }
    if let Some(warning) = sandbox.startup_warning() {
        return check("sandbox", DoctorLevel::Warn, warning, "");
    }
    let message = format!(
        "profile={} plugin: {}; exec: {}; deployment={}",
        sandbox.profile.as_str(),
        sandbox.plugin_summary(),
        sandbox.exec_summary(),
        sandbox.deployment
    );
    check("sandbox", DoctorLevel::Ok, message, "")
}

struct EnvironmentFacts<'a> {
    term: &'a str,
    profile: ColorProfile,
    ssh: bool,
    tmux: bool,
    runtime_dir: bool,
    landlock: bool,
    seccomp: bool,
}

fn check_environment_matrix(sandbox: &SandboxReport) -> DoctorCheck {
    let term = env::var("TERM").unwrap_or_default().to_ascii_lowercase();
    let ssh = ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"]
        .iter()
        .any(|name| env::var_os(name).is_some());
    environment_matrix(EnvironmentFacts {
        term: &term,
        profile: anvil_tui_theme::theme::profile(),
        ssh,
        tmux: env::var_os("TMUX").is_some(),
        runtime_dir: nonempty_env("XDG_RUNTIME_DIR").is_some(),
        landlock: sandbox.landlock_present,
        seccomp: sandbox.seccomp_available,
    })
}

fn environment_matrix(facts: EnvironmentFacts<'_>) -> DoctorCheck {
    let EnvironmentFacts {
        term,
        profile,
        ssh,
        tmux,
        runtime_dir,
        landlock,
        seccomp,
    } = facts;
    let color = profile.as_str();
    let degraded = profile == ColorProfile::Dumb || !landlock || !runtime_dir;
    let remote = if tmux {
        "tmux"
    } else if ssh {
        "ssh"
    } else {
        "local"
    };
    let sandbox = match (landlock, seccomp) {
        (true, true) => "landlock+seccomp",
        (false, true) => "seccomp-fallback",
        _ => "degraded",
    };
    let runtime = if runtime_dir { "set" } else { "fallback" };
    check(
        "environment-matrix",
        if degraded {
            DoctorLevel::Warn
        } else {
            DoctorLevel::Ok
        },
        format!(
            "term={term:?} color={color} remote={remote} sandbox={sandbox} runtime_dir={runtime}"
        ),
        if degraded {
            "run in a supported terminal and provide XDG_RUNTIME_DIR/Landlock where available"
        } else {
            ""
        },
    )
}

fn check_workspace() -> DoctorCheck {
    match env::current_dir() {
        Ok(path) if path.is_dir() => {
            check("workspace", DoctorLevel::Ok, path.display().to_string(), "")
        }
        Ok(path) => check(
            "workspace",
            DoctorLevel::Error,
            format!("not a directory: {}", path.display()),
            "run Anvil from a real workspace directory",
        ),
        Err(error) => check(
            "workspace",
            DoctorLevel::Error,
            error.to_string(),
            "check the current directory permissions",
        ),
    }
}

fn check_gateway(profile: DoctorProfile, binary_dir: Option<&Path>) -> DoctorCheck {
    let path = env::var_os("ANVIL_GATEWAY")
        .map(PathBuf::from)
        .or_else(|| binary_dir.map(|directory| directory.join("anvil-gateway")));
    match path {
        Some(path) => check_binary(
            "gateway",
            profile,
            &path,
            profile == DoctorProfile::Installed,
        ),
        None => check(
            "gateway",
            if profile == DoctorProfile::Installed {
                DoctorLevel::Error
            } else {
                DoctorLevel::Warn
            },
            "cannot locate anvil-gateway",
            "install it beside anvil or set ANVIL_GATEWAY",
        ),
    }
}

fn check_companion(
    id: &'static str,
    profile: DoctorProfile,
    binary_dir: Option<&Path>,
    required: bool,
) -> DoctorCheck {
    let Some(path) = binary_dir.map(|directory| directory.join(id)) else {
        return check(
            id,
            if required {
                DoctorLevel::Error
            } else {
                DoctorLevel::Warn
            },
            "cannot determine the Anvil executable directory",
            "install the complete Anvil release layout",
        );
    };
    check_binary(id, profile, &path, required)
}

fn check_binary(
    id: &'static str,
    profile: DoctorProfile,
    path: &Path,
    required: bool,
) -> DoctorCheck {
    if path.is_file() && is_executable(path) {
        return check(id, DoctorLevel::Ok, path.display().to_string(), "");
    }
    let level = if required {
        DoctorLevel::Error
    } else {
        DoctorLevel::Warn
    };
    let (context, remediation) = match profile {
        DoctorProfile::Dev => (
            "dev target sidecar missing",
            "build the sidecar or use --profile installed for a release layout",
        ),
        DoctorProfile::Installed => (
            "installed sidecar missing",
            "install the complete Anvil release layout",
        ),
    };
    check(
        id,
        level,
        format!("{context}: {}", path.display()),
        remediation,
    )
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|metadata| metadata.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

fn nonempty_env(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

fn check_locale() -> DoctorCheck {
    let Some(locale) = ["LC_ALL", "LC_CTYPE", "LANG"]
        .into_iter()
        .find_map(nonempty_env)
    else {
        return check(
            "locale",
            DoctorLevel::Error,
            "LC_ALL/LC_CTYPE/LANG is unset",
            "export LANG=C.UTF-8",
        );
    };
    let lower = locale.to_ascii_lowercase();
    if lower.contains("utf-8") || lower.contains("utf8") {
        check("locale", DoctorLevel::Ok, locale, "")
    } else {
        check(
            "locale",
            DoctorLevel::Error,
            format!("{locale} is not UTF-8"),
            "export LANG=C.UTF-8 or another UTF-8 locale",
        )
    }
}

fn check_colors() -> DoctorCheck {
    let profile = anvil_tui_theme::theme::profile();
    let term = env::var("TERM").unwrap_or_default().to_ascii_lowercase();
    let colorterm = env::var("COLORTERM")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let message = format!(
        "color profile: {}; TERM={term:?} COLORTERM={colorterm:?}",
        profile.as_str()
    );
    match profile {
        ColorProfile::Dumb => check(
            "truecolor",
            DoctorLevel::Warn,
            message,
            "run in a real terminal; a full-screen TUI needs cursor control",
        ),
        ColorProfile::NoColor
        | ColorProfile::Ansi16
        | ColorProfile::Ansi256
        | ColorProfile::TrueColor => check("truecolor", DoctorLevel::Ok, message, ""),
    }
}

fn check_remote() -> DoctorCheck {
    let ssh = ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"]
        .iter()
        .any(|name| env::var_os(name).is_some());
    check_remote_session(
        ssh,
        &env::var("TERM").unwrap_or_default().to_ascii_lowercase(),
        &env::var("COLORTERM")
            .unwrap_or_default()
            .to_ascii_lowercase(),
        env::var_os("TMUX").is_some(),
    )
}

fn check_remote_session(ssh: bool, term: &str, colorterm: &str, tmux: bool) -> DoctorCheck {
    if !ssh {
        return check("remote", DoctorLevel::Ok, "local session", "");
    }
    let truecolor = colorterm.contains("truecolor")
        || colorterm.contains("24bit")
        || term.contains("direct")
        || term.contains("truecolor");
    let mut notes = Vec::new();
    if term == "dumb" {
        notes.push("TERM=dumb");
    }
    if !truecolor {
        notes.push("COLORTERM was not forwarded");
    }
    if tmux {
        notes.push("inside tmux/screen");
    }
    if notes.is_empty() {
        check(
            "remote",
            DoctorLevel::Ok,
            format!("SSH session; TERM={term:?} COLORTERM={colorterm:?}"),
            "",
        )
    } else {
        check(
            "remote",
            DoctorLevel::Warn,
            format!(
                "SSH session; TERM={term:?} COLORTERM={colorterm:?}; {}",
                notes.join("; ")
            ),
            "use ANVIL_TRUECOLOR=1 or --truecolor=always; configure tmux terminal-features for RGB",
        )
    }
}

fn check_runtime_dir() -> DoctorCheck {
    if let Some(runtime) = nonempty_env("XDG_RUNTIME_DIR") {
        let path = PathBuf::from(runtime).join("anvil");
        if path.exists() && !path.is_dir() {
            return check(
                "runtime-dir",
                DoctorLevel::Error,
                format!("not a directory: {}", path.display()),
                "remove the conflicting path or change XDG_RUNTIME_DIR",
            );
        }
        let level = if path.is_dir() {
            DoctorLevel::Ok
        } else {
            DoctorLevel::Warn
        };
        let state = if level == DoctorLevel::Ok {
            "exists"
        } else {
            "will be created"
        };
        return check(
            "runtime-dir",
            level,
            format!("{} ({state})", path.display()),
            "",
        );
    }
    let Some(home) = nonempty_env("HOME") else {
        return check(
            "runtime-dir",
            DoctorLevel::Error,
            "XDG_RUNTIME_DIR is unset and HOME is unavailable",
            "set XDG_RUNTIME_DIR or HOME",
        );
    };
    let path = PathBuf::from(home).join(".local/state/anvil/runtime/anvil");
    check(
        "runtime-dir",
        DoctorLevel::Warn,
        format!("XDG_RUNTIME_DIR is unset; fallback {}", path.display()),
        "set XDG_RUNTIME_DIR to a private user runtime directory",
    )
}

fn config_path() -> Option<PathBuf> {
    if let Some(path) = nonempty_env("ANVIL_SETTINGS") {
        return Some(PathBuf::from(path));
    }
    if let Some(config) = nonempty_env("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(config).join("anvil/settings.toml"));
    }
    nonempty_env("HOME").map(|home| PathBuf::from(home).join(".config/anvil/settings.toml"))
}

fn check_config() -> DoctorCheck {
    let Some(path) = config_path() else {
        return check(
            "config",
            DoctorLevel::Error,
            "cannot resolve ANVIL_SETTINGS, XDG_CONFIG_HOME, or HOME",
            "set ANVIL_SETTINGS or HOME",
        );
    };
    if path.is_file() {
        check("config", DoctorLevel::Ok, path.display().to_string(), "")
    } else if nonempty_env("ANVIL_SETTINGS").is_some() {
        check(
            "config",
            DoctorLevel::Error,
            format!("ANVIL_SETTINGS does not exist: {}", path.display()),
            "create the file or unset ANVIL_SETTINGS",
        )
    } else {
        check(
            "config",
            DoctorLevel::Warn,
            format!("not found; defaults will be used ({})", path.display()),
            "create the file or run :settings to save defaults",
        )
    }
}

fn check_removed_settings_env(names: impl IntoIterator<Item = String>) -> DoctorCheck {
    let mut names = names.into_iter().collect::<Vec<_>>();
    names.sort();
    names.dedup();
    if names.is_empty() {
        return check(
            "settings-env",
            DoctorLevel::Ok,
            "no removed settings environment overrides",
            "",
        );
    }
    check(
        "settings-env",
        DoctorLevel::Warn,
        format!(
            "removed settings environment overrides are ignored: {}",
            names.join(", ")
        ),
        "set these values in settings.toml or languages.toml",
    )
}

fn removed_settings_env(name: &str) -> bool {
    name == "ANVIL_LSP"
        || matches!(
            name,
            "ANVIL_LSP_RUST"
                | "ANVIL_LSP_GO"
                | "ANVIL_LSP_HASKELL"
                | "ANVIL_LSP_PYTHON"
                | "ANVIL_LSP_TYPESCRIPT"
                | "ANVIL_LSP_CLANGD"
                | "ANVIL_LSP_JAVA"
                | "ANVIL_LSP_LUA"
                | "ANVIL_LSP_JSON"
                | "ANVIL_LSP_YAML"
                | "ANVIL_LSP_SHELL"
                | "ANVIL_LSP_MARKDOWN"
                | "ANVIL_LSP_TOML"
                | "ANVIL_LSP_HTML"
                | "ANVIL_LSP_CSS"
                | "ANVIL_LSP_ZIG"
                | "ANVIL_LSP_LATEX"
                | "ANVIL_LSP_TYPST"
                | "ANVIL_LSP_INLAY_HINTS"
        )
        || name == "ANVIL_SEARCH_CASE_SENSITIVE"
        || name == "ANVIL_KEYMAP_PRESET"
        || name.starts_with("ANVIL_EDITOR_")
        || name.starts_with("ANVIL_COMPLETION_")
}

fn check_landlock(sandbox: &SandboxReport) -> DoctorCheck {
    #[cfg(target_os = "linux")]
    {
        if sandbox.landlock_present {
            return check("landlock", DoctorLevel::Ok, "Landlock is active", "");
        }
        if sandbox.seccomp_available {
            return check(
                "landlock",
                DoctorLevel::Warn,
                "Landlock unavailable; seccomp fallback is active",
                "enable Landlock in the kernel or accept the documented seccomp fallback",
            );
        }
        check(
            "landlock",
            DoctorLevel::Error,
            "neither Landlock nor seccomp is available",
            "use a Linux kernel with Landlock or seccomp",
        )
    }
    #[cfg(not(target_os = "linux"))]
    check(
        "landlock",
        DoctorLevel::Error,
        "Anvil is Linux-first; sandbox checks are unavailable",
        "run Anvil on Linux with Landlock or seccomp",
    )
}

const LSP_TOOLS: &[&str] = &[
    "rust-analyzer",
    "gopls",
    "pyright-langserver",
    "basedpyright-langserver",
    "pylsp",
    "typescript-language-server",
    "vtsls",
    "clangd",
];

const CORE_LSP_GROUPS: usize = 5;

fn check_lsp_catalog() -> DoctorCheck {
    let workspace = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let report = anvil_tui::settings_check(&workspace, false).to_json();
    if let Some(error) = report["error"].as_str() {
        return check(
            "lsp-catalog",
            DoctorLevel::Warn,
            format!("settings check failed: {error}"),
            "fix settings.toml before configuring explicit LSP profiles",
        );
    }
    lsp_catalog_check(&anvil_tui::explicit_lsp_profiles(&workspace))
}

fn lsp_catalog_check(profiles: &[anvil_tui::ExplicitLspProfile]) -> DoctorCheck {
    let missing_executables = profiles
        .iter()
        .filter(|profile| !lsp_executable_exists(&profile.tool))
        .map(|profile| format!("{} ({})", profile.language_id, profile.tool))
        .collect::<Vec<_>>();
    if missing_executables.is_empty() {
        return check(
            "lsp-catalog",
            DoctorLevel::Ok,
            format!(
                "{CORE_LSP_GROUPS} core built-in groups; {} explicit profile(s); \
                 moved profiles are explicit-only",
                profiles.len()
            ),
            "",
        );
    }
    check(
        "lsp-catalog",
        DoctorLevel::Warn,
        format!(
            "{CORE_LSP_GROUPS} core built-in groups; missing explicit executables: {}",
            missing_executables.join(", ")
        ),
        "install the explicit profile executable or update [lsp.profiles]",
    )
}

fn check_lsp() -> DoctorCheck {
    let Some(path) = env::var_os("PATH") else {
        return check(
            "lsp",
            DoctorLevel::Warn,
            "PATH is unset; no language servers can be discovered",
            "put language servers on PATH",
        );
    };
    let mut found = Vec::new();
    for directory in env::split_paths(&path) {
        for tool in LSP_TOOLS {
            let candidate = directory.join(tool);
            if candidate.is_file() && is_executable(&candidate) && !found.contains(tool) {
                found.push(*tool);
            }
        }
    }
    if found.is_empty() {
        check(
            "lsp",
            DoctorLevel::Warn,
            format!(
                "no supported language server found on PATH ({} candidates)",
                LSP_TOOLS.len()
            ),
            "install the language servers you use, for example rust-analyzer or gopls",
        )
    } else {
        let missing = LSP_TOOLS.len().saturating_sub(found.len());
        check(
            "lsp",
            DoctorLevel::Ok,
            format!(
                "found {} server(s): {}; {missing} optional server(s) missing",
                found.len(),
                found.join(", ")
            ),
            "",
        )
    }
}

fn check_tool_catalog() -> DoctorCheck {
    check_tool_catalog_with(anvil_module::tool::TOOL_CATALOG)
}

fn check_tool_catalog_with(catalog: &[anvil_module::tool::ToolSpec]) -> DoctorCheck {
    let count = |kind: anvil_module::tool::ToolKind| {
        catalog.iter().filter(|tool| tool.kind == kind).count()
    };
    let total = catalog.len();
    let required = catalog
        .iter()
        .filter(|tool| tool.requirement == anvil_module::tool::ToolRequirement::Required)
        .collect::<Vec<_>>();
    let mut missing = Vec::new();
    let mut versions = Vec::new();
    for spec in &required {
        let path = match spec.execution {
            anvil_module::tool::ToolExecution::SearchPath => {
                crate::tool_probe::resolve_tool(spec.tool)
            }
            anvil_module::tool::ToolExecution::AbsolutePath => {
                let path = Path::new(spec.tool);
                (path.is_absolute() && path.is_file()).then(|| path.to_path_buf())
            }
        };
        match path {
            None => missing.push(spec.id),
            Some(path) => {
                if let Some(version) = crate::tool_probe::probe_version(spec.tool, &path) {
                    versions.push(format!("{}={version}", spec.id));
                }
            }
        }
    }
    if !missing.is_empty() {
        return check(
            "tool-catalog",
            DoctorLevel::Error,
            format!("required tools missing: {}", missing.join(", ")),
            "install the required tools or adjust the catalog requirement",
        );
    }
    let mut message = format!(
        "{total} declared tools: {} lsp, {} formatter, {} dap, {} test; {} required available",
        count(anvil_module::tool::ToolKind::Lsp),
        count(anvil_module::tool::ToolKind::Formatter),
        count(anvil_module::tool::ToolKind::Dap),
        count(anvil_module::tool::ToolKind::Test),
        required.len(),
    );
    if !versions.is_empty() {
        message.push_str(&format!("; versions: {}", versions.join(", ")));
    }
    check("tool-catalog", DoctorLevel::Ok, message, "")
}

fn lsp_executable_exists(command: &str) -> bool {
    let path = Path::new(command);
    if path.is_absolute() || path.components().count() > 1 {
        path.is_file()
    } else {
        anvil_lsp_client::find_tool_path(&[command]).is_some()
    }
}

fn doctor_json(
    distribution: &Distribution,
    profile: DoctorProfile,
    sandbox: &SandboxReport,
    checks: &[DoctorCheck],
    ok: bool,
) -> String {
    let mut out = String::from("{\"schema_version\":1,\"anvil_version\":\"");
    out.push_str(&json_escape(env!("CARGO_PKG_VERSION")));
    out.push_str("\",\"profile\":\"");
    out.push_str(profile.as_str());
    out.push_str("\",\"distribution\":\"");
    out.push_str(&json_escape(distribution.name));
    out.push_str("\",\"ok\":");
    out.push_str(if ok { "true" } else { "false" });
    out.push_str(",\"sandbox\":");
    out.push_str(&sandbox.to_json());
    out.push_str(",\"checks\":[");
    for (index, check) in checks.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"id\":\"");
        out.push_str(&json_escape(check.id));
        out.push_str("\",\"status\":\"");
        out.push_str(check.level.as_str());
        out.push_str("\",\"message\":\"");
        out.push_str(&json_escape(&check.message));
        out.push_str("\",\"remediation\":\"");
        out.push_str(&json_escape(&check.remediation));
        out.push_str("\"}");
    }
    out.push_str("]}");
    out
}

pub(super) fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            character if character.is_control() => {
                out.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => out.push(character),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STANDARD;
    use crate::sandbox::SandboxStatus;

    #[test]
    fn settings_env_check_warns_for_removed_overrides() {
        assert_eq!(
            check_removed_settings_env(Vec::new()).level,
            DoctorLevel::Ok
        );
        let report = check_removed_settings_env(vec![
            "ANVIL_EDITOR_SCROLL_MARGIN".to_owned(),
            "ANVIL_LSP_RUST".to_owned(),
        ]);
        assert_eq!(report.level, DoctorLevel::Warn);
        assert!(report.message.contains("ANVIL_EDITOR_SCROLL_MARGIN"));
        assert!(report.message.contains("ANVIL_LSP_RUST"));
        assert!(removed_settings_env("ANVIL_KEYMAP_PRESET"));
        assert!(removed_settings_env("ANVIL_LSP_LATEX"));
        assert!(!removed_settings_env("ANVIL_SETTINGS"));
        assert!(!removed_settings_env("ANVIL_REDUCED_MOTION"));
        assert!(!removed_settings_env("ANVIL_HIGH_CONTRAST"));
        assert!(!removed_settings_env("ANVIL_LSP_CONTROL_TOKEN_SHA256"));
        assert!(!removed_settings_env("ANVIL_LSP_SMOKE_TIMEOUT"));
    }

    #[test]
    fn tool_catalog_check_reports_declared_kinds() {
        let report = check_tool_catalog();
        assert_eq!(report.level, DoctorLevel::Ok);
        assert!(report.message.contains("lsp"));
        assert!(report.message.contains("formatter"));
        assert!(report.message.contains("dap"));
        assert!(report.message.contains("test"));
    }

    fn catalog_spec(
        id: &'static str,
        tool: &'static str,
        requirement: anvil_module::tool::ToolRequirement,
    ) -> anvil_module::tool::ToolSpec {
        anvil_module::tool::ToolSpec {
            id,
            name: id,
            kind: anvil_module::tool::ToolKind::Lsp,
            languages: &["rust"],
            extensions: &["rs"],
            tool,
            provider: "builtin",
            sources: &["search-path"],
            requirement,
            execution: anvil_module::tool::ToolExecution::SearchPath,
            trigger: anvil_module::tool::ToolTrigger::Manual,
            remediation: "install the tool",
        }
    }

    #[test]
    fn required_tools_error_when_missing_and_optional_tools_do_not() {
        let optional = catalog_spec(
            "optional-missing",
            "/definitely/missing-tool",
            anvil_module::tool::ToolRequirement::Optional,
        );
        let report = check_tool_catalog_with(&[optional]);
        assert_eq!(report.level, DoctorLevel::Ok);

        let required = catalog_spec(
            "required-missing",
            "/definitely/missing-tool",
            anvil_module::tool::ToolRequirement::Required,
        );
        let report = check_tool_catalog_with(&[required]);
        assert_eq!(report.level, DoctorLevel::Error);
        assert!(report.message.contains("required-missing"));
    }

    #[test]
    fn required_tools_present_pass_catalog_check() {
        let required = catalog_spec(
            "required-present",
            "/bin/true",
            anvil_module::tool::ToolRequirement::Required,
        );
        let report = check_tool_catalog_with(&[required]);
        assert_eq!(report.level, DoctorLevel::Ok);
        assert!(report.message.contains("1 required available"));
    }

    #[test]
    fn environment_matrix_reports_supported_and_degraded_rows() {
        let supported = environment_matrix(EnvironmentFacts {
            term: "xterm-256color",
            profile: ColorProfile::Ansi256,
            ssh: false,
            tmux: false,
            runtime_dir: true,
            landlock: true,
            seccomp: true,
        });
        assert_eq!(supported.level, DoctorLevel::Ok);
        assert!(supported.message.contains("color=256-color"));
        assert!(supported.message.contains("remote=local"));
        assert!(supported.message.contains("sandbox=landlock+seccomp"));

        let sixteen = environment_matrix(EnvironmentFacts {
            term: "xterm",
            profile: ColorProfile::Ansi16,
            ssh: false,
            tmux: false,
            runtime_dir: true,
            landlock: true,
            seccomp: true,
        });
        assert_eq!(sixteen.level, DoctorLevel::Ok);
        assert!(sixteen.message.contains("color=16-color"));

        let degraded = environment_matrix(EnvironmentFacts {
            term: "dumb",
            profile: ColorProfile::Dumb,
            ssh: true,
            tmux: true,
            runtime_dir: false,
            landlock: false,
            seccomp: true,
        });
        assert_eq!(degraded.level, DoctorLevel::Warn);
        assert!(degraded.message.contains("term=\"dumb\""));
        assert!(degraded.message.contains("color=dumb"));
        assert!(degraded.message.contains("remote=tmux"));
        assert!(degraded.message.contains("sandbox=seccomp-fallback"));
        assert!(degraded.message.contains("runtime_dir=fallback"));
    }

    #[test]
    fn lsp_catalog_reports_explicit_profiles_and_missing_executables() {
        let none = lsp_catalog_check(&[]);
        assert_eq!(none.level, DoctorLevel::Ok);
        assert!(none.message.contains("5 core built-in groups"));
        assert!(none.message.contains("explicit-only"));

        let configured = lsp_catalog_check(&[anvil_tui::ExplicitLspProfile {
            language_id: "lua".to_owned(),
            extensions: vec!["lua".to_owned()],
            tool: "/bin/true".to_owned(),
        }]);
        assert_eq!(configured.level, DoctorLevel::Ok);
        assert!(configured.message.contains("1 explicit profile"));

        let broken = lsp_catalog_check(&[anvil_tui::ExplicitLspProfile {
            language_id: "lua".to_owned(),
            extensions: vec!["lua".to_owned()],
            tool: "/definitely/missing-language-server".to_owned(),
        }]);
        assert_eq!(broken.level, DoctorLevel::Warn);
        assert!(broken.message.contains("missing explicit executables"));
        assert!(broken.message.contains("lua"));
    }

    #[test]
    fn landlock_check_uses_the_probed_report() {
        let mut report = crate::sandbox::probe(crate::sandbox::SandboxProfile::Auto, None);
        report.landlock_present = true;
        report.seccomp_available = false;
        assert_eq!(check_landlock(&report).level, DoctorLevel::Ok);

        report.landlock_present = false;
        report.seccomp_available = true;
        assert_eq!(check_landlock(&report).level, DoctorLevel::Warn);

        report.seccomp_available = false;
        assert_eq!(check_landlock(&report).level, DoctorLevel::Error);
    }

    #[test]
    fn doctor_json_has_stable_schema() {
        assert_eq!(json_escape("a\"b\nc"), "a\\\"b\\nc");
        let checks = vec![check(
            "gateway",
            DoctorLevel::Error,
            "missing \"gateway\"",
            "install it",
        )];
        let sandbox = sandbox::probe(SandboxProfile::Auto, None);
        let output = doctor_json(
            &STANDARD,
            DoctorProfile::Installed,
            &sandbox,
            &checks,
            false,
        );
        assert!(output.contains("\"schema_version\":1"));
        assert!(output.contains(&format!(
            "\"anvil_version\":\"{}\"",
            env!("CARGO_PKG_VERSION")
        )));
        assert!(output.contains("\"profile\":\"installed\""));
        assert!(output.contains("\"distribution\":\"anvil\""));
        assert!(output.contains("\"ok\":false"));
        assert!(output.contains("\"sandbox\":"));
        assert!(output.contains("\"plugin\":"));
        assert!(output.contains("\"trust\":\"trusted_external\""));
        assert!(output.contains("\"id\":\"gateway\""));
        assert!(output.contains("\"message\":\"missing \\\"gateway\\\"\""));
        assert!(output.contains("\"remediation\":\"install it\""));
    }

    #[test]
    fn dev_profile_downgrades_missing_sidecars() {
        let directory = tempfile::tempdir().expect("tempdir");
        let dev = check_companion(
            "anvil-exec-runner",
            DoctorProfile::Dev,
            Some(directory.path()),
            false,
        );
        assert_eq!(dev.level, DoctorLevel::Warn);
        let installed = check_companion(
            "anvil-exec-runner",
            DoctorProfile::Installed,
            Some(directory.path()),
            true,
        );
        assert_eq!(installed.level, DoctorLevel::Error);
    }

    #[test]
    fn doctor_exit_code_tracks_required_errors() {
        let directory = tempfile::tempdir().expect("tempdir");
        let dev = vec![check_companion(
            "gateway",
            DoctorProfile::Dev,
            Some(directory.path()),
            false,
        )];
        assert_eq!(doctor_exit_code(&dev), 0);
        let installed = vec![check_companion(
            "gateway",
            DoctorProfile::Installed,
            Some(directory.path()),
            true,
        )];
        assert_eq!(doctor_exit_code(&installed), 1);
    }

    #[test]
    fn installed_profile_accepts_fake_sidecars_in_json() {
        let directory = tempfile::tempdir().expect("tempdir");
        let names = [
            "anvil-gateway",
            "anvil-exec-runner",
            "anvil-plugin-host",
            "anvil-ctl",
            "anvil-mcp",
        ];
        for name in names {
            let path = directory.path().join(name);
            fs::write(&path, "").expect("sidecar");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("permissions");
            }
        }
        let checks = vec![
            check_binary(
                "gateway",
                DoctorProfile::Installed,
                &directory.path().join("anvil-gateway"),
                true,
            ),
            check_companion(
                "anvil-exec-runner",
                DoctorProfile::Installed,
                Some(directory.path()),
                true,
            ),
            check_companion(
                "anvil-plugin-host",
                DoctorProfile::Installed,
                Some(directory.path()),
                false,
            ),
            check_companion(
                "anvil-ctl",
                DoctorProfile::Installed,
                Some(directory.path()),
                false,
            ),
            check_companion(
                "anvil-mcp",
                DoctorProfile::Installed,
                Some(directory.path()),
                false,
            ),
        ];
        assert!(checks.iter().all(|check| check.level == DoctorLevel::Ok));
        assert_eq!(doctor_exit_code(&checks), 0);
        let sandbox = sandbox::probe(SandboxProfile::Auto, None);
        let json = doctor_json(&STANDARD, DoctorProfile::Installed, &sandbox, &checks, true);
        assert!(json.contains("\"schema_version\":1"));
        assert!(json.contains("\"profile\":\"installed\""));
        assert!(json.contains("\"remediation\":\"\""));
    }

    #[test]
    fn remote_check_distinguishes_ssh_capabilities() {
        assert_eq!(
            check_remote_session(false, "xterm-256color", "", false).level,
            DoctorLevel::Ok
        );
        assert_eq!(
            check_remote_session(true, "xterm-256color", "", false).level,
            DoctorLevel::Warn
        );
        assert_eq!(
            check_remote_session(true, "xterm-direct", "", false).level,
            DoctorLevel::Ok
        );
        assert_eq!(
            check_remote_session(true, "xterm-direct", "truecolor", true).level,
            DoctorLevel::Warn
        );
    }

    #[test]
    fn sandbox_check_marks_degraded_and_disabled() {
        let mut report = sandbox::probe(SandboxProfile::Auto, None);
        report.plugin_status = SandboxStatus::Degraded;
        report.exec_status = SandboxStatus::Strict;
        assert_eq!(check_sandbox(&report).level, DoctorLevel::Warn);

        report.plugin_status = SandboxStatus::Disabled;
        assert_eq!(check_sandbox(&report).level, DoctorLevel::Error);
    }
}
