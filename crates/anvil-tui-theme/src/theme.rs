//! Semantic terminal palettes with WCAG-AA text contrast.
//!
//! The TUI owns its background instead of inheriting the terminal theme so
//! syntax and chrome colors stay readable across terminal profiles.
use anvil_tui_kit::supports_truecolor;
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use ratatui::style::{Color, Modifier, Style};

mod color;
pub use color::*;
mod style;
pub use style::*;
mod custom;
use custom::{CustomTheme, parse_theme_file};
mod palette;
use palette::BUILTINS;

const BUILTIN_ALIASES: &[(&str, &str)] = &[
    ("tokyo-night", "tokyonight"),
    ("catppuccin", "catppuccin-mocha"),
    ("gruvbox", "gruvbox-dark"),
    ("solarized", "solarized-light"),
];

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub name: &'static str,
    pub bg: Color,
    pub surface: Color,
    pub surface_alt: Color,
    pub code_block_bg: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub dim: Color,
    pub accent: Color,
    pub selection: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub magenta: Color,
    pub white: Color,
    pub syntax_keyword: Color,
    pub syntax_string: Color,
    pub syntax_comment: Color,
    pub syntax_number: Color,
    pub syntax_function: Color,
    pub syntax_type: Color,
    pub syntax_property: Color,
    pub syntax_constant: Color,
    pub syntax_heading: Color,
    pub syntax_link: Color,
    pub syntax_code: Color,
    pub syntax_emphasis: Color,
    pub syntax_list: Color,
    pub syntax_quote: Color,
    pub syntax_table: Color,
    pub syntax_modifiers: [Modifier; 15],
    pub status_modes: [Option<Style>; 7],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Fixed(&'static str),
    Auto {
        dark: &'static str,
        light: &'static str,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorProfile {
    TrueColor,
    Ansi256,
    Ansi16,
    NoColor,
    Dumb,
}

impl ColorProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TrueColor => "truecolor",
            Self::Ansi256 => "256-color",
            Self::Ansi16 => "16-color",
            Self::NoColor => "no-color",
            Self::Dumb => "dumb",
        }
    }
}

thread_local! {
    static ACTIVE: Cell<&'static Theme> = const { Cell::new(&Theme::ANVIL_DARK) };
    static BASE_ACTIVE: Cell<&'static Theme> = const { Cell::new(&Theme::ANVIL_DARK) };
    static HIGH_CONTRAST: Cell<bool> = const { Cell::new(false) };
    static CHOICE: RefCell<Choice> = const { RefCell::new(Choice::Fixed("anvil-dark")) };
    static AUTO: Cell<(&'static str, &'static str)> =
        const { Cell::new(("anvil-dark", "solarized-light")) };
    static RUNTIME: RefCell<Option<Choice>> = const { RefCell::new(None) };
    static BACKGROUND_IS_LIGHT: Cell<Option<bool>> = const { Cell::new(None) };
    static CUSTOM: RefCell<Vec<CustomTheme>> = const { RefCell::new(Vec::new()) };
    static THEME_DIR_MTIME: Cell<Option<SystemTime>> = const { Cell::new(None) };
    static LAST_RELOAD_CHECK: Cell<Option<Instant>> = const { Cell::new(None) };
    static WARNINGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static COLOR_PROFILE: Cell<Option<ColorProfile>> = const { Cell::new(None) };
    static ACTIVE_GENERATION: Cell<u64> = const { Cell::new(0) };
}

fn detect_color_profile() -> ColorProfile {
    let term = std::env::var("TERM")
        .unwrap_or_default()
        .to_ascii_lowercase();
    if term == "dumb" {
        return ColorProfile::Dumb;
    }
    if std::env::var_os("NO_COLOR").is_some() {
        return ColorProfile::NoColor;
    }
    if supports_truecolor() {
        return ColorProfile::TrueColor;
    }
    if term.contains("256color") {
        ColorProfile::Ansi256
    } else {
        ColorProfile::Ansi16
    }
}

pub fn profile() -> ColorProfile {
    COLOR_PROFILE.with(|profile| profile.get().unwrap_or_else(detect_color_profile))
}

pub fn initialized_profile() -> Option<ColorProfile> {
    COLOR_PROFILE.with(Cell::get)
}

#[cfg(test)]
fn set_color_profile_for_test(profile: ColorProfile) {
    COLOR_PROFILE.with(|current| current.set(Some(profile)));
    refresh_active();
}

