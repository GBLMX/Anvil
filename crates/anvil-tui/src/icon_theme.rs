//! Compact file icons derived from names and extensions.

use crate::theme;
use ratatui::style::Color;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use unicode_width::UnicodeWidthStr;

pub const MAX_ICON_CONFIG_BYTES: u64 = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconKind {
    Rust,
    Go,
    Python,
    JavaScript,
    TypeScript,
    C,
    Cpp,
    Markdown,
    Json,
    Toml,
    Shell,
    Lock,
    Makefile,
    FolderClosed,
    FolderOpen,
    DefaultFile,
}

#[derive(Clone, Copy, Debug)]
pub struct Icon {
    pub kind: IconKind,
    pub color: fn() -> Color,
}

impl PartialEq for Icon {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && std::ptr::fn_addr_eq(self.color, other.color)
    }
}

impl Eq for Icon {}

#[derive(Clone, Debug, Default)]
pub struct IconTheme {
    overrides: HashMap<IconKind, String>,
    warnings: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct AnvilFile {
    ui: UiFile,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct UiFile {
    icons: HashMap<String, String>,
}

struct IconRule {
    name: &'static str,
    icon: Icon,
}

const RULES: &[IconRule] = &[
    IconRule {
        name: "Cargo.toml",
        icon: Icon {
            kind: IconKind::Rust,
            color: theme::syntax_type,
        },
    },
    IconRule {
        name: "Cargo.lock",
        icon: Icon {
            kind: IconKind::Lock,
            color: theme::syntax_constant,
        },
    },
    IconRule {
        name: "Makefile",
        icon: Icon {
            kind: IconKind::Makefile,
            color: theme::syntax_property,
        },
    },
];

const EXTENSIONS: &[(&str, Icon)] = &[
    (
        "rs",
        Icon {
            kind: IconKind::Rust,
            color: theme::syntax_type,
        },
    ),
    (
        "go",
        Icon {
            kind: IconKind::Go,
            color: theme::syntax_type,
        },
    ),
    (
        "py",
        Icon {
            kind: IconKind::Python,
            color: theme::syntax_keyword,
        },
    ),
    (
        "js",
        Icon {
            kind: IconKind::JavaScript,
            color: theme::syntax_constant,
        },
    ),
    (
        "jsx",
        Icon {
            kind: IconKind::JavaScript,
            color: theme::syntax_constant,
        },
    ),
    (
        "ts",
        Icon {
            kind: IconKind::TypeScript,
            color: theme::syntax_link,
        },
    ),
    (
        "tsx",
        Icon {
            kind: IconKind::TypeScript,
            color: theme::syntax_link,
        },
    ),
    (
        "c",
        Icon {
            kind: IconKind::C,
            color: theme::syntax_type,
        },
    ),
    (
        "h",
        Icon {
            kind: IconKind::C,
            color: theme::syntax_type,
        },
    ),
    (
        "cpp",
        Icon {
            kind: IconKind::Cpp,
            color: theme::syntax_type,
        },
    ),
    (
        "md",
        Icon {
            kind: IconKind::Markdown,
            color: theme::syntax_link,
        },
    ),
    (
        "json",
        Icon {
            kind: IconKind::Json,
            color: theme::syntax_constant,
        },
    ),
    (
        "jsonc",
        Icon {
            kind: IconKind::Json,
            color: theme::syntax_constant,
        },
    ),
    (
        "toml",
        Icon {
            kind: IconKind::Toml,
            color: theme::syntax_property,
        },
    ),
    (
        "sh",
        Icon {
            kind: IconKind::Shell,
            color: theme::syntax_function,
        },
    ),
    (
        "zsh",
        Icon {
            kind: IconKind::Shell,
            color: theme::syntax_function,
        },
    ),
    (
        "fish",
        Icon {
            kind: IconKind::Shell,
            color: theme::syntax_function,
        },
    ),
    (
        "bash",
        Icon {
            kind: IconKind::Shell,
            color: theme::syntax_function,
        },
    ),
];

pub fn icon_for(path: &str) -> Option<Icon> {
    let name = path.rsplit('/').next().unwrap_or(path);
    if let Some(rule) = RULES.iter().find(|rule| rule.name == name) {
        return Some(rule.icon);
    }
    let extension = name.rsplit_once('.')?.1;
    EXTENSIONS
        .iter()
        .find(|(candidate, _)| extension.eq_ignore_ascii_case(candidate))
        .map(|(_, icon)| *icon)
}

pub fn default_file_icon() -> Icon {
    Icon {
        kind: IconKind::DefaultFile,
        color: theme::text_color,
    }
}

pub fn folder_icon(expanded: bool) -> Icon {
    Icon {
        kind: if expanded {
            IconKind::FolderOpen
        } else {
            IconKind::FolderClosed
        },
        color: theme::accent,
    }
}

pub fn nerd_glyph(kind: IconKind) -> &'static str {
    match kind {
        IconKind::Rust => "\u{e7a8}",
        IconKind::Go => "\u{e627}",
        IconKind::Python => "\u{e73c}",
        IconKind::JavaScript => "\u{e74e}",
        IconKind::TypeScript => "\u{e628}",
        IconKind::C => "\u{e61e}",
        IconKind::Cpp => "\u{e61d}",
        IconKind::Markdown => "\u{e73e}",
        IconKind::Json => "\u{e60b}",
        IconKind::Toml => "\u{e6b2}",
        IconKind::Shell => "\u{f489}",
        IconKind::Lock => "\u{f023}",
        IconKind::Makefile => "\u{e673}",
        IconKind::FolderClosed => "\u{e5ff}",
        IconKind::FolderOpen => "\u{e5fd}",
        IconKind::DefaultFile => "\u{f15b}",
    }
}

pub fn ascii_glyph(kind: IconKind) -> &'static str {
    match kind {
        IconKind::Rust => "[rs]",
        IconKind::Go => "[go]",
        IconKind::Python => "[py]",
        IconKind::JavaScript => "[js]",
        IconKind::TypeScript => "[ts]",
        IconKind::C => "[c]",
        IconKind::Cpp => "[cpp]",
        IconKind::Markdown => "[md]",
        IconKind::Json => "[{}]",
        IconKind::Toml => "[toml]",
        IconKind::Shell => "[sh]",
        IconKind::Lock => "[lock]",
        IconKind::Makefile => "[mk]",
        IconKind::FolderClosed => "[-]",
        IconKind::FolderOpen => "[+]",
        IconKind::DefaultFile => "[ ]",
    }
}

