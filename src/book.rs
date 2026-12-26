use crate::color::{Harmony, Oklch, Rgb};
use std::collections::VecDeque;
use std::fmt::Write;
use std::{fs, io, path::Path};

pub const MODES: [(Harmony, &str); 4] = [
    (Harmony::Complementary, "Complementary"),
    (Harmony::Split, "Split complementary"),
    (Harmony::Triadic, "Triadic"),
    (Harmony::Monochrome, "Monochrome"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub colors: [Rgb; 5],
    pub locks: [bool; 5],
    pub mode: usize,
    step: u32,
}

impl Default for Palette {
    fn default() -> Self {
        let colors = ["#183747", "#277F77", "#B6D7C6", "#FFE4B7", "#EA6E48"]
            .map(|s| Rgb::from_hex(s).unwrap());
        Self { colors, locks: [false; 5], mode: 1, step: 0 }
    }
}

impl Palette {
    // Start with a locked color when there is one. Keep the hue relationships
    // and vary lightness and chroma for successive rolls of the same harmony.
    pub fn generate(&mut self, direction: i32) {
        if self.locks.iter().all(|&v| v) { return; }
        self.mode = (self.mode as i32 + direction).rem_euclid(4) as usize;
        self.step = self.step.wrapping_add(1);
        let seed = f64::from(self.step);
        let locked = self.locks.iter().position(|&x| x);
        let base = locked.map_or_else(|| Oklch {
            l: 0.57 + 0.15 * (seed * 1.7).sin(),
            c: 0.14 + 0.05 * (seed * 2.8).cos(),
            h: (seed * 137.507764 + 87.).rem_euclid(360.),
        }.to_rgb(), |i| self.colors[i]);
        let generated = base.harmony(MODES[self.mode].0);
        let start = locked.unwrap_or(0);
        for (offset, rgb) in generated.into_iter().enumerate() {
            let index = (start + offset) % 5;
            if self.locks[index] { continue; }
            let mut tone = rgb.to_oklch();
            if locked.is_some() {
                let wave = seed * 2.4 + offset as f64 * 1.2;
                tone.l = (tone.l + 0.075 * wave.sin()).clamp(0.08, 0.97);
                tone.c *= 1.0 + 0.20 * wave.cos();
            }
            self.colors[index] = tone.to_rgb();
        }
    }

    fn encode(self) -> String {
        let mut line = format!("{} {}", self.mode, self.step);
        for (color, lock) in self.colors.iter().zip(self.locks) {
            write!(&mut line, " {}{}", if lock { "+" } else { "-" }, color.hex()).unwrap();
        }
        line
    }

    fn decode(line: &str) -> Option<Self> {
        let mut parts = line.split_whitespace();
        let mut p = Palette { mode: parts.next()?.parse().ok()?, step: parts.next()?.parse().ok()?, ..Default::default() };
        if p.mode >= MODES.len() { return None; }
        for i in 0..5 {
            let word = parts.next()?;
            p.locks[i] = match word.as_bytes().first()? { b'+' => true, b'-' => false, _ => return None };
            p.colors[i] = Rgb::from_hex(&word[1..])?;
        }
        parts.next().is_none().then_some(p)
    }

    pub fn css(self) -> String {
        let mut data = String::from(":root {\n");
        for (i, rgb) in self.colors.iter().enumerate() {
            writeln!(&mut data, "  --swatch-{}: {};", i + 1, rgb.hex()).unwrap();
        }
        data + "}\n"
    }

    pub fn export(self, folder: &Path) -> io::Result<String> {
        use std::io::Write;
        fs::create_dir_all(folder)?;
        for i in 1..=9999 {
            let name = format!("set{i:04}.css");
            let path = folder.join(&name);
            let mut file = match fs::File::create_new(&path) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                other => other?,
            };
            if let Err(e) = file.write_all(self.css().as_bytes()) {
                drop(file);
                let _ = fs::remove_file(path);
                return Err(e);
            }
            return Ok(name);
        }
        Err(io::Error::other("Export limit reached"))
    }
}