pub fn init_color_support() {
    let profile = detect_color_profile();
    COLOR_PROFILE.with(|current| current.set(Some(profile)));
    refresh_active();
}

fn refresh_active() {
    let mut theme = BASE_ACTIVE.with(Cell::get);
    if HIGH_CONTRAST.with(Cell::get) {
        theme = Box::leak(Box::new(high_contrast_theme(theme)));
    }
    theme = Box::leak(Box::new(match profile() {
        ColorProfile::TrueColor => *theme,
        ColorProfile::Ansi256 => quantize_theme(theme),
        ColorProfile::Ansi16 => quantize_theme_16(theme),
        ColorProfile::NoColor | ColorProfile::Dumb => monochrome_theme(theme),
    }));
    ACTIVE.with(|active| active.set(theme));
    ACTIVE_GENERATION.with(|generation| generation.set(generation.get().wrapping_add(1)));
}

pub fn generation() -> u64 {
    ACTIVE_GENERATION.with(Cell::get)
}

fn theme_dir() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("ANVIL_THEMES") {
        let path = PathBuf::from(path);
        if !path.as_os_str().is_empty() {
            return Some(path);
        }
    }
    if let Some(config) = std::env::var_os("XDG_CONFIG_HOME") {
        let path = PathBuf::from(config).join("anvil/themes");
        if !path.as_os_str().is_empty() {
            return Some(path);
        }
    }
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config/anvil/themes"))
}

pub fn load_custom_themes() -> Result<(), String> {
    let Some(directory) = theme_dir() else {
        return Ok(());
    };
    load_custom_themes_from(&directory)
}

pub fn load_custom_themes_from(directory: &Path) -> Result<(), String> {
    let old = CUSTOM.with(|custom| custom.borrow().clone());
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            CUSTOM.with(|current| current.borrow_mut().clear());
            WARNINGS.with(|warnings| warnings.borrow_mut().clear());
            return Ok(());
        }
        Err(error) => {
            return Err(format!("theme directory {}: {error}", directory.display()));
        }
    };
    let mut paths = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("toml") {
            paths.push(path);
        }
    }
    paths.sort();
    let mut custom = Vec::new();
    let mut warnings = Vec::new();
    for path in paths {
        let source = match fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) => {
                warnings.push(format!("{}: {error}", path.display()));
                continue;
            }
        };
        if let Some(previous) = old
            .iter()
            .find(|theme| theme.path == path && theme.source == source)
        {
            warnings.extend(previous.warnings.iter().cloned());
            custom.push(previous.clone());
            continue;
        }
        let parsed = match parse_theme_file(&path, &source) {
            Ok(parsed) => parsed,
            Err(error) => {
                warnings.push(format!("{}: {error}", path.display()));
                continue;
            }
        };
        let file_warnings = parsed
            .warnings
            .into_iter()
            .map(|warning| format!("{}: {warning}", path.display()))
            .collect::<Vec<_>>();
        warnings.extend(file_warnings.iter().cloned());
        custom.push(CustomTheme {
            path,
            source,
            theme: Box::leak(Box::new(parsed.theme)),
            warnings: file_warnings,
        });
    }
    CUSTOM.with(|current| *current.borrow_mut() = custom);
    WARNINGS.with(|current| *current.borrow_mut() = warnings);
    Ok(())
}

pub fn custom_theme_warnings() -> Vec<String> {
    WARNINGS.with(|warnings| warnings.borrow().clone())
}

fn apply_color(target: &mut Color, value: Option<&str>, field: &str, warnings: &mut Vec<String>) {
    let Some(value) = value else {
        return;
    };
    match parse_color(value) {
        Ok(color) => *target = color,
        Err(error) => warnings.push(format!("{field}: {error}")),
    }
}

