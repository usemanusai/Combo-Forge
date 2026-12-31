use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Theme, ThemePreference};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
    System,
}

impl ThemeMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
            ThemeMode::System => "system",
        }
    }

    pub fn parse(s: &str) -> ThemeMode {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => ThemeMode::Light,
            "system" | "auto" => ThemeMode::System,
            _ => ThemeMode::Dark,
        }
    }

    pub fn preference(&self) -> ThemePreference {
        match self {
            ThemeMode::Dark => ThemePreference::Dark,
            ThemeMode::Light => ThemePreference::Light,
            ThemeMode::System => ThemePreference::System,
        }
    }
}

/// Flat, neutral palette used by every view. No gradients, no glow effects.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub success: Color32,
    pub warn: Color32,
    pub error: Color32,
    pub input_bg: Color32,
}

pub const DARK: Palette = Palette {
    bg: Color32::from_rgb(18, 21, 26),
    panel: Color32::from_rgb(24, 28, 34),
    card: Color32::from_rgb(31, 36, 44),
    border: Color32::from_rgb(48, 55, 66),
    text: Color32::from_rgb(230, 233, 239),
    muted: Color32::from_rgb(154, 164, 178),
    accent: Color32::from_rgb(59, 130, 246),
    accent_text: Color32::from_rgb(255, 255, 255),
    success: Color32::from_rgb(34, 197, 94),
    warn: Color32::from_rgb(245, 158, 11),
    error: Color32::from_rgb(239, 68, 68),
    input_bg: Color32::from_rgb(20, 24, 30),
};

pub const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(244, 246, 249),
    panel: Color32::from_rgb(255, 255, 255),
    card: Color32::from_rgb(255, 255, 255),
    border: Color32::from_rgb(216, 221, 229),
    text: Color32::from_rgb(27, 31, 38),
    muted: Color32::from_rgb(91, 100, 114),
    accent: Color32::from_rgb(37, 99, 235),
    accent_text: Color32::from_rgb(255, 255, 255),
    success: Color32::from_rgb(22, 163, 74),
    warn: Color32::from_rgb(217, 119, 6),
    error: Color32::from_rgb(220, 38, 38),
    input_bg: Color32::from_rgb(248, 249, 251),
};

pub fn palette(theme: Theme) -> Palette {
    match theme {
        Theme::Dark => DARK,
        Theme::Light => LIGHT,
    }
}

pub fn apply(ctx: &egui::Context, mode: ThemeMode) {
    ctx.set_theme(mode.preference());
    ctx.style_mut_of(Theme::Dark, |style| style_for(style, DARK));
    ctx.style_mut_of(Theme::Light, |style| style_for(style, LIGHT));
}

fn style_for(style: &mut egui::Style, p: Palette) {
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.interact_size = egui::vec2(40.0, 26.0);
    style.spacing.indent = 16.0;
    style.spacing.scroll.bar_width = 10.0;

    style.text_styles.insert(TextStyle::Small, FontId::new(11.5, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Heading, FontId::new(20.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace));

    let v = &mut style.visuals;
    v.dark_mode = p.bg == DARK.bg;
    v.override_text_color = Some(p.text);
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.input_bg;
    v.faint_bg_color = p.card;
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.accent.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.window_stroke = Stroke::new(1.0, p.border);

    let radius = CornerRadius::same(6);
    v.widgets.noninteractive.bg_fill = p.card;
    v.widgets.noninteractive.weak_bg_fill = p.card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.noninteractive.corner_radius = radius;

    v.widgets.inactive.bg_fill = p.card;
    v.widgets.inactive.weak_bg_fill = p.card;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.corner_radius = radius;

    v.widgets.hovered.bg_fill = p.border;
    v.widgets.hovered.weak_bg_fill = p.border;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.corner_radius = radius;

    v.widgets.active.bg_fill = p.accent;
    v.widgets.active.weak_bg_fill = p.accent;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.accent_text);
    v.widgets.active.corner_radius = radius;

    v.widgets.open.bg_fill = p.card;
    v.widgets.open.weak_bg_fill = p.card;
    v.widgets.open.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.open.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.open.corner_radius = radius;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_mode_parses_and_round_trips() {
        for m in [ThemeMode::Dark, ThemeMode::Light, ThemeMode::System] {
            assert_eq!(ThemeMode::parse(m.as_str()), m);
        }
        assert_eq!(ThemeMode::parse("LIGHT"), ThemeMode::Light);
        assert_eq!(ThemeMode::parse("auto"), ThemeMode::System);
        assert_eq!(ThemeMode::parse("unknown"), ThemeMode::Dark);
    }
}
