//! Read-only tool catalog shared by setup, doctor, readiness, and docs.
//!
//! The catalog describes discovery and remediation metadata only. It does not
//! install, spawn, or grant execution authority.

/// One tool category.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Lsp,
    Formatter,
    Dap,
    Test,
}

impl ToolKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lsp => "lsp",
            Self::Formatter => "formatter",
            Self::Dap => "dap",
            Self::Test => "test",
        }
    }
}

/// Whether a missing tool is a warning or an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolRequirement {
    Required,
    Optional,
}

impl ToolRequirement {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Required => "required",
            Self::Optional => "optional",
        }
    }
}

/// How the execution provider may resolve the executable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolExecution {
    /// The provider may search `PATH` and record an absolute path.
    SearchPath,
    /// The provider requires an absolute path and must not use ambient `PATH`.
    AbsolutePath,
}

impl ToolExecution {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SearchPath => "search-path",
            Self::AbsolutePath => "absolute-path",
        }
    }
}

/// When the tool is allowed to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolTrigger {
    Startup,
    Save,
    Manual,
    Background,
}

impl ToolTrigger {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Startup => "startup",
            Self::Save => "save",
            Self::Manual => "manual",
            Self::Background => "background",
        }
    }
}

/// UI-neutral metadata for one tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ToolKind,
    pub languages: &'static [&'static str],
    pub extensions: &'static [&'static str],
    pub tool: &'static str,
    pub provider: &'static str,
    pub sources: &'static [&'static str],
    pub requirement: ToolRequirement,
    pub execution: ToolExecution,
    pub trigger: ToolTrigger,
    pub remediation: &'static str,
}

/// Runtime metadata for one core LSP profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LspProfileSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub tool: &'static str,
    pub languages: &'static [&'static str],
    pub extensions: &'static [&'static str],
    pub candidates: &'static [&'static str],
    pub args: &'static [&'static str],
    pub root_markers: &'static [&'static str],
    pub label: &'static str,
}

const LSP_SOURCES: &[&str] = &[
    "module-provider",
    "user-profile",
    "user-command",
    "managed",
    "search-path",
];

const FORMATTER_SOURCES: &[&str] = &["user-command", "search-path"];
const DAP_SOURCES: &[&str] = &["builtin"];
const TEST_SOURCES: &[&str] = &["workspace"];

const LSP_REMEDIATION: &str =
    "Install the server, or configure [lsp.commands], [lsp.profiles], or [lsp.roots].";
const FORMATTER_REMEDIATION: &str =
    "Install the formatter or configure an explicit formatter command.";
const DAP_REMEDIATION: &str = "Install the debug adapter and configure an absolute adapter path.";
const TEST_REMEDIATION: &str = "Install the test tool and run it from the project workspace.";

macro_rules! lsp {
    ($id:literal, $name:literal, $tool:literal, $language:literal, $extensions:expr) => {
        ToolSpec {
            id: $id,
            name: $name,
            kind: ToolKind::Lsp,
            languages: &[$language],
            extensions: $extensions,
            tool: $tool,
            provider: "builtin",
            sources: LSP_SOURCES,
            requirement: ToolRequirement::Optional,
            execution: ToolExecution::SearchPath,
            trigger: ToolTrigger::Startup,
            remediation: LSP_REMEDIATION,
        }
    };
}

macro_rules! lsp_profile {
    (
        $constant:ident,
        $id:literal,
        $name:literal,
        $tool:literal,
        $language:literal,
        $extensions:expr,
        $candidates:expr,
        $args:expr,
        $root_markers:expr,
        $label:literal
    ) => {
        const $constant: LspProfileSpec = LspProfileSpec {
            id: $id,
            name: $name,
            tool: $tool,
            languages: &[$language],
            extensions: $extensions,
            candidates: $candidates,
            args: $args,
            root_markers: $root_markers,
            label: $label,
        };
    };
}

