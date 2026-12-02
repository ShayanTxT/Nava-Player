use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

#[derive(Debug, Clone, Copy)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: self.r as f32 / 255.0,
            g: self.g as f32 / 255.0,
            b: self.b as f32 / 255.0,
            a: self.a as f32 / 255.0,
        }
    }

    pub const fn colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub key: &'static str,
    pub name_en: &'static str,
    pub name_fa: &'static str,
    pub bg: Color,
    pub bg2: Color,
    pub panel: Color,
    pub panel2: Color,
    pub border: Color,
    pub text: Color,
    pub dim: Color,
    pub accent: Color,
    pub accent2: Color,
    pub on_accent: Color,
    pub danger: Color,
}

impl Theme {
    pub fn name(&self, lang: &str) -> &'static str {
        if lang == "fa" {
            self.name_fa
        } else {
            self.name_en
        }
    }
}

pub const THEMES: &[Theme] = &[
    Theme {
        key: "coffee",
        name_en: "Coffee & Caramel",
        name_fa: "قهوه و کارامل",
        bg: Color::rgb(0x15, 0x10, 0x0E),
        bg2: Color::rgb(0x23, 0x19, 0x14),
        panel: Color::rgb(0x20, 0x17, 0x13),
        panel2: Color::rgb(0x2B, 0x20, 0x19),
        border: Color::rgb(0x3D, 0x2E, 0x24),
        text: Color::rgb(0xF5, 0xED, 0xE5),
        dim: Color::rgb(0xA9, 0x92, 0x80),
        accent: Color::rgb(0xE8, 0xA8, 0x7C),
        accent2: Color::rgb(0xD2, 0x80, 0x3F),
        on_accent: Color::rgb(0x22, 0x16, 0x0E),
        danger: Color::rgb(0xE5, 0x73, 0x73),
    },
    Theme {
        key: "forest",
        name_en: "Midnight Forest",
        name_fa: "جنگل نیمه‌شب",
        bg: Color::rgb(0x0C, 0x13, 0x10),
        bg2: Color::rgb(0x15, 0x20, 0x1B),
        panel: Color::rgb(0x13, 0x1E, 0x19),
        panel2: Color::rgb(0x1C, 0x29, 0x22),
        border: Color::rgb(0x28, 0x3A, 0x30),
        text: Color::rgb(0xE8, 0xF2, 0xEB),
        dim: Color::rgb(0x8E, 0xA8, 0x9A),
        accent: Color::rgb(0x7F, 0xD1, 0xA5),
        accent2: Color::rgb(0x43, 0xA1, 0x7A),
        on_accent: Color::rgb(0x0B, 0x17, 0x10),
        danger: Color::rgb(0xE5, 0x73, 0x73),
    },
    Theme {
        key: "indigo",
        name_en: "Indigo Night",
        name_fa: "شب نیلی",
        bg: Color::rgb(0x0E, 0x10, 0x1E),
        bg2: Color::rgb(0x19, 0x1C, 0x32),
        panel: Color::rgb(0x17, 0x1A, 0x2D),
        panel2: Color::rgb(0x21, 0x25, 0x40),
        border: Color::rgb(0x2D, 0x32, 0x54),
        text: Color::rgb(0xEA, 0xEC, 0xF8),
        dim: Color::rgb(0x92, 0x99, 0xBE),
        accent: Color::rgb(0xA4, 0x95, 0xFF),
        accent2: Color::rgb(0x6F, 0x5A, 0xE0),
        on_accent: Color::rgb(0x12, 0x10, 0x2A),
        danger: Color::rgb(0xFF, 0x80, 0x93),
    },
    Theme {
        key: "sunset",
        name_en: "Warm Sunset",
        name_fa: "غروب گرم",
        bg: Color::rgb(0x1A, 0x0E, 0x15),
        bg2: Color::rgb(0x29, 0x15, 0x21),
        panel: Color::rgb(0x25, 0x14, 0x1F),
        panel2: Color::rgb(0x31, 0x1E, 0x2B),
        border: Color::rgb(0x43, 0x26, 0x38),
        text: Color::rgb(0xF9, 0xEC, 0xF2),
        dim: Color::rgb(0xB7, 0x90, 0xA1),
        accent: Color::rgb(0xFF, 0x9D, 0xB4),
        accent2: Color::rgb(0xEA, 0x6F, 0x8F),
        on_accent: Color::rgb(0x2A, 0x10, 0x18),
        danger: Color::rgb(0xFF, 0x6B, 0x7D),
    },
    Theme {
        key: "obsidian",
        name_en: "Obsidian Gold",
        name_fa: "ابسیدین و طلا",
        bg: Color::rgb(0x0C, 0x0C, 0x0E),
        bg2: Color::rgb(0x16, 0x16, 0x19),
        panel: Color::rgb(0x13, 0x13, 0x16),
        panel2: Color::rgb(0x1E, 0x1E, 0x23),
        border: Color::rgb(0x2D, 0x2B, 0x26),
        text: Color::rgb(0xF4, 0xF1, 0xEA),
        dim: Color::rgb(0x9C, 0x96, 0x89),
        accent: Color::rgb(0xF0, 0xC4, 0x6A),
        accent2: Color::rgb(0xC9, 0x96, 0x35),
        on_accent: Color::rgb(0x1A, 0x14, 0x08),
        danger: Color::rgb(0xE8, 0x73, 0x73),
    },
    Theme {
        key: "nord",
        name_en: "Nord Mist",
        name_fa: "مه شمال",
        bg: Color::rgb(0x13, 0x17, 0x1F),
        bg2: Color::rgb(0x1C, 0x22, 0x2D),
        panel: Color::rgb(0x19, 0x1F, 0x2A),
        panel2: Color::rgb(0x23, 0x2B, 0x39),
        border: Color::rgb(0x32, 0x3D, 0x50),
        text: Color::rgb(0xEC, 0xEF, 0xF4),
        dim: Color::rgb(0x93, 0xA1, 0xB8),
        accent: Color::rgb(0x88, 0xC0, 0xD0),
        accent2: Color::rgb(0x5E, 0x81, 0xAC),
        on_accent: Color::rgb(0x11, 0x17, 0x20),
        danger: Color::rgb(0xBF, 0x61, 0x6A),
    },
];

pub fn by_key(key: &str) -> Theme {
    THEMES
        .iter()
        .copied()
        .find(|t| t.key == key)
        .unwrap_or(THEMES[0])
}

pub fn next_theme(key: &str) -> Theme {
    let idx = THEMES.iter().position(|t| t.key == key).unwrap_or(0);
    THEMES[(idx + 1) % THEMES.len()]
}