#[derive(Default)]
pub struct Book {
    pub now: Palette,
    pub saved: Vec<Palette>,
    undo: VecDeque<Palette>,
}

impl Book {
    pub fn change(&mut self, next: Palette) {
        if self.now == next { return; }
        if self.undo.len() == 30 { self.undo.pop_front(); }
        self.undo.push_back(self.now);
        self.now = next;
    }

    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn undo(&mut self) {
        if let Some(p) = self.undo.pop_back() { self.now = p; }
    }

    pub fn save(&mut self) -> &'static str {
        if self.saved.iter().any(|p| p.colors == self.now.colors && p.locks == self.now.locks && p.mode == self.now.mode) {
            return "Already in Saved";
        }
        if self.saved.len() >= 8 { return "Remove a palette in Saved to make room"; }
        self.saved.insert(0, self.now);
        "Palette saved"
    }

    pub fn persist(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let mut data = self.now.encode();
        for p in &self.saved { data.push('\n'); data.push_str(&p.encode()); }
        fs::write(dir.join("book.tmp"), data)?;
        fs::rename(dir.join("book.tmp"), dir.join("book"))
    }

    pub fn load(data: &str) -> Self {
        let mut lines = data.lines();
        Self { now: lines.next().and_then(Palette::decode).unwrap_or_default(),
            saved: lines.filter_map(Palette::decode).take(8).collect(), undo: Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lock_combination_survives_a_roll_in_every_mode() {
        for mask in 0..32 {
            let mut p = Palette::default();
            for i in 0..5 { p.locks[i] = mask & (1 << i) != 0; }
            for _ in 0..4 {
                let old = p;
                p.generate(1);
                for i in 0..5 {
                    if p.locks[i] { assert_eq!(p.colors[i], old.colors[i]); }
                }
                if mask == 31 { assert_eq!(old, p); } else { assert_ne!(old.colors, p.colors); }
            }
        }
    }

    #[test]
    fn repeated_rolls_with_one_open_slot_produce_new_options() {
        for i in 0..5 {
            let mut p = Palette { locks: [true; 5], ..Default::default() };
            p.locks[i] = false;
            let mut options = vec![];
            for _ in 0..16 { p.generate(0); options.push(p.colors[i].hex()); }
            options.sort(); options.dedup();
            assert!(options.len() >= 10);
        }
    }

    #[test]
    fn undo_replays_the_same_generation_and_keeps_locks() {
        let mut b = Book::default();
        b.now.locks[2] = true;
        let mut next = b.now;
        next.generate(0);
        b.change(next);
        b.undo();
        assert!(b.now.locks[2]);
        b.now.generate(0);
        assert_eq!(b.now, next);
    }

    #[test]
    fn disk_roundtrip_and_export_retain_every_color() {
        let dir = std::env::temp_dir().join(format!("swatches-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut b = Book::default();
        b.now.locks[1] = true;
        for _ in 0..9 {
            b.now.generate(1); b.save(); b.save();
        }
        assert_eq!(b.saved.len(), 8);
        b.persist(&dir).unwrap();
        let data = fs::read_to_string(dir.join("book")).unwrap();
        assert!(data.len() < 4096);
        let restored = Book::load(&data);
        assert_eq!(restored.saved, b.saved);
        assert_eq!(restored.now, b.now);
        let first = b.now.export(&dir).unwrap();
        assert_ne!(b.now.export(&dir).unwrap(), first);
        let css = fs::read_to_string(dir.join(first)).unwrap();
        for color in b.now.colors { assert!(css.contains(&color.hex())); }
        fs::remove_dir_all(dir).unwrap();
        assert_eq!(Book::load("4 87\n0 4 !corrupt").now, Palette::default());
    }
}
