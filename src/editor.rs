use crate::color::{Oklch, Rgb};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space { Oklch, Rgb, Hex }

#[derive(Clone, Debug)]
pub struct Editor {
    pub slot: usize,
    pub space: Space,
    pub rgb: Rgb,
    pub polar: Oklch,
    pub digits: String,
}

impl Editor {
    pub fn new(slot: usize, rgb: Rgb) -> Self {
        Self { slot, space: Space::Oklch, rgb, polar: rgb.to_oklch(), digits: String::new() }
    }

    pub fn set_rgb(&mut self, rgb: Rgb) {
        self.rgb = rgb;
        self.polar = rgb.to_oklch();
        self.digits.clear();
    }

    pub fn position(&self, i: usize) -> f64 {
        if self.space == Space::Oklch {
            [self.polar.l, self.polar.c / 0.4, self.polar.h / 360.][i]
        } else {
            f64::from([self.rgb.r, self.rgb.g, self.rgb.b][i]) / 255.
        }
    }

    pub fn slide(&mut self, i: usize, pos: f64) {
        let x = pos.clamp(0., 1.);
        if self.space == Space::Oklch {
            match i {
                0 => self.polar.l = x,
                1 => self.polar.c = 0.4 * x,
                _ => self.polar.h = 360. * x,
            }
            self.rgb = self.polar.to_rgb();
        } else {
            let v = (x * 255.).round() as u8;
            match i {
                0 => self.rgb.r = v,
                1 => self.rgb.g = v,
                _ => self.rgb.b = v,
            }
            self.polar = self.rgb.to_oklch();
        }
        self.digits.clear();
    }

    pub fn enter(&mut self, ch: char) {
        if self.digits.len() >= 6 { self.digits.clear(); }
        self.digits.push(ch);
        if let Some(rgb) = Rgb::from_hex(&self.digits) {
            self.rgb = rgb;
            self.polar = rgb.to_oklch();
        }
    }

    pub fn valid(&self) -> bool {
        self.space != Space::Hex || matches!(self.digits.len(), 0 | 3 | 6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_hue_survives_until_chroma_returns() {
        let mut e = Editor::new(0, Rgb::from_hex("#777").unwrap());
        e.slide(2, 0.5);
        assert_eq!(e.polar.h, 180.);
        e.slide(1, 0.2);
        assert!(e.rgb.g > e.rgb.r);
        e.space = Space::Rgb;
        e.slide(0, 2.);
        e.slide(1, -1.);
        e.slide(2, 0.5);
        assert_eq!(e.rgb.hex(), "#FF0080");
    }

    #[test]
    fn short_and_full_hex_entries_update_the_live_swatch() {
        let mut e = Editor::new(1, Rgb::default());
        e.space = Space::Hex;
        for ch in "ACB".chars() { e.enter(ch); }
        assert_eq!(e.rgb.hex(), "#AACCBB");
        e.enter('0');
        assert!(!e.valid());
        for ch in "2E".chars() { e.enter(ch); }
        assert!(e.valid());
        assert_eq!(e.rgb.hex(), "#ACB02E");
    }
}