impl IconTheme {
    pub fn config_path(workspace: &Path) -> std::path::PathBuf {
        workspace.join(".anvil.toml")
    }

    pub fn config_mtime(workspace: &Path) -> Option<std::time::SystemTime> {
        fs::metadata(Self::config_path(workspace))
            .ok()
            .and_then(|metadata| metadata.modified().ok())
    }

    pub fn load(workspace: &Path) -> Result<Self, String> {
        let path = Self::config_path(workspace);
        let metadata = match fs::metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        if metadata.len() > MAX_ICON_CONFIG_BYTES {
            return Err(format!(
                "{}: icon config exceeds {} bytes",
                path.display(),
                MAX_ICON_CONFIG_BYTES
            ));
        }
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let file = toml_edit::de::from_str::<AnvilFile>(&text)
            .map_err(|error| format!("{}: invalid icon TOML: {error}", path.display()))?;
        let mut overrides = HashMap::new();
        let mut warnings = Vec::new();
        for (key, value) in file.ui.icons {
            let Some(kind) = icon_kind(&key) else {
                continue;
            };
            let width = UnicodeWidthStr::width(value.as_str());
            if width == 0 || width > 2 {
                warnings.push(format!(
                    "{}: ui.icons.{key} has display width {width}; expected 1 or 2",
                    path.display()
                ));
                continue;
            }
            overrides.insert(kind, value);
        }
        Ok(Self {
            overrides,
            warnings,
        })
    }