lsp_profile!(
    LSP_RUST_PROFILE,
    "lsp-rust",
    "Rust",
    "rust-analyzer",
    "rust",
    &["rs"],
    &["rust-analyzer"],
    &[],
    &["Cargo.toml"],
    "rust-analyzer"
);
lsp_profile!(
    LSP_GO_PROFILE,
    "lsp-go",
    "Go",
    "gopls",
    "go",
    &["go"],
    &["gopls"],
    &[],
    &["go.work", "go.mod"],
    "gopls"
);
lsp_profile!(
    LSP_PYTHON_PROFILE,
    "lsp-python",
    "Python",
    "pyright-langserver",
    "python",
    &["py", "pyi"],
    &["pyright-langserver", "basedpyright-langserver", "pylsp"],
    &[],
    &[
        "pyproject.toml",
        "setup.py",
        "setup.cfg",
        "requirements.txt"
    ],
    "python language server"
);
lsp_profile!(
    LSP_TYPESCRIPT_PROFILE,
    "lsp-typescript",
    "TypeScript",
    "typescript-language-server",
    "typescript",
    &["ts", "mts", "cts"],
    &["typescript-language-server", "vtsls"],
    &["--stdio"],
    &["tsconfig.json", "jsconfig.json", "package.json"],
    "typescript language server"
);
lsp_profile!(
    LSP_TSX_PROFILE,
    "lsp-tsx",
    "TSX",
    "typescript-language-server",
    "typescriptreact",
    &["tsx"],
    &["typescript-language-server", "vtsls"],
    &["--stdio"],
    &["tsconfig.json", "jsconfig.json", "package.json"],
    "typescript language server"
);
lsp_profile!(
    LSP_JAVASCRIPT_PROFILE,
    "lsp-javascript",
    "JavaScript",
    "typescript-language-server",
    "javascript",
    &["js", "mjs", "cjs"],
    &["typescript-language-server", "vtsls"],
    &["--stdio"],
    &["tsconfig.json", "jsconfig.json", "package.json"],
    "typescript language server"
);
lsp_profile!(
    LSP_JSX_PROFILE,
    "lsp-jsx",
    "JSX",
    "typescript-language-server",
    "javascriptreact",
    &["jsx"],
    &["typescript-language-server", "vtsls"],
    &["--stdio"],
    &["tsconfig.json", "jsconfig.json", "package.json"],
    "typescript language server"
);
lsp_profile!(
    LSP_C_PROFILE,
    "lsp-c",
    "C",
    "clangd",
    "c",
    &["c", "h"],
    &["clangd"],
    &[],
    &[
        "compile_commands.json",
        "compile_flags.txt",
        ".clangd",
        "CMakeLists.txt",
        "Makefile"
    ],
    "clangd"
);
lsp_profile!(
    LSP_CPP_PROFILE,
    "lsp-cpp",
    "C++",
    "clangd",
    "cpp",
    &["cc", "cpp", "cxx", "hpp", "hh", "hxx"],
    &["clangd"],
    &[],
    &[
        "compile_commands.json",
        "compile_flags.txt",
        ".clangd",
        "CMakeLists.txt",
        "Makefile"
    ],
    "clangd"
);

/// Core profiles resolved by the built-in LSP catalog.
pub const CORE_LSP_PROFILES: &[LspProfileSpec] = &[
    LSP_RUST_PROFILE,
    LSP_GO_PROFILE,
    LSP_PYTHON_PROFILE,
    LSP_TYPESCRIPT_PROFILE,
    LSP_TSX_PROFILE,
    LSP_JAVASCRIPT_PROFILE,
    LSP_JSX_PROFILE,
    LSP_C_PROFILE,
    LSP_CPP_PROFILE,
];

const fn lsp_tool_from_profile(profile: &LspProfileSpec) -> ToolSpec {
    ToolSpec {
        id: profile.id,
        name: profile.name,
        kind: ToolKind::Lsp,
        languages: profile.languages,
        extensions: profile.extensions,
        tool: profile.tool,
        provider: "builtin",
        sources: LSP_SOURCES,
        requirement: ToolRequirement::Optional,
        execution: ToolExecution::SearchPath,
        trigger: ToolTrigger::Startup,
        remediation: LSP_REMEDIATION,
    }
}

