//! 8-bit sRGB, cylindrical Oklab, and WCAG 2.1 contrast.
//! Matrix coefficients from https://bottosson.github.io/posts/oklab/
//! Transfer curve and luminance from https://www.w3.org/TR/WCAG21/#dfn-relative-luminance

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Oklch {
    pub l: f64, // 0..1
    pub c: f64,
    pub h: f64, // degrees
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harmony {
    Complementary,
    Split,
    Triadic,
    Monochrome,
}

fn linear(byte: u8) -> f64 {
    let x = f64::from(byte) / 255.0;
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}

fn encoded(x: f64) -> u8 {
    let c = if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
    (c.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl Rgb {
    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn from_hex(text: &str) -> Option<Self> {
        let text = text.trim();
        let digits = text.strip_prefix('#').unwrap_or(text);
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(digits, 16).ok()?;
        let [r, g, b] = match digits.len() {
            3 => [8, 4, 0].map(|shift| (((value >> shift) & 15) * 17) as u8),
            6 => [16, 8, 0].map(|shift| (value >> shift) as u8),
            _ => return None,
        };
        Some(Self { r, g, b })
    }

    fn luminance(self) -> f64 {
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    /// Compare the full ratio to WCAG thresholds before rounding for display.
    pub fn contrast(self, other: Self) -> f64 {
        let a = self.luminance();
        let b = other.luminance();
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    pub fn to_oklch(self) -> Oklch {
        let [r, g, b] = [self.r, self.g, self.b].map(linear);
        if self.r == self.g && self.g == self.b {
            return Oklch { l: r.cbrt(), c: 0.0, h: 0.0 };
        }
        let x = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
        let y = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
        let z = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
        let l = 0.2104542553 * x + 0.7936177850 * y - 0.0040720468 * z;
        let a = 1.9779984951 * x - 2.4285922050 * y + 0.4505937099 * z;
        let b = 0.0259040371 * x + 0.7827717662 * y - 0.8086757660 * z;
        Oklch { l, c: a.hypot(b), h: b.atan2(a).to_degrees().rem_euclid(360.0) }
    }

    /// The first swatch is always the original, including when it is a neutral.
    pub fn harmony(self, mode: Harmony) -> [Self; 5] {
        let base = self.to_oklch();
        let shade = |angle: f64, l: f64, weight: f64| {
            Oklch { l, c: base.c * weight, h: base.h + angle }.to_rgb()
        };
        if mode == Harmony::Monochrome || base.c == 0.0 {
            // Fill four tonal roles, omitting the one already covered by the anchor.
            let levels = [0.19, 0.38, 0.57, 0.76, 0.93];
            let distance = |i: usize| (base.l - levels[i]).abs();
            let closest = (0..5).min_by(|&i, &j| distance(i).total_cmp(&distance(j))).unwrap();
            let mut result = [self; 5];
            for (slot, i) in result[1..].iter_mut().zip((0..5).filter(|&i| i != closest)) {
                *slot = shade(0.0, levels[i], 1.0);
            }
            return result;
        }
        let (a, b) = match mode {
            Harmony::Complementary => (180.0, 180.0),
            Harmony::Split => (150.0, 210.0),
            Harmony::Triadic => (120.0, 240.0),
            Harmony::Monochrome => unreachable!(),
        };
        let mid = base.l.clamp(0.45, 0.72);
        let second = if a != b { mid } else if mid < 0.58 { 0.75 } else { 0.42 };
        let (tint, accent) = if base.l < 0.55 {
            (shade(0., 0.91, 0.48), shade(a, 0.25, 0.68))
        } else {
            (shade(0., 0.29, 0.68), shade(b, 0.94, 0.48))
        };
        [self, shade(a, mid, 1.), shade(b, second, 1.), tint, accent]
    }
}

fn linear_rgb(l: f64, a: f64, b: f64) -> [f64; 3] {
    let x = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let y = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let z = (l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    [
        4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z,
        -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z,
        -0.0041960863 * x - 0.7034186147 * y + 1.7076147010 * z,
    ]
}

impl Oklch {
    /// Reduce chroma along a fixed lightness and hue until all channels fit.
    pub fn to_rgb(self) -> Rgb {
        let l = self.l.clamp(0.0, 1.0);
        let (sin, cos) = self.h.rem_euclid(360.0).to_radians().sin_cos();
        let at = |c: f64| linear_rgb(l, c * cos, c * sin);
        // Allow matrix roundoff at the primaries, well below half an 8-bit step.
        let fits = |rgb: [f64; 3]| rgb.iter().all(|x| (-0.0000002..=1.0000002).contains(x));
        let (mut lo, mut hi) = (0.0, self.c.clamp(0.0, 0.5));
        let mut rgb = at(hi);
        if !fits(rgb) {
            for _ in 0..18 {
                let mid = (lo + hi) * 0.5;
                if fits(at(mid)) { lo = mid; } else { hi = mid; }
            }
            rgb = at(lo);
        }
        let [r, g, b] = rgb.map(encoded);
        Rgb { r, g, b }
    }
}
