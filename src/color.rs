//! Linear-ish RGB colors in `0.0..=1.0`, so light can be multiplied in.

/// A color with float channels, usually in `0.0..=1.0`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

/// A color from 8-bit channels.
pub const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
    }
}

pub const BLACK: Rgb = rgb(0, 0, 0);
pub const VOID: Rgb = rgb(6, 4, 6);
pub const BONE: Rgb = rgb(232, 222, 204);
pub const ASH: Rgb = rgb(120, 112, 110);
pub const DIM: Rgb = rgb(70, 62, 64);
pub const BLOOD: Rgb = rgb(170, 14, 20);
pub const GORE: Rgb = rgb(96, 6, 10);
pub const EMBER: Rgb = rgb(255, 168, 60);
pub const BILE: Rgb = rgb(130, 200, 40);
pub const RUST: Rgb = rgb(200, 90, 30);
pub const STEEL: Rgb = rgb(170, 180, 190);
pub const FROST: Rgb = rgb(130, 170, 220);
pub const VIOLET: Rgb = rgb(140, 90, 210);
pub const SICK: Rgb = rgb(150, 160, 80);

impl Rgb {
    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    /// The color multiplied by `k`.
    pub fn scale(self, k: f32) -> Self {
        Self::new(self.r * k, self.g * k, self.b * k)
    }

    /// The color tinted by another, channel by channel.
    pub fn mul(self, o: Self) -> Self {
        Self::new(self.r * o.r, self.g * o.g, self.b * o.b)
    }

    /// The sum of two colors, as when lights overlap.
    pub fn add(self, o: Self) -> Self {
        Self::new(self.r + o.r, self.g + o.g, self.b + o.b)
    }

    /// A blend toward `o` by `t`.
    pub fn lerp(self, o: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self::new(
            self.r + (o.r - self.r) * t,
            self.g + (o.g - self.g) * t,
            self.b + (o.b - self.b) * t,
        )
    }

    /// Perceived brightness.
    pub fn luma(self) -> f32 {
        0.299 * self.r + 0.587 * self.g + 0.114 * self.b
    }

    /// Pulls the color toward its own gray by `t`.
    pub fn desaturate(self, t: f32) -> Self {
        let l = self.luma();
        self.lerp(Self::new(l, l, l), t)
    }

    /// The brightest channel.
    pub fn max_channel(self) -> f32 {
        self.r.max(self.g).max(self.b)
    }

    /// 8-bit channels, clamped.
    pub fn to_u8(self) -> (u8, u8, u8) {
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        (c(self.r), c(self.g), c(self.b))
    }

    /// A color from an 8-bit triple.
    pub fn from_u8((r, g, b): (u8, u8, u8)) -> Self {
        rgb(r, g, b)
    }
}

/// The nearest entry in the xterm 256-color palette, for terminals without
/// 24-bit color.
pub fn to_ansi256((r, g, b): (u8, u8, u8)) -> u8 {
    let cube = |v: u8| -> u8 {
        if v < 48 {
            0
        } else if v < 115 {
            1
        } else {
            (v - 35) / 40
        }
    };
    let level = |i: u8| -> u8 { if i == 0 { 0 } else { 55 + i * 40 } };
    let (cr, cg, cb) = (cube(r), cube(g), cube(b));
    let cube_rgb = (level(cr), level(cg), level(cb));
    let avg = (u16::from(r) + u16::from(g) + u16::from(b)) / 3;
    let gray_index = if avg > 238 {
        23
    } else {
        (avg.saturating_sub(3) / 10) as u8
    };
    let gray = 8 + gray_index * 10;
    let dist = |(ar, ag, ab): (u8, u8, u8)| {
        let d = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
        d(ar, r) + d(ag, g) + d(ab, b)
    };
    if dist((gray, gray, gray)) < dist(cube_rgb) {
        232 + gray_index
    } else {
        16 + 36 * cr + 6 * cg + cb
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansi256_maps_extremes() {
        assert_eq!(to_ansi256((0, 0, 0)), 16);
        assert_eq!(to_ansi256((255, 0, 0)), 196);
        assert_eq!(to_ansi256((255, 255, 255)), 231);
    }

    #[test]
    fn to_u8_clamps() {
        assert_eq!(Rgb::new(2.0, -1.0, 0.5).to_u8(), (255, 0, 128));
    }
}
