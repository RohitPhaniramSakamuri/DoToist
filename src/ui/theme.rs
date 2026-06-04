//! Pokémon-Emerald-inspired palette and theming helpers.
//!
//! The look borrows from the GBA games: cream dialog boxes with double green
//! borders, deep route-grass background, navy menu accents, and an electric
//! yellow cursor. Priorities map to Pokémon types and use canonical type colors.

use ratatui::style::Color;

use crate::db::Priority;

// --- Core palette -----------------------------------------------------------

/// App background — a deep, slightly green-tinted charcoal (route at dusk).
pub const BG: Color = Color::Rgb(20, 28, 26);
/// Panel border, regular.
pub const BORDER: Color = Color::Rgb(64, 128, 96);
/// Panel border / title accent when focused — bright emerald.
pub const EMERALD: Color = Color::Rgb(96, 208, 128);
pub const EMERALD_DARK: Color = Color::Rgb(40, 104, 72);
/// Navy used for menu headers, à la Emerald's blue menu boxes.
pub const NAVY: Color = Color::Rgb(56, 80, 144);
/// Cream fill for dialog boxes (the signature text box).
pub const CREAM: Color = Color::Rgb(248, 248, 224);
pub const INK: Color = Color::Rgb(40, 48, 56);
/// Electric-yellow selection highlight.
pub const SELECT: Color = Color::Rgb(248, 208, 48);

pub const TEXT: Color = Color::Rgb(228, 238, 226);
pub const TEXT_DIM: Color = Color::Rgb(132, 156, 142);
pub const TEXT_MUTED: Color = Color::Rgb(96, 116, 104);

// GitHub-style completion heatmap greens.
pub const CONTRIBUTION_0: Color = Color::Rgb(34, 46, 40);
pub const CONTRIBUTION_1: Color = Color::Rgb(42, 106, 64);
pub const CONTRIBUTION_2: Color = Color::Rgb(54, 146, 78);
pub const CONTRIBUTION_3: Color = Color::Rgb(82, 188, 98);
pub const CONTRIBUTION_4: Color = Color::Rgb(138, 226, 132);

// --- Pokémon type colors ----------------------------------------------------

pub const FIRE: Color = Color::Rgb(240, 128, 48);
pub const WATER: Color = Color::Rgb(104, 144, 240);
pub const GRASS: Color = Color::Rgb(120, 200, 80);
pub const ELECTRIC: Color = Color::Rgb(248, 208, 48);
pub const PSYCHIC: Color = Color::Rgb(248, 88, 136);
pub const POISON: Color = Color::Rgb(160, 64, 160);
pub const NORMAL: Color = Color::Rgb(168, 168, 120);
pub const ICE: Color = Color::Rgb(152, 216, 216);

/// Resolve a theme color key (used by project/label `color` columns).
pub fn type_color(key: &str) -> Color {
    match key.to_lowercase().as_str() {
        "fire" => FIRE,
        "water" => WATER,
        "grass" => GRASS,
        "electric" => ELECTRIC,
        "psychic" => PSYCHIC,
        "poison" => POISON,
        "ice" => ICE,
        _ => NORMAL,
    }
}

/// Color for a task priority, via its Pokémon type.
pub fn priority_color(p: Priority) -> Color {
    match p {
        Priority::P1 => FIRE,
        Priority::P2 => WATER,
        Priority::P3 => GRASS,
        Priority::P4 => NORMAL,
    }
}

/// A small colored "type pip" glyph for a priority.
pub fn priority_glyph(p: Priority) -> &'static str {
    match p {
        Priority::P1 => "▲", // Fire
        Priority::P2 => "◆", // Water
        Priority::P3 => "♣", // Grass
        Priority::P4 => "●", // Normal
    }
}

pub fn contribution_color(count: i64) -> Color {
    match count {
        0 => CONTRIBUTION_0,
        1 => CONTRIBUTION_1,
        2 => CONTRIBUTION_2,
        3 | 4 => CONTRIBUTION_3,
        _ => CONTRIBUTION_4,
    }
}