macro_rules! formatter {
    ($id:literal, $name:literal, $tool:literal, $language:literal, $extensions:expr) => {
        ToolSpec {
            id: $id,
            name: $name,
            kind: ToolKind::Formatter,
            languages: &[$language],
            extensions: $extensions,
            tool: $tool,
            provider: "builtin",
            sources: FORMATTER_SOURCES,
            requirement: ToolRequirement::Optional,
            execution: ToolExecution::SearchPath,
            trigger: ToolTrigger::Save,
            remediation: FORMATTER_REMEDIATION,
        }
    };
}

macro_rules! test_tool {
    ($id:literal, $name:literal, $tool:literal, $language:literal, $extensions:expr) => {
        ToolSpec {
            id: $id,
            name: $name,
            kind: ToolKind::Test,
            languages: &[$language],
            extensions: $extensions,
            tool: $tool,
            provider: "workspace",
            sources: TEST_SOURCES,
            requirement: ToolRequirement::Optional,
            execution: ToolExecution::SearchPath,
            trigger: ToolTrigger::Manual,
            remediation: TEST_REMEDIATION,
        }
    };
}

/// The single read-only metadata catalog.
pub const TOOL_CATALOG: &[ToolSpec] = &[
    lsp_tool_from_profile(&LSP_RUST_PROFILE),
    lsp!(
        "lsp-haskell",
        "Haskell",
        "haskell-language-server-wrapper",
        "haskell",
        &["hs", "lhs"]
    ),
    lsp_tool_from_profile(&LSP_GO_PROFILE),
    lsp_tool_from_profile(&LSP_PYTHON_PROFILE),
    lsp_tool_from_profile(&LSP_TYPESCRIPT_PROFILE),
    lsp_tool_from_profile(&LSP_TSX_PROFILE),
    lsp_tool_from_profile(&LSP_JAVASCRIPT_PROFILE),
    lsp_tool_from_profile(&LSP_JSX_PROFILE),
    lsp_tool_from_profile(&LSP_C_PROFILE),
    lsp_tool_from_profile(&LSP_CPP_PROFILE),
    lsp!("lsp-java", "Java", "jdtls", "java", &["java"]),
    lsp!("lsp-lua", "Lua", "lua-language-server", "lua", &["lua"]),
    lsp!(
        "lsp-json",
        "JSON",
        "vscode-json-language-server",
        "json",
        &["json", "jsonc"]
    ),
    lsp!(
        "lsp-yaml",
        "YAML",
        "yaml-language-server",
        "yaml",
        &["yaml", "yml"]
    ),
    lsp!(
        "lsp-shell",
        "Shell",
        "bash-language-server",
        "shellscript",
        &["sh", "bash", "zsh"]
    ),
    lsp!(
        "lsp-markdown",
        "Markdown",
        "marksman",
        "markdown",
        &["md", "markdown"]
    ),
    lsp!("lsp-toml", "TOML", "taplo", "toml", &["toml"]),
    lsp!(
        "lsp-html",
        "HTML",
        "vscode-html-language-server",
        "html",
        &["html", "htm"]
    ),
    lsp!(
        "lsp-css",
        "CSS",
        "vscode-css-language-server",
        "css",
        &["css"]
    ),
    lsp!(
        "lsp-scss",
        "SCSS",
        "vscode-css-language-server",
        "scss",
        &["scss"]
    ),
    lsp!(
        "lsp-less",
        "LESS",
        "vscode-css-language-server",
        "less",
        &["less"]
    ),
    lsp!("lsp-zig", "Zig", "zls", "zig", &["zig"]),
    lsp!(
        "lsp-latex",
        "LaTeX",
        "texlab",
        "latex",
        &["tex", "ltx", "sty", "cls"]
    ),
    lsp!("lsp-typst", "Typst", "tinymist", "typst", &["typ"]),
    formatter!("formatter-rustfmt", "rustfmt", "rustfmt", "rust", &["rs"]),
    formatter!("formatter-gofmt", "gofmt", "gofmt", "go", &["go"]),
    ToolSpec {
        id: "dap-rust",
        name: "lldb-dap",
        kind: ToolKind::Dap,
        languages: &["rust"],
        extensions: &["rs"],
        tool: "lldb-dap",
        provider: "builtin",
        sources: DAP_SOURCES,
        requirement: ToolRequirement::Optional,
        execution: ToolExecution::AbsolutePath,
        trigger: ToolTrigger::Manual,
        remediation: DAP_REMEDIATION,
    },
    test_tool!("test-cargo", "cargo test", "cargo", "rust", &["rs"]),
    test_tool!("test-go", "go test", "go", "go", &["go"]),
];

