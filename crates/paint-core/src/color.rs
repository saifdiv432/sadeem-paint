//! Color representation, conversions, and Porter-Duff / blend-mode math.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const TRANSPARENT: Self = Self::new(0, 0, 0, 0);
    pub const BLACK: Self = Self::new(0, 0, 0, 255);
    pub const WHITE: Self = Self::new(255, 255, 255, 255);
    pub const SADEEM_BURGUNDY: Self = Self::new(0x7a, 0x1c, 0x33, 255);

    #[inline]
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    #[inline]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    #[inline]
    pub const fn from_slice(px: &[u8]) -> Self {
        Self {
            r: px[0],
            g: px[1],
            b: px[2],
            a: px[3],
        }
    }

    #[inline]
    pub const fn to_array(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }

    #[inline]
    pub fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn from_hex(s: &str) -> Option<Self> {
        let hex = s.trim().trim_start_matches('#');
        match hex.len() {
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(Self::new(r, g, b, 255))
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some(Self::new(r, g, b, a))
            }
            _ => None,
        }
    }

    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    /// Convert RGB (0..255) to HSV: h in [0, 360), s in [0, 1], v in [0, 1].
    pub fn to_hsv(self) -> (f32, f32, f32) {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let h = if delta <= 1e-6 {
            0.0
        } else if (max - r).abs() <= 1e-6 {
            60.0 * (((g - b) / delta).rem_euclid(6.0))
        } else if (max - g).abs() <= 1e-6 {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };
        let s = if max <= 1e-6 { 0.0 } else { delta / max };
        (h, s, max)
    }

    /// Convert HSV (h in degrees, s/v in [0, 1]) + alpha to Rgba.
    pub fn from_hsv(h: f32, s: f32, v: f32, a: u8) -> Self {
        let h = h.rem_euclid(360.0);
        let s = s.clamp(0.0, 1.0);
        let v = v.clamp(0.0, 1.0);
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;
        let (r1, g1, b1) = match h {
            h if h < 60.0 => (c, x, 0.0),
            h if h < 120.0 => (x, c, 0.0),
            h if h < 180.0 => (0.0, c, x),
            h if h < 240.0 => (0.0, x, c),
            h if h < 300.0 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        Self::new(
            ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            a,
        )
    }

    /// Fast perceptual color distance in [0, 255].
    #[inline]
    pub fn distance(self, other: Self) -> u32 {
        let dr = (self.r as i32 - other.r as i32).abs();
        let dg = (self.g as i32 - other.g as i32).abs();
        let db = (self.b as i32 - other.b as i32).abs();
        let da = (self.a as i32 - other.a as i32).abs();
        ((dr * 3 + dg * 4 + db * 2 + da * 3) / 12) as u32
    }

    /// Max channel difference (useful for crisp Paint-style tolerance matching).
    #[inline]
    pub fn max_channel_diff(self, other: Self) -> u8 {
        let dr = self.r.abs_diff(other.r);
        let dg = self.g.abs_diff(other.g);
        let db = self.b.abs_diff(other.b);
        let da = self.a.abs_diff(other.a);
        dr.max(dg).max(db).max(da)
    }
}

/// Standard calm curated Paint palette (matching Windows 11 Paint + Sadeem Burgundy).
pub const DEFAULT_PALETTE: &[Rgba] = &[
    // Row 1: Strong / classic colors
    Rgba::rgb(0x00, 0x00, 0x00),
    Rgba::rgb(0x7f, 0x7f, 0x7f),
    Rgba::rgb(0x7a, 0x1c, 0x33), // Sadeem Burgundy
    Rgba::rgb(0xed, 0x1c, 0x24),
    Rgba::rgb(0xff, 0x7f, 0x27),
    Rgba::rgb(0xff, 0xf2, 0x00),
    Rgba::rgb(0x22, 0xb1, 0x4c),
    Rgba::rgb(0x00, 0xa2, 0xe8),
    Rgba::rgb(0x3f, 0x48, 0xcc),
    Rgba::rgb(0xa3, 0x49, 0xa4),
    // Row 2: Light / soft colors
    Rgba::rgb(0xff, 0xff, 0xff),
    Rgba::rgb(0xc3, 0xc3, 0xc3),
    Rgba::rgb(0xb9, 0x7a, 0x57),
    Rgba::rgb(0xff, 0xae, 0xc9),
    Rgba::rgb(0xff, 0xc9, 0x0e),
    Rgba::rgb(0xef, 0xe4, 0xb0),
    Rgba::rgb(0xb5, 0xe6, 0x1d),
    Rgba::rgb(0x99, 0xd9, 0xea),
    Rgba::rgb(0x70, 0x92, 0xbe),
    Rgba::rgb(0xc8, 0xbf, 0xe7),
];

/// Porter-Duff source-over composite of straight RGBA `src` over straight RGBA `dst`.
#[inline]
pub fn blend_over(dst: Rgba, src: Rgba) -> Rgba {
    if src.a == 0 {
        return dst;
    }
    if src.a == 255 || dst.a == 0 {
        return src;
    }
    let sa = src.a as f32 / 255.0;
    let da = dst.a as f32 / 255.0;
    let inv_sa = 1.0 - sa;
    let out_a = sa + da * inv_sa;
    if out_a <= 1e-6 {
        return Rgba::TRANSPARENT;
    }
    let out_r = (src.r as f32 * sa + dst.r as f32 * da * inv_sa) / out_a;
    let out_g = (src.g as f32 * sa + dst.g as f32 * da * inv_sa) / out_a;
    let out_b = (src.b as f32 * sa + dst.b as f32 * da * inv_sa) / out_a;
    Rgba::new(
        out_r.round().clamp(0.0, 255.0) as u8,
        out_g.round().clamp(0.0, 255.0) as u8,
        out_b.round().clamp(0.0, 255.0) as u8,
        (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}
