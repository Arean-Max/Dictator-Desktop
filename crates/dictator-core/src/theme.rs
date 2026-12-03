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
}