fn parse_color(value: &str) -> Result<Color, String> {
    let value = value.trim();
    if let Some(hex) = value.strip_prefix('#') {
        if hex.len() != 6 {
            return Err(format!("invalid hex color {value:?}"));
        }
        let red = u8::from_str_radix(&hex[0..2], 16)
            .map_err(|_| format!("invalid hex color {value:?}"))?;
        let green = u8::from_str_radix(&hex[2..4], 16)
            .map_err(|_| format!("invalid hex color {value:?}"))?;
        let blue = u8::from_str_radix(&hex[4..6], 16)
            .map_err(|_| format!("invalid hex color {value:?}"))?;
        return Ok(degrade_color(Color::Rgb(red, green, blue)));
    }
    if let Some(index) = value.strip_prefix("color") {
        let index = index
            .parse::<u8>()
            .map_err(|_| format!("invalid ANSI color {value:?}"))?;
        if index > 15 {
            return Err(format!("invalid ANSI color {value:?}"));
        }
        return Ok(Color::Indexed(index));
    }
    let color = match value {
        "black" => Color::Black,
        "red" => Color::Red,
        "green" => Color::Green,
        "yellow" => Color::Yellow,
        "blue" => Color::Blue,
        "magenta" => Color::Magenta,
        "cyan" => Color::Cyan,
        "white" => Color::White,
        "bright_black" | "gray" => Color::DarkGray,
        "bright_red" => Color::LightRed,
        "bright_green" => Color::LightGreen,
        "bright_yellow" => Color::LightYellow,
        "bright_blue" => Color::LightBlue,
        "bright_magenta" => Color::LightMagenta,
        "bright_cyan" => Color::LightCyan,
        "bright_white" => Color::White,
        "reset" | "default" => Color::Reset,
        _ => return Err(format!("unknown color {value:?}")),
    };
    Ok(color)
}

fn degrade_color(color: Color) -> Color {
    match profile() {
        ColorProfile::TrueColor => color,
        ColorProfile::Ansi256 => quantize_color(color),
        ColorProfile::Ansi16 => quantize_color_16(color),
        ColorProfile::NoColor | ColorProfile::Dumb => Color::Reset,
    }
}

fn nearest_ansi_256(red: u8, green: u8, blue: u8) -> u8 {
    let to_cube = |value: u8| -> u8 {
        if value < 48 {
            0
        } else if value < 115 {
            1
        } else {
            ((value as u16 - 35) / 40).min(5) as u8
        }
    };
    let r = to_cube(red);
    let g = to_cube(green);
    let b = to_cube(blue);
    16 + 36 * r + 6 * g + b
}

fn theme_signature(directory: &Path) -> Option<SystemTime> {
    let entries = fs::read_dir(directory).ok()?;
    let mut signature = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("toml") {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let Ok(modified) = metadata.modified() else {
            continue;
        };
        signature = Some(signature.map_or(modified, |current: SystemTime| current.max(modified)));
    }
    signature
}

pub fn reload_custom_if_changed() -> Result<bool, String> {
    let now = Instant::now();
    let should_check = LAST_RELOAD_CHECK.with(|last| {
        let due = last
            .get()
            .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(1));
        if due {
            last.set(Some(now));
        }
        due
    });
    if !should_check {
        return Ok(false);
    }
    let Some(directory) = theme_dir() else {
        return Ok(false);
    };
    let Some(modified) = theme_signature(&directory) else {
        return Ok(false);
    };
    if THEME_DIR_MTIME.with(Cell::get) == Some(modified) {
        return Ok(false);
    }
    THEME_DIR_MTIME.with(|current| current.set(Some(modified)));
    load_custom_themes_from(&directory)?;
    if let Choice::Fixed(name) = choice()
        && let Some(theme) = CUSTOM.with(|custom| {
            custom
                .borrow()
                .iter()
                .find(|theme| theme.theme.name == name)
                .map(|theme| theme.theme)
        })
    {
        activate(theme);
        CHOICE.with(|current| *current.borrow_mut() = Choice::Fixed(theme.name));
    }
    Ok(true)
}

fn active() -> &'static Theme {
    ACTIVE.with(Cell::get)
}

fn resolve(name: &str) -> Result<&'static Theme, String> {
    let canonical_name = BUILTIN_ALIASES
        .iter()
        .find(|(alias, _)| alias.eq_ignore_ascii_case(name))
        .map(|(_, canonical)| *canonical)
        .unwrap_or(name);
    if let Some(theme) = BUILTINS
        .iter()
        .find(|theme| theme.name.eq_ignore_ascii_case(canonical_name))
    {
        return Ok(theme);
    }
    if let Some(theme) = CUSTOM.with(|custom| {
        custom
            .borrow()
            .iter()
            .find(|theme| theme.theme.name.eq_ignore_ascii_case(name))
            .map(|theme| theme.theme)
    }) {
        return Ok(theme);
    }
    Err(format!(
        "unknown theme {name:?}; available: {}",
        names().join(", ")
    ))
}

pub fn canonical(name: &str) -> Result<&'static str, String> {
    resolve(name).map(|theme| theme.name)
}

pub fn set_high_contrast(enabled: bool) {
    HIGH_CONTRAST.with(|value| value.set(enabled));
    refresh_active();
}

