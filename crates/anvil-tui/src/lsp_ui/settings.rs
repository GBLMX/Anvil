//! Frontend binding for the shared language-server catalog.

use std::path::Path;

use anvil_lsp_client::LspSettings;
use anvil_module::language::LanguageToolingService;

pub(crate) fn lsp_settings_with_service(
    path: &Path,
    root: &Path,
    service: Option<&dyn LanguageToolingService>,
) -> Option<LspSettings> {
    if let Some(settings) = service
        .and_then(|service| service.server_for(path))
        .map(LspSettings::from)
    {
        return Some(settings);
    }
    if let Some(settings) = crate::settings::lsp_profile_with_root(path, root) {
        return Some(settings);
    }
    anvil_lsp_client::lsp_settings_with_service(path, None, |language_id, default_args| {
        crate::settings::lsp_command_override_with_root(language_id, default_args, root)
    })
}

pub(crate) fn lsp_settings_with_root(
    path: &Path,
    root: &Path,
    service: Option<&dyn LanguageToolingService>,
) -> Option<LspSettings> {
    let mut settings = lsp_settings_with_service(path, root, service)?;
    crate::settings::apply_lsp_root_profile(root, &mut settings);
    Some(settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn explicit_profile_wins_over_builtin_catalog() {
        let _guard = crate::settings::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let directory = tempfile::tempdir().expect("tempdir");
        let settings = directory.path().join("settings.toml");
        fs::write(
            &settings,
            "[lsp.profiles.lua]\nextensions = [\"lua\"]\ncommand = \"/opt/lua-language-server\"\n",
        )
        .expect("settings");
        let previous = std::env::var_os("ANVIL_SETTINGS");
        unsafe { std::env::set_var("ANVIL_SETTINGS", &settings) };
        let resolved = lsp_settings_with_service(Path::new("main.lua"), Path::new("."), None)
            .expect("profile");
        unsafe {
            match previous {
                Some(value) => std::env::set_var("ANVIL_SETTINGS", value),
                None => std::env::remove_var("ANVIL_SETTINGS"),
            }
        }
        assert_eq!(resolved.tool, "/opt/lua-language-server");
        assert_eq!(resolved.source, anvil_lsp_client::ToolSource::UserCommands);
    }
}
