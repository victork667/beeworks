use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Visuals};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeePalette {
    pub dark: bool,
    pub bg_obsidian: Color32,
    pub bg_canvas_bed: Color32,
    pub bg_graphite: Color32,
    pub bg_surface: Color32,
    pub bg_elevated: Color32,
    pub bg_hover: Color32,
    pub bg_input: Color32,
    pub border_hair: Color32,
    pub grid_minor: Color32,
    pub grid_major: Color32,
    pub ink_primary: Color32,
    pub ink_secondary: Color32,
    pub ink_muted: Color32,
    pub gold_primary: Color32,
    pub gold_hover: Color32,
    pub gold_pressed: Color32,
    pub gold_tint: Color32,
    pub gold_on_fill: Color32,
    pub state_preview: Color32,
    pub state_ready: Color32,
    pub state_ready_track: Color32,
    pub state_alert: Color32,
    pub conn_on_fill: Color32,
}

// BeeWorks Official ZERO-RED Palette (Linux Adwaita Dark + Amber Gold)
pub const DARK_PALETTE: BeePalette = BeePalette {
    dark: true,
    bg_obsidian: Color32::from_rgb(0x0D, 0x0E, 0x10),
    bg_canvas_bed: Color32::from_rgb(0x11, 0x13, 0x17),
    bg_graphite: Color32::from_rgb(0x14, 0x16, 0x1B),
    bg_surface: Color32::from_rgb(0x1A, 0x1D, 0x24),
    bg_elevated: Color32::from_rgb(0x22, 0x26, 0x2F),
    bg_hover: Color32::from_rgb(0x2B, 0x30, 0x3C),
    bg_input: Color32::from_rgb(0x0F, 0x11, 0x15),
    border_hair: Color32::from_rgb(0x27, 0x2B, 0x36),
    grid_minor: Color32::from_rgb(0x1B, 0x1E, 0x24),
    grid_major: Color32::from_rgb(0x23, 0x27, 0x30),
    ink_primary: Color32::from_rgb(0xF4, 0xF5, 0xF7),
    ink_secondary: Color32::from_rgb(0xC6, 0xCB, 0xD4),
    ink_muted: Color32::from_rgb(0x9A, 0xA0, 0xAC),
    gold_primary: Color32::from_rgb(0xF5, 0xB8, 0x00),
    gold_hover: Color32::from_rgb(0xFF, 0xD0, 0x38),
    gold_pressed: Color32::from_rgb(0xC9, 0x95, 0x00),
    gold_tint: Color32::from_rgb(0x2E, 0x26, 0x0C),
    gold_on_fill: Color32::from_rgb(0x0D, 0x0E, 0x10),
    state_preview: Color32::from_rgb(0x38, 0xBD, 0xF8),
    state_ready: Color32::from_rgb(0x2D, 0xD4, 0xBF),
    state_ready_track: Color32::from_rgb(0x19, 0x6F, 0x66),
    state_alert: Color32::from_rgb(0xF5, 0x9E, 0x0B),
    conn_on_fill: Color32::from_rgb(0x16, 0x45, 0x40),
};