fn activate(theme: &'static Theme) {
    BASE_ACTIVE.with(|active| active.set(theme));
    refresh_active();
}

fn high_contrast_theme(theme: &Theme) -> Theme {
    let mut theme = *theme;
    let light = color_is_light(theme.bg);
    if light {
        theme.text = Color::Rgb(0, 0, 0);
        theme.muted = Color::Rgb(30, 30, 30);
        theme.dim = Color::Rgb(45, 45, 45);
        theme.border = Color::Rgb(50, 50, 50);
    } else {
        theme.text = Color::Rgb(255, 255, 255);
        theme.muted = Color::Rgb(220, 220, 220);
        theme.dim = Color::Rgb(195, 195, 195);
        theme.border = Color::Rgb(150, 150, 150);
    }
    theme.selection = Color::Rgb(0, 70, 160);
    theme
}

pub fn set_background_is_light(value: Option<bool>) {
    BACKGROUND_IS_LIGHT.with(|background| background.set(value));
}

fn terminal_is_light() -> bool {
    if let Some(value) = BACKGROUND_IS_LIGHT.with(Cell::get) {
        return value;
    }
    std::env::var("COLORFGBG")
        .ok()
        .and_then(|value| {
            value
                .rsplit(';')
                .next()
                .and_then(|background| background.parse::<u8>().ok())
        })
        .is_some_and(|background| background >= 8)
}

pub fn apply_choice(choice: Choice, runtime: bool) -> Result<(), String> {
    let (dark, light, selected) = match choice {
        Choice::Fixed(name) => {
            let theme = resolve(name)?;
            (theme, theme, theme)
        }
        Choice::Auto { dark, light } => {
            let dark_theme = resolve(dark)?;
            let light_theme = resolve(light)?;
            let selected = if terminal_is_light() {
                light_theme
            } else {
                dark_theme
            };
            (dark_theme, light_theme, selected)
        }
    };
    if matches!(choice, Choice::Auto { .. }) {
        AUTO.with(|auto| auto.set((dark.name, light.name)));
    }
    activate(selected);
    CHOICE.with(|current| *current.borrow_mut() = choice);
    if runtime {
        RUNTIME.with(|current| *current.borrow_mut() = Some(choice));
    }
    Ok(())
}

pub fn names() -> Vec<&'static str> {
    let mut names = BUILTINS.iter().map(|theme| theme.name).collect::<Vec<_>>();
    CUSTOM.with(|custom| {
        names.extend(custom.borrow().iter().map(|theme| theme.theme.name));
    });
    names
}

pub fn name() -> &'static str {
    active().name
}

pub fn choice() -> Choice {
    CHOICE.with(|choice| *choice.borrow())
}

pub fn runtime_choice() -> Option<Choice> {
    RUNTIME.with(|choice| *choice.borrow())
}

pub fn auto_mapping() -> (&'static str, &'static str) {
    AUTO.with(Cell::get)
}

pub fn set_theme(name: &str) -> Result<(), String> {
    let theme = resolve(name)?;
    apply_choice(Choice::Fixed(theme.name), true)
}

pub fn set_startup_theme(name: &str) -> Result<(), String> {
    let theme = resolve(name)?;
    apply_choice(Choice::Fixed(theme.name), false)
}

