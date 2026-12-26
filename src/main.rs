mod help;
mod book;
mod color;
mod editor;
mod view;
mod eyedrop;

use book::Book;
use editor::{Editor, Space};
use std::{fs, io, path::Path, sync::mpsc::RecvTimeoutError, time::{Instant, Duration}};
use violet::{Screen, faceplate::Typography, device::{TOUCH_DOWN, TOUCH_MOVE, TOUCH_UP}};

pub const SUBTITLE: &str = "Create and explore color palettes";
pub const GUIDE: &[(&str, &str)] = &[
    ("Build around one color",
     "Tap a lock to keep a favorite color. Tap Regenerate to change the others. Undo brings the previous palette back."),
    ("Try a harmony",
     "Use the arrows below the colors. Complementary pairs opposite hues. Triadic spaces three hues evenly. Monochrome explores shades of one hue."),
    ("Fine-tune a swatch",
     "Tap a color. Adjust lightness, color intensity and hue in OKLCH, move the RGB sliders or enter a hex code. Tap Done."),
    ("Check readability",
     "The badges compare black and white text on your color. For regular text, look for AA or AAA."),
    ("Sample a photo",
     "Choose Camera and take a photo. Tap a color in the image, then confirm with Done. The photo is never saved."),
    ("Keep your work",
     "Save up to eight palettes. Tap Saved to reopen one. Export CSS writes the five colors to /data/swatches/."),
];

const FOLDER: &str = "/data/swatches";
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
enum Page { Palette, Edit, Saved, Camera }
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
enum Action {
    Edit(usize), Lock(usize), Undo, Generate(i32), Save, Export, Library, Open(usize),
    Remove, Cancel, Apply, Mode(Space), Slide(usize), Type(char), Erase, Camera,
    Capture, Pick,
}

struct App {
    book: Book,
    page: Page,
    editor: Editor,
    pressed: Option<Action>,
    removing: bool,
    confirm: Option<usize>,
    message: String,
    until: Option<Instant>,
    from_palette: bool,
    capture: Option<eyedrop::Eyedrop>,
    photo: Option<eyedrop::Photo>,
    camera_error: Option<&'static str>,
}

impl App {
    fn new(book: Book) -> Self {
        let editor = Editor::new(0, book.now.colors[0]);
        Self { book, page: Page::Palette, editor, pressed: None, removing: false,
            confirm: None, message: String::new(), until: None, from_palette: false,
            capture: None, photo: None, camera_error: None }
    }
    fn notice(&mut self, text: impl Into<String>) {
        self.message = text.into();
        self.until = Some(Instant::now() + Duration::from_secs(3));
    }
    fn clear(&mut self) {
        self.message.clear(); self.until = None; self.confirm = None;
    }
    fn down(&mut self, x: i32, y: i32) {
        self.pressed = view::hit(self, x, y);
        self.drag(x);
    }
    fn drag(&mut self, x: i32) -> bool {
        if let Some(Action::Slide(i)) = self.pressed {
            self.editor.slide(i, f64::from(x - 48) / 624.);
            return true;
        }
        false
    }
    fn up(&mut self, x: i32, y: i32) -> bool {
        self.drag(x);
        let Some(key) = self.pressed.take() else { return false };
        if view::hit(self, x, y) != Some(key) { return false; }
        if key == Action::Pick {
            if let Some(rgb) = self.photo.as_ref().and_then(|p| p.pick((x - 40) as usize, (y - 300) as usize)) {
                self.editor.set_rgb(rgb);
                self.photo = None;
                self.page = Page::Edit;
            }
            return false;
        }
        self.perform(key)
    }

