#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const fn from_hex(hex: u32) -> Self {
        Self(((hex >> 16) & 0xFF) as u8, ((hex >> 8) & 0xFF) as u8, (hex & 0xFF) as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonoPalette {
    pub dark: bool,
    pub background: Rgb,
    pub card: Rgb,
    pub border: Rgb,
    pub text: Rgb,
    pub gray_text: Rgb,
    pub gray_foreground: Rgb,
    pub switch_on: Rgb,
    pub switch_off: Rgb,
    pub list_background: Rgb,
}

impl MonoPalette {
    pub const DARK: Self = Self {
        dark: true,
        background: Rgb::from_hex(0x121212),
        card: Rgb::from_hex(0x1f1f1f),
        border: Rgb::from_hex(0x262626),
        text: Rgb::from_hex(0xffffff),
        gray_text: Rgb::from_hex(0x8a8a8a),
        gray_foreground: Rgb::from_hex(0x3a3a3a),
        switch_on: Rgb::from_hex(0x9a9a9a),
        switch_off: Rgb::from_hex(0x3a3a3a),
        list_background: Rgb::from_hex(0x000000),
    };

    pub const LIGHT: Self = Self {
        dark: false,
        background: Rgb::from_hex(0xffffff),
        card: Rgb::from_hex(0xefefef),
        border: Rgb::from_hex(0xe3e3e3),
        text: Rgb::from_hex(0x000000),
        gray_text: Rgb::from_hex(0x7a7a7a),
        gray_foreground: Rgb::from_hex(0xc8c8c8),
        switch_on: Rgb::from_hex(0x000000),
        switch_off: Rgb::from_hex(0xc8c8c8),
        list_background: Rgb::from_hex(0xf3f3f3),
    };
}

pub struct AccentColors;

impl AccentColors {
    pub const ACCENT: Rgb = Rgb(41, 158, 242);
    pub const VIOLET: Rgb = Rgb(125, 92, 250);
    pub const MINT: Rgb = Rgb(51, 204, 158);
    pub const AMBER: Rgb = Rgb(250, 176, 51);
    pub const ROSE: Rgb = Rgb(245, 92, 107);
}

