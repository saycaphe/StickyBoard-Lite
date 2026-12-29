/// Curated modern sticky-note color presets + dynamic RGB luminance/tint calculations.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ColorPreset {
    pub name_vi: &'static str,
    pub name_en: &'static str,
    pub rgb: u32, // 0x00RRGGBB
}

pub const PRESETS: [ColorPreset; 10] = [
    ColorPreset { name_vi: "Vàng nắng",     name_en: "Butter Yellow", rgb: 0xFFF4B8 },
    ColorPreset { name_vi: "Xanh bạc hà",   name_en: "Mint Green",    rgb: 0xD2F5D8 },
    ColorPreset { name_vi: "Xanh trời",     name_en: "Sky Blue",      rgb: 0xCDE8FF },
    ColorPreset { name_vi: "Hồng phấn",     name_en: "Rose Pink",     rgb: 0xFFD6E5 },
    ColorPreset { name_vi: "Tím oải hương", name_en: "Lavender",      rgb: 0xE6DAFF },
    ColorPreset { name_vi: "Cam đào",       name_en: "Soft Peach",    rgb: 0xFFE2C6 },
    ColorPreset { name_vi: "Trắng tinh",    name_en: "Clean White",   rgb: 0xF8FAFC },
    ColorPreset { name_vi: "Xám ghi",       name_en: "Cool Slate",    rgb: 0xDDE4EC },
    ColorPreset { name_vi: "Tối đêm",       name_en: "Midnight Dark", rgb: 0x263244 },
    ColorPreset { name_vi: "Xanh rừng tối", name_en: "Forest Dark",   rgb: 0x1F3A33 },
];

pub const fn rgb_components(rgb: u32) -> (u8, u8, u8) {
    (((rgb >> 16) & 0xFF) as u8, ((rgb >> 8) & 0xFF) as u8, (rgb & 0xFF) as u8)
}

pub const fn from_rgb_u8(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// Convert `0x00RRGGBB` into Win32 `COLORREF` (`0x00BBGGRR`).
pub const fn to_colorref(rgb: u32) -> u32 {
    let (r, g, b) = rgb_components(rgb);
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

/// Convert Win32 `COLORREF` (`0x00BBGGRR`) back to `0x00RRGGBB`.
pub const fn from_colorref(cref: u32) -> u32 {
    let r = (cref & 0xFF) as u8;
    let g = ((cref >> 8) & 0xFF) as u8;
    let b = ((cref >> 16) & 0xFF) as u8;
    from_rgb_u8(r, g, b)
}

/// Perceptual relative luminance (0..255) using Rec. 709 integer weights.
pub const fn luminance(rgb: u32) -> u32 {
    let (r, g, b) = rgb_components(rgb);
    (2126 * (r as u32) + 7152 * (g as u32) + 722 * (b as u32)) / 10000
}

pub const fn is_dark(rgb: u32) -> bool {
    luminance(rgb) < 135
}

/// Compute high-contrast ink color (`0x00RRGGBB`) for any user-selected RGB background.
pub const fn text_rgb(bg_rgb: u32) -> u32 {
    if is_dark(bg_rgb) {
        0xF3F6FA
    } else {
        0x1B2430
    }
}

/// Compute muted secondary text/icon color (`0x00RRGGBB`).
pub const fn muted_text_rgb(bg_rgb: u32) -> u32 {
    if is_dark(bg_rgb) {
        0xB6C4D8
    } else {
        0x4B596B
    }
}

/// Compute header bar accent tint (slightly darker for light notes, slightly lighter for dark notes).
pub const fn header_rgb(bg_rgb: u32) -> u32 {
    let (r, g, b) = rgb_components(bg_rgb);
    if is_dark(bg_rgb) {
        let nr = if r as u16 + 18 > 255 { 255 } else { r + 18 };
        let ng = if g as u16 + 18 > 255 { 255 } else { g + 18 };
        let nb = if b as u16 + 20 > 255 { 255 } else { b + 20 };
        from_rgb_u8(nr, ng, nb)
    } else {
        let nr = (r as u32 * 91 / 100) as u8;
        let ng = (g as u32 * 91 / 100) as u8;
        let nb = (b as u32 * 91 / 100) as u8;
        from_rgb_u8(nr, ng, nb)
    }
}

/// Compute subtle border tint around a note card.
pub const fn border_rgb(bg_rgb: u32, pinned: bool) -> u32 {
    if pinned {
        if is_dark(bg_rgb) { 0xF5B942 } else { 0xD97706 }
    } else {
        let (r, g, b) = rgb_components(bg_rgb);
        if is_dark(bg_rgb) {
            let nr = if r as u16 + 38 > 255 { 255 } else { r + 38 };
            let ng = if g as u16 + 38 > 255 { 255 } else { g + 38 };
            let nb = if b as u16 + 42 > 255 { 255 } else { b + 42 };
            from_rgb_u8(nr, ng, nb)
        } else {
            let nr = (r as u32 * 78 / 100) as u8;
            let ng = (g as u32 * 78 / 100) as u8;
            let nb = (b as u32 * 78 / 100) as u8;
            from_rgb_u8(nr, ng, nb)
        }
    }
}

pub fn cycle_next_preset(current_rgb: u32) -> u32 {
    if let Some(pos) = PRESETS.iter().position(|p| p.rgb == current_rgb) {
        PRESETS[(pos + 1) % PRESETS.len()].rgb
    } else {
        PRESETS[0].rgb
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorref_roundtrip() {
        for p in PRESETS {
            assert_eq!(from_colorref(to_colorref(p.rgb)), p.rgb);
        }
    }

    #[test]
    fn dark_vs_light_contrast() {
        assert!(!is_dark(0xFFF4B8)); // yellow -> dark text
        assert_eq!(text_rgb(0xFFF4B8), 0x1B2430);
        assert!(is_dark(0x263244));  // midnight -> light text
        assert_eq!(text_rgb(0x263244), 0xF3F6FA);
    }

    #[test]
    fn header_tint_differs_from_body() {
        for p in PRESETS {
            assert_ne!(header_rgb(p.rgb), p.rgb);
        }
    }
}
