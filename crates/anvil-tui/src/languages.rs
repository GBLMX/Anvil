//! Read-only language readiness surface.

use super::*;

/// Shared language probes used by readiness and setup surfaces.
pub fn language_probes() -> Vec<(&'static str, &'static [&'static str])> {
    anvil_module::tool::lsp_tools()
        .map(|tool| (tool.name, tool.extensions))
        .collect()
}

/// Resolves the active LSP profile with user and per-root settings applied.
pub fn resolve_lsp_settings(path: &Path, root: &Path) -> Option<anvil_lsp_client::LspSettings> {
    resolve_lsp_settings_with_service(path, root, None)
}

/// Resolves the active LSP profile with an optional language-tooling service.
pub fn resolve_lsp_settings_with_service(
    path: &Path,
    root: &Path,
    service: Option<&dyn anvil_module::language::LanguageToolingService>,
) -> Option<anvil_lsp_client::LspSettings> {
    lsp_ui::lsp_settings_with_root(path, root, service)
}

/// One resolved language-tool report shared by setup, doctor, readiness, and settings.
#[derive(Clone, Debug)]
pub struct LanguageToolReport {
    pub language: &'static str,
    pub extensions: &'static [&'static str],
    pub settings: Option<anvil_lsp_client::LspSettings>,
    pub path: Option<std::path::PathBuf>,
    pub explicit_profile: bool,
    pub spec: Option<&'static anvil_module::tool::ToolSpec>,
}

/// Build the shared per-language tool report once for a workspace.
pub fn language_tool_reports(
    workspace: &Path,
    service: Option<&dyn anvil_module::language::LanguageToolingService>,
) -> Vec<LanguageToolReport> {
    anvil_module::tool::lsp_tools()
        .map(|tool| {
            let extension = tool.extensions.first().copied().unwrap_or("txt");
            let probe = probe_path(extension);
            let settings = lsp_ui::lsp_settings_with_root(&probe, workspace, service);
            let path = settings
                .as_ref()
                .and_then(|settings| anvil_lsp_client::find_tool_path(&[settings.tool.as_str()]));
            let explicit_profile =
                crate::settings::lsp_profile_with_root(&probe, workspace).is_some();
            LanguageToolReport {
                language: tool.name,
                extensions: tool.extensions,
                settings,
                path,
                explicit_profile,
                spec: Some(tool),
            }
        })
        .collect()
}

impl Model {
    pub(crate) fn show_languages(&mut self) {
        let text = self.language_readiness_text();
        self.show_read_only(&text, "Languages: :q returns", "languages");
    }

    fn language_readiness_text(&self) -> String {
        let mut lines = vec![
            "Language readiness".to_owned(),
            format!("Workspace: {}", self.workspace.path.display()),
            "Packs are build-time compositions: Rust is always included;".to_owned(),
            "TypeScript/JavaScript uses language-pack-typescript, Haskell uses".to_owned(),
            "language-pack-haskell, C/C++ uses language-pack-c-family, and Lua".to_owned(),
            "uses language-pack-lua. Rebuild to change the included packs.".to_owned(),
            String::new(),
        ];
        for report in language_tool_reports(
            &self.workspace.path,
            self.workspace.language_tooling_service.as_deref(),
        ) {
            let name = report.language;
            let extensions = report.extensions;
            lines.push(name.to_owned());
            lines.push(format!("  extensions: {}", extensions.join(", ")));
            let syntax = extensions
                .iter()
                .any(|extension| anvil_syntax::supports_path(&probe_path(extension)));
            lines.push(format!(
                "  syntax: {}",
                if syntax { "yes" } else { "missing" }
            ));
            let lsp = report.settings.as_ref();
            if let Some(settings) = &lsp {
                let roots = if settings.root_markers.is_empty() {
                    "none".to_owned()
                } else {
                    settings.root_markers.join(", ")
                };
                let available = if report.path.is_some() {
                    "found"
                } else {
                    "not found on PATH"
                };
                lines.push(format!(
                    "  lsp: {} ({} / {}) · roots {} · server {available}",
                    settings.label, settings.tool, settings.language_id, roots
                ));
            } else {
                lines.push(
                    "  lsp: not configured (use [lsp.profiles] or anvil setup --profile)"
                        .to_owned(),
                );
            }
            let formatter = extensions
                .iter()
                .find_map(|extension| crate::format::formatter_language(&probe_path(extension)));
            let formatter = match (formatter, lsp.is_some()) {
                (Some(language), true) => format!("external {language} (LSP fallback)"),
                (Some(language), false) => format!("external {language}"),
                (None, true) => "LSP fallback".to_owned(),
                (None, false) => "none".to_owned(),
            };
            lines.push(format!("  formatter: {formatter}"));
            lines.push("  linter: not configured".to_owned());
            let debugger = extensions
                .iter()
                .find_map(|extension| {
                    anvil_module::tool::tools_for_extension(extension)
                        .find(|tool| tool.kind == anvil_module::tool::ToolKind::Dap)
                })
                .map(|tool| format!("{} ({})", tool.name, tool.execution.as_str()))
                .unwrap_or_else(|| "not configured".to_owned());
            let tests = extensions
                .iter()
                .find_map(|extension| {
                    anvil_module::tool::tools_for_extension(extension)
                        .find(|tool| tool.kind == anvil_module::tool::ToolKind::Test)
                })
                .map(|tool| tool.name.to_owned())
                .unwrap_or_else(|| "not configured".to_owned());
            lines.push(format!("  debugger: {debugger}"));
            lines.push(format!("  tests: {tests}"));
            lines.push(String::new());
        }
        lines.push("Nothing is installed or downloaded here; install servers manually.".to_owned());
        lines.push(
            "Configure [lsp.commands] or [lsp.roots]; anvil doctor only verifies PATH.".to_owned(),
        );
        lines.join("\n")
    }
}

