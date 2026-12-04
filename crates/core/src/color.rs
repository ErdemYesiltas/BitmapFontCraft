/// A straight (not premultiplied) colour, each channel 0–1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const TRANSPARENT: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

    /// `#rrggbb` or `#rrggbbaa`, any case.
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        if !(hex.len() == 6 || hex.len() == 8) || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let channel = |at: usize| u8::from_str_radix(hex.get(at..at + 2).unwrap_or("ff"), 16).ok().map(|value| f32::from(value) / 255.0);
        Some(Self { r: channel(0)?, g: channel(2)?, b: channel(4)?, a: if hex.len() == 8 { channel(6)? } else { 1.0 } })
    }

    pub fn with_alpha(self, alpha: f32) -> Self {
        Self { a: self.a * alpha, ..self }
    }

    pub fn to_skia(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba(self.r, self.g, self.b, self.a.clamp(0.0, 1.0)).unwrap_or(tiny_skia::Color::TRANSPARENT)
    }
}