/// Iterate over the LSP entries in catalog order.
pub fn lsp_tools() -> impl Iterator<Item = &'static ToolSpec> {
    TOOL_CATALOG
        .iter()
        .filter(|tool| tool.kind == ToolKind::Lsp)
}
/// Whether an LSP entry is part of the default built-in catalog.
///
/// ADR-0076 keeps Rust, Go, Python, TypeScript/JavaScript, and C/C++ in the
/// default catalog; every other LSP entry is explicit-only.
pub fn is_default_builtin(tool: &ToolSpec) -> bool {
    matches!(
        tool.id,
        "lsp-rust"
            | "lsp-go"
            | "lsp-python"
            | "lsp-typescript"
            | "lsp-tsx"
            | "lsp-javascript"
            | "lsp-jsx"
            | "lsp-c"
            | "lsp-cpp"
    )
}

/// Iterate over the default built-in LSP entries.
pub fn default_lsp_tools() -> impl Iterator<Item = &'static ToolSpec> {
    lsp_tools().filter(|tool| is_default_builtin(tool))
}

/// Find the LSP entry for a file extension.
pub fn lsp_tool_for_extension(extension: &str) -> Option<&'static ToolSpec> {
    lsp_tools().find(|tool| {
        tool.extensions
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(extension))
    })
}

/// Find all catalog entries applicable to a file extension.
pub fn tools_for_extension(extension: &str) -> impl Iterator<Item = &'static ToolSpec> {
    TOOL_CATALOG.iter().filter(move |tool| {
        tool.extensions
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(extension))
    })
}