// BeeWorks Official ZERO-RED Light Palette (Linux Adwaita Light + Corel Clean)
pub const LIGHT_PALETTE: BeePalette = BeePalette {
    dark: false,
    bg_obsidian: Color32::from_rgb(0xEA, 0xED, 0xF2),
    bg_canvas_bed: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    bg_graphite: Color32::from_rgb(0xF3, 0xF5, 0xF8),
    bg_surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    bg_elevated: Color32::from_rgb(0xE6, 0xEA, 0xF1),
    bg_hover: Color32::from_rgb(0xD9, 0xDF, 0xE9),
    bg_input: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    border_hair: Color32::from_rgb(0xD1, 0xD7, 0xE2),
    grid_minor: Color32::from_rgb(0xEE, 0xF1, 0xF6),
    grid_major: Color32::from_rgb(0xDC, 0xE2, 0xEC),
    ink_primary: Color32::from_rgb(0x18, 0x1B, 0x22),
    ink_secondary: Color32::from_rgb(0x43, 0x4A, 0x57),
    ink_muted: Color32::from_rgb(0x64, 0x6D, 0x7D),
    gold_primary: Color32::from_rgb(0xE0, 0x9E, 0x00),
    gold_hover: Color32::from_rgb(0x9C, 0x72, 0x00),
    gold_pressed: Color32::from_rgb(0xA8, 0x79, 0x00),
    gold_tint: Color32::from_rgb(0xFE, 0xF0, 0xC7),
    gold_on_fill: Color32::from_rgb(0x14, 0x16, 0x1B),
    state_preview: Color32::from_rgb(0x02, 0x84, 0xC7),
    state_ready: Color32::from_rgb(0x0D, 0x94, 0x88),
    state_ready_track: Color32::from_rgb(0x0F, 0x76, 0x6E),
    state_alert: Color32::from_rgb(0xD9, 0x77, 0x06),
    conn_on_fill: Color32::from_rgb(0xCC, 0xFB, 0xF1),
};

pub fn palette(dark: bool) -> BeePalette {
    if dark {
        DARK_PALETTE
    } else {
        LIGHT_PALETTE
    }
}

pub fn from_ui(ui: &egui::Ui) -> BeePalette {
    palette(ui.visuals().dark_mode)
}

pub fn from_ctx(ctx: &egui::Context) -> BeePalette {
    palette(ctx.global_style().visuals.dark_mode)
}

/// Adapts high-luminance layer colors (such as white #FFFFFF) so strokes remain clearly visible on light paper.
pub fn canvas_stroke_color(pal: &BeePalette, raw: Color32) -> Color32 {
    if pal.dark {
        return raw;
    }
    let lum = 0.2126 * (raw.r() as f32) + 0.7152 * (raw.g() as f32) + 0.0722 * (raw.b() as f32);
    if lum > 228.0 {
        Color32::from_rgb(0x1F, 0x24, 0x2D)
    } else if lum > 185.0 {
        Color32::from_rgb(
            (raw.r() as f32 * 0.72) as u8,
            (raw.g() as f32 * 0.72) as u8,
            (raw.b() as f32 * 0.72) as u8,
        )
    } else {
        raw
    }
}

