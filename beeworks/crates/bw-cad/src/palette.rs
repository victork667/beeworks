use bw_protocol::WorkMode;

/// BeeWorks UI design tokens extracted from the official visual identity guide (zero red).
pub mod tokens {
    pub const BG_OBSIDIAN: &str = "#0D0E10";
    pub const BG_GRAPHITE: &str = "#15171B";
    pub const BG_ELEVATED: &str = "#1E2127";
    pub const BORDER_HAIR: &str = "#2A2E37";
    pub const INK_PRIMARY: &str = "#F4F5F7";
    pub const INK_SECONDARY: &str = "#C6CBD4";
    pub const INK_MUTED: &str = "#A3A8B3";
    pub const GOLD_PRIMARY: &str = "#F5B800";
    pub const GOLD_HOVER: &str = "#FFD038";
    pub const GOLD_PRESSED: &str = "#C99500";
    pub const GOLD_TINT: &str = "#2E260C";
    pub const STATE_PREVIEW: &str = "#38BDF8";
    pub const STATE_READY: &str = "#2DD4BF";
    pub const STATE_ALERT: &str = "#F59E0B";
}

/// Default layer color swatch in the BeeWorks palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteSwatch {
    pub pen_index: u8,
    pub name: &'static str,
    pub hex: &'static str,
    pub rgb: (u8, u8, u8),
    pub default_mode: WorkMode,
}

/// 16-color high-contrast Dark Mode palette on `#0D0E10` strictly free of red hues.
pub const BEEWORKS_DEFAULT_PALETTE: &[PaletteSwatch] = &[
    PaletteSwatch { pen_index: 0,  name: "Ouro Corte",       hex: "#F5B800", rgb: (245, 184, 0),   default_mode: WorkMode::Cut },
    PaletteSwatch { pen_index: 1,  name: "Azul Preview",     hex: "#38BDF8", rgb: (56, 189, 248),  default_mode: WorkMode::Engrave },
    PaletteSwatch { pen_index: 2,  name: "Teal Furação",     hex: "#2DD4BF", rgb: (45, 212, 191),  default_mode: WorkMode::Hole },
    PaletteSwatch { pen_index: 3,  name: "Violeta",          hex: "#A78BFA", rgb: (167, 139, 250), default_mode: WorkMode::Cut },
    PaletteSwatch { pen_index: 4,  name: "Esmeralda",        hex: "#4ADE80", rgb: (74, 222, 128),  default_mode: WorkMode::Cut },
    PaletteSwatch { pen_index: 5,  name: "Âmbar Industrial", hex: "#F59E0B", rgb: (245, 158, 11),  default_mode: WorkMode::Cut },
    PaletteSwatch { pen_index: 6,  name: "Cobalto",          hex: "#60A5FA", rgb: (96, 165, 250),  default_mode: WorkMode::Engrave },
    PaletteSwatch { pen_index: 7,  name: "Branco Gelo",      hex: "#F4F5F7", rgb: (244, 245, 247), default_mode: WorkMode::Cut },
    PaletteSwatch { pen_index: 8,  name: "Ciano",            hex: "#22D3EE", rgb: (34, 211, 238),  default_mode: WorkMode::Cut },
    PaletteSwatch { pen_index: 9,  name: "Lavanda",          hex: "#C084FC", rgb: (192, 132, 252), default_mode: WorkMode::Engrave },
    PaletteSwatch { pen_index: 10, name: "Lima",             hex: "#A3E635", rgb: (163, 230, 53),  default_mode: WorkMode::Cut },
    PaletteSwatch { pen_index: 11, name: "Laranja Tático",   hex: "#FB923C", rgb: (251, 146, 60),  default_mode: WorkMode::Cut },
    PaletteSwatch { pen_index: 12, name: "Índigo",           hex: "#818CF8", rgb: (129, 140, 248), default_mode: WorkMode::Cut },
    PaletteSwatch { pen_index: 13, name: "Menta",            hex: "#34D399", rgb: (52, 211, 153),  default_mode: WorkMode::Cut },
    PaletteSwatch { pen_index: 14, name: "Amarelo Claro",    hex: "#FDE047", rgb: (253, 224, 71),  default_mode: WorkMode::Cut },
    PaletteSwatch { pen_index: 15, name: "Ardósia",          hex: "#94A3B8", rgb: (148, 163, 184), default_mode: WorkMode::Engrave },
];

/// Returns the palette swatch for `pen_index`, wrapping modulo 16.
pub fn swatch_for_pen(pen_index: u8) -> &'static PaletteSwatch {
    &BEEWORKS_DEFAULT_PALETTE[(pen_index as usize) % BEEWORKS_DEFAULT_PALETTE.len()]
}

/// Maps an imported RGB color to the closest BeeWorks palette pen index.
/// Pure red-like colors from legacy CAD files (`r >> g, b`) are steered to Amber (`pen 5`) or Gold (`pen 0`).
pub fn nearest_palette_pen(rgb: (u8, u8, u8)) -> u8 {
    let (r, g, b) = rgb;
    // Steer legacy Corel/AutoCAD red cut hairlines cleanly into BeeWorks Gold/Amber (zero red rule)
    if r > 180 && g < 70 && b < 70 {
        return 0;
    }
    let mut best_pen = 0u8;
    let mut best_dist = i64::MAX;
    for sw in BEEWORKS_DEFAULT_PALETTE {
        let dr = r as i64 - sw.rgb.0 as i64;
        let dg = g as i64 - sw.rgb.1 as i64;
        let db = b as i64 - sw.rgb.2 as i64;
        let dist = dr * dr + dg * dg + db * db;
        if dist < best_dist {
            best_dist = dist;
            best_pen = sw.pen_index;
        }
    }
    best_pen
}
