//! Color inspection and ANSI-256 quantization.

use super::*;

pub fn color_is_light(color: Color) -> bool {
    relative_luminance(color).is_some_and(|luminance| luminance > 0.1791)
}

pub fn relative_luminance(color: Color) -> Option<f64> {
    let (red, green, blue) = color_rgb(color)?;
    let channel = |value: u8| {
        let value = f64::from(value) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    Some(0.2126 * channel(red) + 0.7152 * channel(green) + 0.0722 * channel(blue))
}

pub fn color_rgb(color: Color) -> Option<(u8, u8, u8)> {
    match color {
        Color::Rgb(red, green, blue) => Some((red, green, blue)),
        Color::Indexed(index) => Some(indexed_rgb(index)),
        Color::Black => Some((0, 0, 0)),
        Color::Red => Some((128, 0, 0)),
        Color::Green => Some((0, 128, 0)),
        Color::Yellow => Some((128, 128, 0)),
        Color::Blue => Some((0, 0, 128)),
        Color::Magenta => Some((128, 0, 128)),
        Color::Cyan => Some((0, 128, 128)),
        Color::Gray => Some((192, 192, 192)),
        Color::DarkGray => Some((128, 128, 128)),
        Color::LightRed => Some((255, 0, 0)),
        Color::LightGreen => Some((0, 255, 0)),
        Color::LightYellow => Some((255, 255, 0)),
        Color::LightBlue => Some((0, 0, 255)),
        Color::LightMagenta => Some((255, 0, 255)),
        Color::LightCyan => Some((0, 255, 255)),
        Color::White => Some((255, 255, 255)),
        Color::Reset => None,
    }
}

/// Mixes `color` over `base`; `alpha` 0 keeps the base and 1 keeps the color.
pub fn blend(color: Color, base: Color, alpha: f32) -> Color {
    let (Some((red, green, blue)), Some((base_red, base_green, base_blue))) =
        (color_rgb(color), color_rgb(base))
    else {
        return color;
    };
    let alpha = alpha.clamp(0.0, 1.0);
    let mix = |base: u8, value: u8| {
        (f32::from(base) + (f32::from(value) - f32::from(base)) * alpha).round() as u8
    };
    super::degrade_color(Color::Rgb(
        mix(base_red, red),
        mix(base_green, green),
        mix(base_blue, blue),
    ))
}

pub fn indexed_rgb(index: u8) -> (u8, u8, u8) {
    const ANSI: [(u8, u8, u8); 16] = [
        (0, 0, 0),
        (128, 0, 0),
        (0, 128, 0),
        (128, 128, 0),
        (0, 0, 128),
        (128, 0, 128),
        (0, 128, 128),
        (192, 192, 192),
        (128, 128, 128),
        (255, 0, 0),
        (0, 255, 0),
        (255, 255, 0),
        (0, 0, 255),
        (255, 0, 255),
        (0, 255, 255),
        (255, 255, 255),
    ];
    if index < 16 {
        return ANSI[usize::from(index)];
    }
    if index >= 232 {
        let value = 8 + (index - 232) * 10;
        return (value, value, value);
    }
    let cube = index - 16;
    let levels = [0u8, 95, 135, 175, 215, 255];
    (
        levels[usize::from(cube / 36)],
        levels[usize::from((cube / 6) % 6)],
        levels[usize::from(cube % 6)],
    )
}

fn map_theme_colors(theme: &Theme, map: impl Fn(Color) -> Color) -> Theme {
    let mut theme = *theme;
    for color in [
        &mut theme.bg,
        &mut theme.surface,
        &mut theme.surface_alt,
        &mut theme.code_block_bg,
        &mut theme.border,
        &mut theme.text,
        &mut theme.muted,
        &mut theme.dim,
        &mut theme.accent,
        &mut theme.selection,
        &mut theme.success,
        &mut theme.warning,
        &mut theme.error,
        &mut theme.magenta,
        &mut theme.white,
        &mut theme.syntax_keyword,
        &mut theme.syntax_string,
        &mut theme.syntax_comment,
        &mut theme.syntax_number,
        &mut theme.syntax_function,
        &mut theme.syntax_type,
        &mut theme.syntax_property,
        &mut theme.syntax_constant,
        &mut theme.syntax_heading,
        &mut theme.syntax_link,
        &mut theme.syntax_code,
        &mut theme.syntax_emphasis,
        &mut theme.syntax_list,
        &mut theme.syntax_quote,
        &mut theme.syntax_table,
    ] {
        *color = map(*color);
    }
    for style in theme.status_modes.iter_mut().flatten() {
        style.fg = style.fg.map(&map);
        style.bg = style.bg.map(&map);
    }
    theme
}

pub fn quantize_theme(theme: &Theme) -> Theme {
    map_theme_colors(theme, quantize_color)
}

pub fn quantize_theme_16(theme: &Theme) -> Theme {
    map_theme_colors(theme, quantize_color_16)
}

pub fn monochrome_theme(theme: &Theme) -> Theme {
    map_theme_colors(theme, |_| Color::Reset)
}

pub fn quantize_color(color: Color) -> Color {
    match color {
        Color::Rgb(red, green, blue) => Color::Indexed(nearest_ansi_256(red, green, blue)),
        other => other,
    }
}

pub fn quantize_color_16(color: Color) -> Color {
    let Color::Rgb(red, green, blue) = color else {
        return color;
    };
    let mut nearest = 0;
    let mut distance = u32::MAX;
    for index in 0..16 {
        let (candidate_red, candidate_green, candidate_blue) = indexed_rgb(index);
        let channel = |left: u8, right: u8| {
            let delta = i32::from(left) - i32::from(right);
            (delta * delta) as u32
        };
        let candidate = channel(red, candidate_red)
            + channel(green, candidate_green)
            + channel(blue, candidate_blue);
        if candidate < distance {
            distance = candidate;
            nearest = index;
        }
    }
    Color::Indexed(nearest)
}