pub fn color_from_hex(hex: &str) -> Color32 {
    let trimmed = hex.trim().trim_start_matches('#');
    if trimmed.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&trimmed[0..2], 16),
            u8::from_str_radix(&trimmed[2..4], 16),
            u8::from_str_radix(&trimmed[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    DARK_PALETTE.gold_primary
}

/// Checks whether a color violates BeeWorks ZERO-RED rule (strong red channel over green/blue).
#[cfg_attr(not(test), allow(dead_code))]
pub fn is_forbidden_red(c: Color32) -> bool {
    let r = c.r() as i16;
    let g = c.g() as i16;
    let b = c.b() as i16;
    r > 130 && (r - g) > 45 && (r - b) > 55 && g < 110
}

pub fn apply_beeworks_theme(ctx: &egui::Context, dark: bool) {
    let pal = palette(dark);
    ctx.set_theme(if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(6.0, 5.0);
        style.spacing.button_padding = egui::vec2(8.0, 4.0);
        style.spacing.window_margin = Margin::same(10);
        style.spacing.indent = 14.0;
        style.spacing.scroll.floating = true;
        style.spacing.scroll.bar_width = 5.0;
        style.spacing.scroll.handle_min_length = 24.0;

        let soft_shadow = egui::Shadow {
            offset: [0, 4],
            blur: if dark { 14 } else { 12 },
            spread: 0,
            color: Color32::from_black_alpha(if dark { 95 } else { 28 }),
        };

        let mut v = if dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        v.dark_mode = dark;
        v.panel_fill = pal.bg_graphite;
        v.window_fill = pal.bg_surface;
        v.faint_bg_color = pal.bg_obsidian;
        v.extreme_bg_color = pal.bg_input;
        v.window_stroke = Stroke::new(1.0, pal.border_hair);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.popup_shadow = soft_shadow;
        v.window_shadow = soft_shadow;

        v.override_text_color = Some(pal.ink_primary);
        v.hyperlink_color = pal.state_preview;
        v.warn_fg_color = pal.gold_hover;
        v.error_fg_color = pal.state_alert; // ZERO RED: alerts use amber, never red

        v.selection.bg_fill = pal.gold_tint;
        v.selection.stroke = Stroke::new(1.0, pal.gold_primary);

        v.widgets.noninteractive.bg_fill = pal.bg_graphite;
        v.widgets.noninteractive.weak_bg_fill = pal.bg_surface;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border_hair);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.ink_secondary);
        v.widgets.noninteractive.corner_radius = CornerRadius::same(5);

        v.widgets.inactive.bg_fill = pal.bg_elevated;
        v.widgets.inactive.weak_bg_fill = pal.bg_elevated;
        v.widgets.inactive.bg_stroke = if dark {
            Stroke::NONE
        } else {
            Stroke::new(0.8, pal.border_hair)
        };
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.ink_primary);
        v.widgets.inactive.corner_radius = CornerRadius::same(5);

        v.widgets.hovered.bg_fill = pal.bg_hover;
        v.widgets.hovered.weak_bg_fill = pal.bg_hover;
        v.widgets.hovered.bg_stroke = Stroke::new(
            1.0,
            if dark {
                Color32::from_rgb(0x3A, 0x41, 0x50)
            } else {
                Color32::from_rgb(0xB8, 0xC1, 0xD1)
            },
        );
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, pal.ink_primary);
        v.widgets.hovered.corner_radius = CornerRadius::same(5);

        v.widgets.active.bg_fill = pal.gold_tint;
        v.widgets.active.weak_bg_fill = pal.gold_tint;
        v.widgets.active.bg_stroke = Stroke::new(1.0, pal.gold_primary);
        v.widgets.active.fg_stroke = Stroke::new(1.0, pal.gold_hover);
        v.widgets.active.corner_radius = CornerRadius::same(5);

        v.widgets.open.bg_fill = pal.bg_hover;
        v.widgets.open.weak_bg_fill = pal.bg_hover;
        v.widgets.open.bg_stroke = Stroke::new(1.0, pal.gold_primary);
        v.widgets.open.fg_stroke = Stroke::new(1.0, pal.ink_primary);
        v.widgets.open.corner_radius = CornerRadius::same(5);

        style.visuals = v;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette_tokens(p: BeePalette) -> [Color32; 22] {
        [
            p.bg_obsidian,
            p.bg_canvas_bed,
            p.bg_graphite,
            p.bg_surface,
            p.bg_elevated,
            p.bg_hover,
            p.bg_input,
            p.border_hair,
            p.grid_minor,
            p.grid_major,
            p.ink_primary,
            p.ink_secondary,
            p.ink_muted,
            p.gold_primary,
            p.gold_hover,
            p.gold_pressed,
            p.gold_tint,
            p.gold_on_fill,
            p.state_preview,
            p.state_ready,
            p.state_ready_track,
            p.state_alert,
        ]
    }

    #[test]
    fn native_theme_strictly_obeys_zero_red_rule() {
        for (name, pal) in [("dark", DARK_PALETTE), ("light", LIGHT_PALETTE)] {
            for c in palette_tokens(pal) {
                assert!(
                    !is_forbidden_red(c),
                    "Forbidden red token found in {name} palette: {c:?}"
                );
            }
            assert!(!is_forbidden_red(pal.conn_on_fill));
        }
        assert!(is_forbidden_red(Color32::from_rgb(220, 38, 38)));
    }
}