/// Find all catalog entries for one language id.
pub fn tools_for_language(language: &str) -> impl Iterator<Item = &'static ToolSpec> {
    TOOL_CATALOG.iter().filter(move |tool| {
        tool.languages
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(language))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_entries_have_required_metadata_and_unique_ids() {
        let mut ids = std::collections::BTreeSet::new();
        for tool in TOOL_CATALOG {
            assert!(ids.insert(tool.id), "duplicate tool id: {}", tool.id);
            assert!(!tool.name.is_empty(), "{}: empty name", tool.id);
            assert!(!tool.tool.is_empty(), "{}: empty executable", tool.id);
            assert!(!tool.provider.is_empty(), "{}: empty provider", tool.id);
            assert!(!tool.sources.is_empty(), "{}: empty sources", tool.id);
            assert!(
                !tool.sources.contains(&"environment"),
                "{}: env source",
                tool.id
            );
            assert!(!tool.languages.is_empty(), "{}: empty languages", tool.id);
            assert!(!tool.extensions.is_empty(), "{}: empty extensions", tool.id);
            assert!(
                !tool.remediation.is_empty(),
                "{}: empty remediation",
                tool.id
            );
        }
    }

    #[test]
    fn catalog_has_every_surface_and_keeps_dap_absolute() {
        for kind in [
            ToolKind::Lsp,
            ToolKind::Formatter,
            ToolKind::Dap,
            ToolKind::Test,
        ] {
            assert!(
                TOOL_CATALOG.iter().any(|tool| tool.kind == kind),
                "missing kind: {kind:?}"
            );
        }
        let dap = TOOL_CATALOG
            .iter()
            .find(|tool| tool.kind == ToolKind::Dap)
            .expect("dap entry");
        assert_eq!(dap.execution, ToolExecution::AbsolutePath);
        assert_eq!(
            lsp_tool_for_extension("rs").map(|tool| tool.name),
            Some("Rust")
        );
        assert!(tools_for_extension("rs").any(|tool| tool.kind == ToolKind::Formatter));
        assert_eq!(
            lsp_tool_for_extension("hs").map(|tool| tool.tool),
            Some("haskell-language-server-wrapper")
        );
        assert_eq!(
            lsp_tool_for_extension("py").map(|tool| tool.tool),
            Some("pyright-langserver")
        );
        assert!(tools_for_language("rust").any(|tool| tool.kind == ToolKind::Test));
    }

    #[test]
    fn default_builtin_lsp_is_core_only() {
        let default_ids = default_lsp_tools().map(|tool| tool.id).collect::<Vec<_>>();
        assert_eq!(default_ids.len(), 9);
        for id in [
            "lsp-haskell",
            "lsp-java",
            "lsp-lua",
            "lsp-json",
            "lsp-yaml",
            "lsp-shell",
            "lsp-markdown",
            "lsp-toml",
            "lsp-html",
            "lsp-css",
            "lsp-zig",
        ] {
            assert!(!default_ids.contains(&id), "{id} must be explicit-only");
        }
    }

    #[test]
    fn lsp_entries_cover_every_probe_extension() {
        for extension in [
            "rs", "hs", "lhs", "go", "py", "pyi", "ts", "mts", "cts", "tsx", "js", "mjs", "cjs",
            "jsx", "c", "h", "cc", "cpp", "cxx", "hpp", "hh", "hxx", "java", "lua", "json",
            "jsonc", "yaml", "yml", "sh", "bash", "zsh", "md", "markdown", "toml", "html", "htm",
            "css", "scss", "less", "zig", "tex", "ltx", "sty", "cls", "typ",
        ] {
            assert!(
                lsp_tool_for_extension(extension).is_some(),
                "missing LSP entry for .{extension}"
            );
        }
    }

    fn markdown_table_rows(markdown: &str, header: &str) -> Vec<Vec<String>> {
        let mut rows = Vec::new();
        let mut active = false;
        for line in markdown.lines() {
            let line = line.trim();
            if !active {
                if line == header {
                    active = true;
                }
                continue;
            }
            if !line.starts_with('|') {
                break;
            }
            if line.starts_with("|---") {
                continue;
            }
            rows.push(
                line.trim_matches('|')
                    .split('|')
                    .map(|cell| cell.trim().replace('`', "").to_owned())
                    .collect(),
            );
        }
        rows
    }

    #[test]
    fn documented_tool_tables_match_catalog() {
        let docs = include_str!("../../../docs/src/tool-catalog.md");
        let lsp_docs = markdown_table_rows(docs, "| Language | Extensions | Executable |")
            .into_iter()
            .map(|row| (row[0].clone(), row[1].clone(), row[2].clone()))
            .collect::<Vec<_>>();
        let lsp_catalog = lsp_tools()
            .map(|tool| {
                (
                    tool.name.to_owned(),
                    tool.extensions.join(", "),
                    tool.tool.to_owned(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(lsp_docs, lsp_catalog);

        let other_docs =
            markdown_table_rows(docs, "| Id | Kind | Languages | Executable | Execution |")
                .into_iter()
                .map(|row| {
                    (
                        row[0].clone(),
                        row[1].to_ascii_lowercase(),
                        row[2].to_ascii_lowercase(),
                        row[3].clone(),
                        row[4].clone(),
                    )
                })
                .collect::<Vec<_>>();
        let other_catalog = TOOL_CATALOG
            .iter()
            .filter(|tool| tool.kind != ToolKind::Lsp)
            .map(|tool| {
                (
                    tool.id.to_owned(),
                    tool.kind.as_str().to_owned(),
                    tool.languages.join(", ").to_ascii_lowercase(),
                    tool.tool.to_owned(),
                    tool.execution.as_str().to_owned(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(other_docs, other_catalog);
    }

    #[test]
    fn core_lsp_profiles_match_catalog_entries() {
        for profile in CORE_LSP_PROFILES {
            let extension = profile.extensions.first().expect("profile extension");
            let spec = lsp_tool_for_extension(extension).expect("catalog entry");
            assert_eq!(spec.id, profile.id);
            assert_eq!(spec.name, profile.name);
            assert_eq!(spec.tool, profile.tool);
            assert_eq!(spec.languages, profile.languages);
            assert_eq!(spec.extensions, profile.extensions);
            assert_eq!(profile.candidates.first().copied(), Some(profile.tool));
        }
    }
}