fn probe_path(extension: &str) -> PathBuf {
    PathBuf::from(format!("probe.{extension}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::EditorState;

    #[test]
    fn language_readiness_reports_core_languages() {
        let mut model = Model::new(EditorState::from_text(""), None);
        model.workspace.path = PathBuf::from("/ws");
        let text = model.language_readiness_text();
        assert!(text.contains("Rust"), "{text}");
        assert!(text.contains("syntax: yes"), "{text}");
        assert!(text.contains("lsp: rust-analyzer"), "{text}");
        assert!(text.contains("formatter: external rust"), "{text}");
        assert!(text.contains("linter: not configured"), "{text}");
        assert!(text.contains("TypeScript"), "{text}");
        let haskell = text.split("\nHaskell\n").nth(1).expect("haskell section");
        #[cfg(feature = "official-language-haskell")]
        assert!(haskell.contains("syntax: yes"), "{text}");
        #[cfg(not(feature = "official-language-haskell"))]
        assert!(haskell.contains("syntax: missing"), "{text}");
        assert!(haskell.contains("lsp: not configured"), "{text}");
        let typescript = text
            .split("\nTypeScript\n")
            .nth(1)
            .expect("typescript section");
        #[cfg(feature = "official-language-web")]
        assert!(typescript.contains("syntax: yes"), "{text}");
        #[cfg(not(feature = "official-language-web"))]
        assert!(typescript.contains("syntax: missing"), "{text}");
        let cpp = text.split("\nC++\n").nth(1).expect("c++ section");
        #[cfg(feature = "official-language-c-family")]
        assert!(cpp.contains("syntax: yes"), "{text}");
        #[cfg(not(feature = "official-language-c-family"))]
        assert!(cpp.contains("syntax: missing"), "{text}");
        let lua = text.split("\nLua\n").nth(1).expect("lua section");
        #[cfg(feature = "official-language-lua")]
        assert!(lua.contains("syntax: yes"), "{text}");
        #[cfg(not(feature = "official-language-lua"))]
        assert!(lua.contains("syntax: missing"), "{text}");
        assert!(lua.contains("lsp: not configured"), "{text}");
        assert!(text.contains("Packs are build-time compositions"), "{text}");
        let java = text.split("\nJava\n").nth(1).expect("java section");
        assert!(java.contains("syntax: missing"), "{text}");
        let latex = text.split("\nLaTeX\n").nth(1).expect("latex section");
        #[cfg(feature = "official-language-latex")]
        assert!(latex.contains("syntax: yes"), "{text}");
        #[cfg(not(feature = "official-language-latex"))]
        assert!(latex.contains("syntax: missing"), "{text}");
        let typst = text.split("\nTypst\n").nth(1).expect("typst section");
        #[cfg(feature = "official-language-typst")]
        assert!(typst.contains("syntax: yes"), "{text}");
        #[cfg(not(feature = "official-language-typst"))]
        assert!(typst.contains("syntax: missing"), "{text}");
        assert!(latex.contains("formatter: none"), "{text}");
        assert!(text.contains("install servers manually"), "{text}");
        assert!(text.contains("[lsp.commands]"), "{text}");
        assert!(text.contains("[lsp.roots]"), "{text}");
        assert!(text.contains("doctor only verifies PATH"), "{text}");
        assert!(!text.contains("for tool installation"), "{text}");
        assert!(!text.contains("grammar feature not compiled"), "{text}");
    }
}