pub fn set_auto(dark: &str, light: &str) -> Result<(), String> {
    let dark = resolve(dark)?;
    let light = resolve(light)?;
    apply_choice(
        Choice::Auto {
            dark: dark.name,
            light: light.name,
        },
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color) -> f64 {
        relative_luminance(color).expect("theme color has RGB representation")
    }

    fn contrast(left: Color, right: Color) -> f64 {
        let left = luminance(left);
        let right = luminance(right);
        (left.max(right) + 0.05) / (left.min(right) + 0.05)
    }

    #[test]
    fn builtin_palettes_meet_wcag_aa_for_normal_text() {
        for theme in BUILTINS {
            for color in [
                theme.text,
                theme.muted,
                theme.dim,
                theme.accent,
                theme.success,
                theme.warning,
                theme.error,
                theme.magenta,
                theme.syntax_keyword,
                theme.syntax_string,
                theme.syntax_comment,
                theme.syntax_number,
                theme.syntax_function,
                theme.syntax_type,
                theme.syntax_property,
                theme.syntax_constant,
            ] {
                assert!(
                    contrast(color, theme.bg) >= 4.5,
                    "{}: {color:?} has insufficient contrast on the background",
                    theme.name
                );
                assert!(
                    contrast(color, theme.surface) >= 4.5,
                    "{}: {color:?} has insufficient contrast on panels",
                    theme.name
                );
            }
            assert!(
                contrast(theme.white, theme.selection) >= 4.5,
                "{}: selection foreground",
                theme.name
            );
            assert!(
                contrast(theme.bg, theme.accent) >= 4.5,
                "{}: accent badge",
                theme.name
            );
            for color in [theme.success, theme.warning, theme.error, theme.magenta] {
                assert!(
                    contrast(theme.bg, color) >= 4.5,
                    "{}: {color:?} badge",
                    theme.name
                );
            }
            for style in theme.status_modes.iter().flatten() {
                let foreground = style.fg.unwrap_or(theme.text);
                let background = style.bg.unwrap_or(theme.bg);
                assert!(
                    contrast(foreground, background) >= 4.5,
                    "{}: status mode contrast",
                    theme.name
                );
            }
        }
    }

    #[test]
    fn high_contrast_theme_uses_readable_text() {
        let theme = high_contrast_theme(&Theme::ANVIL_DARK);
        assert_eq!(theme.text, Color::Rgb(255, 255, 255));
        assert!(contrast(theme.text, theme.bg) >= 7.0);
        assert!(contrast(theme.muted, theme.bg) >= 4.5);
    }

    #[test]
    fn high_contrast_detects_degraded_light_backgrounds() {
        let light = high_contrast_theme(&Theme::SOLARIZED_LIGHT);
        assert_eq!(light.text, Color::Rgb(0, 0, 0));
        let degraded = quantize_theme(&Theme::SOLARIZED_LIGHT);
        assert!(matches!(degraded.bg, Color::Indexed(_)));
        let light = high_contrast_theme(&degraded);
        assert_eq!(light.text, Color::Rgb(0, 0, 0));
        assert!(color_is_light(light.bg));
    }

    #[test]
    fn color_profiles_quantize_to_ansi_and_monochrome() {
        let sixteen = quantize_theme_16(&Theme::ANVIL_DARK);
        assert!(matches!(sixteen.bg, Color::Indexed(index) if index < 16));
        assert!(matches!(sixteen.text, Color::Indexed(index) if index < 16));
        assert_eq!(quantize_color_16(Color::Rgb(255, 0, 0)), Color::Indexed(9));
        let monochrome = monochrome_theme(&Theme::ANVIL_DARK);
        assert_eq!(monochrome.bg, Color::Reset);
        assert_eq!(monochrome.text, Color::Reset);
        assert_eq!(ColorProfile::TrueColor.as_str(), "truecolor");
        assert_eq!(ColorProfile::NoColor.as_str(), "no-color");
        assert_eq!(ColorProfile::Dumb.as_str(), "dumb");
    }

    #[test]
    fn high_contrast_uses_wcag_lightness() {
        for color in [
            Color::LightGreen,
            Color::White,
            Color::LightYellow,
            Color::LightRed,
            Color::LightMagenta,
        ] {
            assert!(color_is_light(color), "{color:?}");
        }
        for color in [Color::Black, Color::Red, Color::Blue] {
            assert!(!color_is_light(color), "{color:?}");
        }
        assert!(contrast(Color::LightRed, Color::Black) > contrast(Color::LightRed, Color::White));
        assert!(
            contrast(Color::LightMagenta, Color::Black)
                > contrast(Color::LightMagenta, Color::White)
        );
    }

    #[test]
    fn lists_curated_builtins() {
        for name in [
            "anvil-dark",
            "tokyonight",
            "one-dark",
            "gruvbox-dark",
            "nord",
            "catppuccin-mocha",
            "solarized-light",
        ] {
            assert!(names().contains(&name), "{name}");
        }
        for name in ["boxpigma", "omp-kde", "helix-base16", "cyberpunk-volt"] {
            assert!(!names().contains(&name), "{name}");
        }
    }

    #[test]
    fn resolves_legacy_theme_aliases() {
        for (alias, canonical_name) in [
            ("tokyo-night", "tokyonight"),
            ("catppuccin", "catppuccin-mocha"),
            ("gruvbox", "gruvbox-dark"),
            ("solarized", "solarized-light"),
        ] {
            assert_eq!(canonical(alias).expect("alias"), canonical_name);
        }
    }

    #[test]
    fn quantizes_builtin_rgb_colors_for_ansi_terminals() {
        let theme = quantize_theme(&Theme::ANVIL_DARK);
        assert!(matches!(theme.bg, Color::Indexed(_)));
        assert!(matches!(theme.text, Color::Indexed(_)));
        assert!(matches!(theme.accent, Color::Indexed(_)));
    }

    #[test]
    fn parses_custom_theme_colors_and_ansi_names() {
        assert_eq!(parse_color("color5").expect("ansi"), Color::Indexed(5));
        assert_eq!(parse_color("bright_blue").expect("named"), Color::LightBlue);
        assert!(parse_color("#GGGGGG").is_err());
        assert!(parse_color("not-a-color").is_err());
        assert_eq!(nearest_ansi_256(255, 0, 0), 196);
    }

    #[test]
    fn loads_custom_theme_and_switches_instantly() {
        set_color_profile_for_test(ColorProfile::TrueColor);
        let directory = tempfile::tempdir().expect("tempdir");
        fs::write(
            directory.path().join("cyberpunk.toml"),
            "[ui]\nbackground = \"#101010\"\nforeground = \"#eeeeee\"\nselection = \"color5\"\ncursorline = \"#202020\"\n[syntax]\nkeyword = { fg = \"#ff00aa\", bold = true }\n[status]\nmode_normal = { bg = \"#ff00aa\", fg = \"color0\" }\nmode_insert = { bg = \"#00ff00\", fg = \"color0\" }\n",
        )
        .expect("write");
        load_custom_themes_from(directory.path()).expect("load");
        assert!(names().contains(&"cyberpunk"));
        set_theme("cyberpunk").expect("switch");
        assert_eq!(name(), "cyberpunk");
        assert_eq!(selection(), parse_color("color5").expect("ansi"));
        assert_eq!(syntax_keyword(), parse_color("#ff00aa").expect("hex"));
        assert!(syntax_modifier(0).contains(Modifier::BOLD));
        assert_eq!(
            mode_normal_badge().fg,
            Some(parse_color("color0").expect("ansi"))
        );
        assert_eq!(
            mode_normal_badge().bg,
            Some(parse_color("#ff00aa").expect("hex"))
        );
        assert_eq!(
            mode_insert_badge().bg,
            Some(parse_color("#00ff00").expect("hex"))
        );
        set_startup_theme("anvil-dark").expect("reset");
    }

    #[test]
    fn theme_signature_skips_unreadable_entries() {
        let directory = tempfile::tempdir().expect("tempdir");
        fs::write(
            directory.path().join("valid.toml"),
            "[ui]\nbackground = \"#101010\"\n",
        )
        .expect("write");
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            directory.path().join("missing-target"),
            directory.path().join("broken.toml"),
        )
        .expect("symlink");
        assert!(theme_signature(directory.path()).is_some());
    }

    #[test]
    fn invalid_custom_theme_field_degrades_and_keeps_siblings() {
        let directory = tempfile::tempdir().expect("tempdir");
        fs::write(
            directory.path().join("broken.toml"),
            "[ui]\nbackground = \"#GGGGGG\"\nforeground = \"#eeeeee\"\n",
        )
        .expect("write");
        fs::write(
            directory.path().join("valid.toml"),
            "[ui]\nbackground = \"#101010\"\n",
        )
        .expect("write");
        load_custom_themes_from(directory.path()).expect("load");
        assert!(names().contains(&"broken"));
        assert!(names().contains(&"valid"));
        assert_eq!(
            resolve("broken").expect("broken theme").bg,
            Theme::ANVIL_DARK.bg
        );
        let warnings = custom_theme_warnings();
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("broken.toml") && warning.contains("ui.background")),
            "{warnings:?}"
        );
    }

    #[test]
    fn theme_switch_rejects_unknown_names() {
        let original = name();
        let error = set_theme("missing").expect_err("unknown theme");
        assert!(error.contains("available:"));
        assert_eq!(name(), original);
    }

    #[test]
    fn auto_mode_uses_detected_background() {
        set_background_is_light(Some(true));
        apply_choice(
            Choice::Auto {
                dark: "nord",
                light: "solarized-light",
            },
            true,
        )
        .expect("light auto");
        assert_eq!(name(), "solarized-light");
        set_background_is_light(Some(false));
        apply_choice(
            Choice::Auto {
                dark: "nord",
                light: "solarized-light",
            },
            true,
        )
        .expect("dark auto");
        assert_eq!(name(), "nord");
        set_background_is_light(None);
        set_startup_theme("anvil-dark").expect("reset");
    }
}