    pub fn glyph(&self, icon: Icon, ascii: bool) -> &str {
        if ascii {
            return ascii_glyph(icon.kind);
        }
        self.overrides
            .get(&icon.kind)
            .map(String::as_str)
            .unwrap_or_else(|| nerd_glyph(icon.kind))
    }

    pub fn icon_text(&self, icon: Icon, ascii: bool) -> Option<String> {
        let glyph = self.glyph(icon, ascii);
        if ascii {
            return Some(format!("{glyph} "));
        }
        match UnicodeWidthStr::width(glyph) {
            0 => None,
            1 => Some(format!("{glyph} ")),
            _ => Some(glyph.to_owned()),
        }
    }
}

fn icon_kind(key: &str) -> Option<IconKind> {
    Some(match key {
        "rust" => IconKind::Rust,
        "go" => IconKind::Go,
        "python" => IconKind::Python,
        "javascript" => IconKind::JavaScript,
        "typescript" => IconKind::TypeScript,
        "c" => IconKind::C,
        "cpp" => IconKind::Cpp,
        "markdown" => IconKind::Markdown,
        "json" => IconKind::Json,
        "toml" => IconKind::Toml,
        "shell" => IconKind::Shell,
        "lock" => IconKind::Lock,
        "makefile" => IconKind::Makefile,
        "folder_closed" => IconKind::FolderClosed,
        "folder_open" => IconKind::FolderOpen,
        "default_file" => IconKind::DefaultFile,
        _ => return None,
    })
}

#[cfg(test)]
pub fn icon_text_with(icon: Icon, ascii: bool) -> Option<String> {
    IconTheme::default().icon_text(icon, ascii)
}

pub fn ascii_mode() -> bool {
    std::env::var_os("ANVIL_ASCII_MODE").is_some_and(|value| value == "1")
}

impl crate::Model {
    fn apply_icon_load(&mut self, modified: Option<std::time::SystemTime>) {
        match IconTheme::load(&self.workspace.path) {
            Ok(icons) => {
                if let Some(warning) = icons.warnings.first() {
                    self.notify(
                        anvil_session::ui::NotificationSeverity::Warning,
                        "icons",
                        warning.clone(),
                    );
                }
                self.appearance.icons = icons;
                self.appearance.icons_revision = self.appearance.icons_revision.wrapping_add(1);
            }
            Err(error) => {
                self.notify(
                    anvil_session::ui::NotificationSeverity::Warning,
                    "icons",
                    error,
                );
            }
        }
        self.appearance.icons_mtime = modified;
        self.appearance.icons_checked_at = Some(std::time::Instant::now());
        self.file.dirty = true;
    }

    pub fn reload_icons(&mut self) {
        let modified = IconTheme::config_mtime(&self.workspace.path);
        self.apply_icon_load(modified);
    }

