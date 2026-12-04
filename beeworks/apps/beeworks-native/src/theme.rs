use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Visuals};

// BeeWorks Official ZERO-RED Palette (Linux Adwaita / Obsidian Graphite + Amber Gold)
pub const BG_OBSIDIAN: Color32 = Color32::from_rgb(0x0D, 0x0E, 0x10);
pub const BG_GRAPHITE: Color32 = Color32::from_rgb(0x14, 0x16, 0x1B);
pub const BG_SURFACE: Color32 = Color32::from_rgb(0x1A, 0x1D, 0x24);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(0x22, 0x26, 0x2F);
pub const BG_HOVER: Color32 = Color32::from_rgb(0x2B, 0x30, 0x3C);
pub const BORDER_HAIR: Color32 = Color32::from_rgb(0x25, 0x29, 0x33);

pub const INK_PRIMARY: Color32 = Color32::from_rgb(0xF4, 0xF5, 0xF7);
pub const INK_SECONDARY: Color32 = Color32::from_rgb(0xC6, 0xCB, 0xD4);
pub const INK_MUTED: Color32 = Color32::from_rgb(0xA3, 0xA8, 0xB3);

pub const GOLD_PRIMARY: Color32 = Color32::from_rgb(0xF5, 0xB8, 0x00);
pub const GOLD_HOVER: Color32 = Color32::from_rgb(0xFF, 0xD0, 0x38);
#[allow(dead_code)]
pub const GOLD_PRESSED: Color32 = Color32::from_rgb(0xC9, 0x95, 0x00);
pub const GOLD_TINT: Color32 = Color32::from_rgb(0x2E, 0x26, 0x0C);

pub const STATE_PREVIEW: Color32 = Color32::from_rgb(0x38, 0xBD, 0xF8);
pub const STATE_READY: Color32 = Color32::from_rgb(0x2D, 0xD4, 0xBF);
pub const STATE_ALERT: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);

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
    GOLD_PRIMARY
}

/// Checks whether a color violates BeeWorks ZERO-RED rule (strong red channel over green/blue).
#[cfg_attr(not(test), allow(dead_code))]
pub fn is_forbidden_red(c: Color32) -> bool {
    let r = c.r() as i16;
    let g = c.g() as i16;
    let b = c.b() as i16;
    r > 130 && (r - g) > 45 && (r - b) > 55 && g < 110
}

pub fn apply_beeworks_theme(ctx: &egui::Context) {
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(6.0, 5.0);
        style.spacing.button_padding = egui::vec2(9.0, 4.0);
        style.spacing.window_margin = Margin::same(10);
        style.spacing.indent = 14.0;
        style.spacing.scroll.floating = true;
        style.spacing.scroll.bar_width = 5.0;
        style.spacing.scroll.handle_min_length = 24.0;

        let soft_shadow = egui::Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(95),
        };

        let mut v = Visuals::dark();
        v.dark_mode = true;
        v.panel_fill = BG_GRAPHITE;
        v.window_fill = BG_SURFACE;
        v.faint_bg_color = BG_OBSIDIAN;
        v.extreme_bg_color = BG_OBSIDIAN;
        v.window_stroke = Stroke::new(1.0, BORDER_HAIR);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.popup_shadow = soft_shadow;
        v.window_shadow = soft_shadow;

        v.override_text_color = Some(INK_PRIMARY);
        v.hyperlink_color = STATE_PREVIEW;
        v.warn_fg_color = GOLD_PRIMARY;
        v.error_fg_color = STATE_ALERT; // ZERO RED: alerts use amber, never red

        v.selection.bg_fill = GOLD_TINT;
        v.selection.stroke = Stroke::new(1.0, GOLD_PRIMARY);

        v.widgets.noninteractive.bg_fill = BG_GRAPHITE;
        v.widgets.noninteractive.weak_bg_fill = BG_SURFACE;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_HAIR);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, INK_SECONDARY);
        v.widgets.noninteractive.corner_radius = CornerRadius::same(6);

        // Estilo Linux/Adwaita: botões limpos sem bordas duras em repouso
        v.widgets.inactive.bg_fill = BG_ELEVATED;
        v.widgets.inactive.weak_bg_fill = BG_ELEVATED;
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, INK_PRIMARY);
        v.widgets.inactive.corner_radius = CornerRadius::same(6);

        v.widgets.hovered.bg_fill = BG_HOVER;
        v.widgets.hovered.weak_bg_fill = BG_HOVER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x36, 0x3C, 0x4A));
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, INK_PRIMARY);
        v.widgets.hovered.corner_radius = CornerRadius::same(6);

        v.widgets.active.bg_fill = GOLD_TINT;
        v.widgets.active.weak_bg_fill = GOLD_TINT;
        v.widgets.active.bg_stroke = Stroke::new(1.0, GOLD_PRIMARY);
        v.widgets.active.fg_stroke = Stroke::new(1.0, GOLD_PRIMARY);
        v.widgets.active.corner_radius = CornerRadius::same(6);

        v.widgets.open.bg_fill = BG_HOVER;
        v.widgets.open.weak_bg_fill = BG_HOVER;
        v.widgets.open.bg_stroke = Stroke::new(1.0, GOLD_PRIMARY);
        v.widgets.open.fg_stroke = Stroke::new(1.0, INK_PRIMARY);
        v.widgets.open.corner_radius = CornerRadius::same(6);

        style.visuals = v;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_theme_strictly_obeys_zero_red_rule() {
        let tokens = [
            BG_OBSIDIAN,
            BG_GRAPHITE,
            BG_SURFACE,
            BG_ELEVATED,
            BG_HOVER,
            BORDER_HAIR,
            INK_PRIMARY,
            INK_SECONDARY,
            INK_MUTED,
            GOLD_PRIMARY,
            GOLD_HOVER,
            GOLD_PRESSED,
            GOLD_TINT,
            STATE_PREVIEW,
            STATE_READY,
            STATE_ALERT,
        ];
        for c in tokens {
            assert!(!is_forbidden_red(c), "Forbidden red token found: {c:?}");
        }
        assert!(is_forbidden_red(Color32::from_rgb(220, 38, 38)));
    }
}