    // Only commits alter the book. Editing and permission prompts are drafts.
    fn perform(&mut self, action: Action) -> bool {
        use Action::*;
        let previous = self.confirm;
        self.clear();
        let mut p = self.book.now;
        match action {
            Edit(i) => {
                self.editor = Editor::new(i, p.colors[i]);
                self.page = Page::Edit;
                return false;
            }
            Lock(i) => { p.locks[i] = !p.locks[i]; self.book.change(p); }
            Undo => self.book.undo(),
            Generate(direction) => {
                if p.locks.iter().all(|x| *x) {
                    self.notice("Unlock a color to make room"); return false;
                }
                p.generate(direction);
                self.book.change(p);
            }
            Save => {
                let result = self.book.save();
                self.notice(result);
            }
            Export => {
                self.notice(match p.export(Path::new(FOLDER)) {
                    Ok(name) => format!("Saved {FOLDER}/{name}"),
                    Err(_) => "Export failed. Check free space.".into(),
                });
                return false;
            }
            Library => { self.page = Page::Saved; self.removing = false; return false; }
            Remove => { self.removing = !self.removing; return false; }
            Open(i) if self.removing => {
                if previous != Some(i) {
                    self.notice(format!("Tap palette {} again to remove it", i + 1));
                    self.confirm = Some(i);
                    return false;
                }
                self.book.saved.remove(i);
                self.removing = false;
                self.notice("Removed from Saved");
            }
            Open(i) => {
                self.book.change(self.book.saved[i]);
                self.page = Page::Palette;
            }
            Cancel => {
                self.page = if self.page == Page::Camera && !self.from_palette { Page::Edit } else { Page::Palette };
                self.removing = false;
                self.capture = None;
                self.photo = None;
                self.camera_error = None;
                return false;
            }
            Apply => {
                if !self.editor.valid() { self.notice("Enter three or six hex digits"); return false; }
                p.colors[self.editor.slot] = self.editor.rgb;
                self.book.change(p);
                self.page = Page::Palette;
            }
            Mode(space) => { self.editor.space = space; self.editor.digits.clear(); return false; }
            Type(ch) => { self.editor.enter(ch); return false; }
            Erase => {
                self.editor.digits.pop();
                if self.editor.digits.is_empty() {
                    self.editor.set_rgb(p.colors[self.editor.slot]);
                } else if let Some(c) = color::Rgb::from_hex(&self.editor.digits) {
                    self.editor.rgb = c;
                    self.editor.polar = c.to_oklch();
                }
                return false;
            }
            Slide(_) => return false,
            Camera => {
                self.from_palette = self.page == Page::Palette;
                if self.from_palette {
                    let Some(i) = p.locks.iter().position(|x| !*x) else {
                        self.notice("Unlock a color to make room"); return false;
                    };
                    self.editor = Editor::new(i, p.colors[i]);
                }
                self.page = Page::Camera;
                return false;
            }
            Capture => {
                if self.capture.is_none() {
                    self.camera_error = None;
                    self.photo = None;
                    self.capture = Some(eyedrop::Eyedrop::start());
                }
                return false;
            }
            Pick => return false,
        }
        true
    }
}

fn main() -> io::Result<()> {
    let mut screen = Screen::open()?;
    let mut canvas = screen.canvas();
    let events = violet::events()?;
    let fonts = Typography::load();
    let dir = Path::new(FOLDER);
    let mut app = App::new(Book::load(&fs::read_to_string(dir.join("book")).unwrap_or_default()));
    let mut dirty = true;
    let mut guide = help::Guide::default();
    loop {
        dirty |= guide.tick();
        if dirty {
            if !guide.open() { view::draw(&app, &mut canvas, &fonts); }
            guide.draw(&mut canvas, &fonts);
            screen.show_all(&canvas);
            dirty = false;
        }
        let mut wait = app.until.map_or(Duration::from_secs(3600), |t| t.saturating_duration_since(Instant::now()));
        if app.capture.is_some() {
            wait = wait.min(Duration::from_millis(55));
            if let Some(result) = app.capture.as_mut().and_then(eyedrop::Eyedrop::poll) {
                app.capture = None;
                match result {
                    Ok(p) => app.photo = Some(p),
                    Err(reason) => app.camera_error = Some(reason),
                }
                dirty = true;
                continue;
            }
        }
        match events.recv_timeout(guide.wait(wait)) {
            Ok(e) if e.low_memory() && app.page == Page::Camera => {
                app.capture = None;
                app.photo = None;
                app.camera_error = Some("Low memory. Use the sliders.");
                dirty = true;
            }
            Ok(e) if e.kind == violet::device::LIFECYCLE => {
                if e.value == violet::device::QUIT { return Ok(()); }
                guide.cancel_touch();
                app.pressed = None;
                dirty |= e.focus_gained();
            }
            Ok(e) if guide.handle(&e, app.page == Page::Palette && app.pressed.is_none()) => {
                dirty = true;
            }
            Ok(e) if e.kind == TOUCH_DOWN => { app.down(e.x, e.y); dirty = true; }
            Ok(e) if e.kind == TOUCH_MOVE => { dirty |= app.drag(e.x); }
            Ok(e) if e.kind == TOUCH_UP => {
                let key = app.pressed;
                let changed = app.up(e.x, e.y);
                if changed && app.book.persist(dir).is_err() {
                    app.notice("Couldn’t save. Check free space.");
                }
                if changed { violet::haptic("commit"); }
                else if matches!(key, Some(Action::Slide(_))) { violet::haptic("tick"); }
                dirty = true;
            }
            Err(RecvTimeoutError::Timeout) => {
                if app.until.is_some_and(|t| t <= Instant::now()) { app.clear(); dirty = true; }
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