    pub fn poll_icons(&mut self) {
        let due = self
            .appearance
            .icons_checked_at
            .is_none_or(|last| last.elapsed() >= std::time::Duration::from_secs(1));
        if !due {
            return;
        }
        self.appearance.icons_checked_at = Some(std::time::Instant::now());
        let modified = IconTheme::config_mtime(&self.workspace.path);
        if modified == self.appearance.icons_mtime {
            return;
        }
        self.apply_icon_load(modified);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_cover_extensions_and_fall_back_to_text() {
        assert_eq!(icon_for("src/main.rs").expect("rust").kind, IconKind::Rust);
        assert_eq!(icon_for("Cargo.toml").expect("cargo").kind, IconKind::Rust);
        assert_eq!(icon_for("Cargo.lock").expect("lock").kind, IconKind::Lock);
        assert_eq!(icon_for("Makefile").expect("make").kind, IconKind::Makefile);
        assert_eq!(icon_for("README.unknown"), None);
        assert_eq!(default_file_icon().kind, IconKind::DefaultFile);
    }

    #[test]
    fn icon_cells_respect_display_width() {
        let theme = IconTheme::default();
        let single = theme
            .icon_text(
                Icon {
                    kind: IconKind::Rust,
                    color: theme::text_color,
                },
                false,
            )
            .expect("single width");
        assert_eq!(UnicodeWidthStr::width(single.as_str()), 2);

        let wide = theme
            .icon_text(
                Icon {
                    kind: IconKind::Rust,
                    color: theme::text_color,
                },
                true,
            )
            .expect("ascii width");
        assert_eq!(UnicodeWidthStr::width(wide.as_str()), 5);

        let override_theme = IconTheme {
            overrides: HashMap::from([(IconKind::DefaultFile, "界".to_owned())]),
            warnings: Vec::new(),
        };
        let wide = override_theme
            .icon_text(default_file_icon(), false)
            .expect("override width");
        assert_eq!(UnicodeWidthStr::width(wide.as_str()), 2);
    }

    #[test]
    fn icon_overrides_hot_reload_from_workspace() {
        let directory = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            directory.path().join(".anvil.toml"),
            "[ui.icons]\nrust = \"A\"\n",
        )
        .expect("write");
        let mut model = crate::Model::new(crate::EditorState::from_text(""), None);
        model.workspace.path = directory.path().to_path_buf();
        model.reload_icons();
        assert_eq!(
            model
                .appearance
                .icons
                .glyph(icon_for("x.rs").expect("rust"), false),
            "A"
        );
        std::fs::write(
            directory.path().join(".anvil.toml"),
            "[ui.icons]\nrust = \"B\"\n",
        )
        .expect("write");
        model.appearance.icons_checked_at = None;
        model.poll_icons();
        assert_eq!(
            model
                .appearance
                .icons
                .glyph(icon_for("x.rs").expect("rust"), false),
            "B"
        );
    }

    #[test]
    fn ascii_fallback_uses_text_labels() {
        let icon = folder_icon(false);
        assert_eq!(icon_text_with(icon, true).as_deref(), Some("[-] "));
        assert_eq!(nerd_glyph(IconKind::FolderOpen), "\u{e5fd}");
    }

    #[test]
    fn config_overrides_are_loaded_and_empty_values_are_ignored() {
        let directory = tempfile::tempdir().expect("tempdir");
        fs::write(
            directory.path().join(".anvil.toml"),
            "[ui.icons]\nrust = \"🦀\"\ndefault_file = \"📄\"\ntoml = \"\"\n",
        )
        .expect("write");
        let theme = IconTheme::load(directory.path()).expect("load");
        assert_eq!(theme.glyph(icon_for("x.rs").expect("rust"), false), "🦀");
        assert_eq!(theme.glyph(default_file_icon(), false), "📄");
        assert_eq!(
            theme.glyph(icon_for("x.toml").expect("toml"), false),
            "\u{e6b2}"
        );
    }

    #[test]
    fn wide_icon_overrides_are_ignored_with_warning() {
        let directory = tempfile::tempdir().expect("tempdir");
        fs::write(
            directory.path().join(".anvil.toml"),
            "[ui.icons]\nrust = \"测A\"\n",
        )
        .expect("write");
        let theme = IconTheme::load(directory.path()).expect("load");
        assert_eq!(
            theme.glyph(icon_for("x.rs").expect("rust"), false),
            nerd_glyph(IconKind::Rust)
        );
        assert!(!theme.warnings.is_empty());
    }

    #[test]
    fn invalid_icon_file_keeps_previous_overrides() {
        let directory = tempfile::tempdir().expect("tempdir");
        let config = directory.path().join(".anvil.toml");
        fs::write(&config, "[ui.icons]\nrust = \"A\"\n").expect("write");
        let mut model = crate::Model::new(crate::EditorState::from_text(""), None);
        model.workspace.path = directory.path().to_path_buf();
        model.reload_icons();
        assert_eq!(
            model
                .appearance
                .icons
                .glyph(icon_for("x.rs").expect("rust"), false),
            "A"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        fs::write(&config, "[ui.icons\nrust = \"B\"\n").expect("write");
        model.appearance.icons_checked_at = None;
        model.poll_icons();
        assert_eq!(
            model
                .appearance
                .icons
                .glyph(icon_for("x.rs").expect("rust"), false),
            "A"
        );
        assert!(
            format!("{:?}", model.ui.notifications).contains("icons"),
            "missing icon warning"
        );
    }
}
