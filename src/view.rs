use crate::{Action, App, Page, Space, book::MODES, color::Rgb};
use violet::{Canvas, Color, Rect, faceplate::{self as fp, studio as st, Typography}};
use Action::*;

const GREY: Color = 0xff646468;
const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };
const WHITE: Rgb = Rgb { r: 255, g: 255, b: 255 };
const DIGITS: &[u8] = b"0123456789ABCDEF";
const TABS: [(Space, &str); 3] = [(Space::Oklch, "OKLCH"), (Space::Rgb, "RGB"), (Space::Hex, "Hex")];

fn rgb(v: Rgb) -> Color { u32::from_be_bytes([255, v.r, v.g, v.b]) }
fn ink(v: Rgb) -> Color {
    if BLACK.contrast(v) >= WHITE.contrast(v) { st::INK } else { st::GROUND }
}

pub fn hit(app: &App, x: i32, y: i32) -> Option<Action> {
    let (x, y) = (x / 2, y / 2);
    if !(0..360).contains(&x) { return None; }
    if (30..80).contains(&y) {
        if x < 85 { return Some(if app.page == Page::Palette { Camera } else { Cancel }); }
        if app.page == Page::Palette {
            return (238..310).contains(&x).then_some(Library);
        }
        if x > 275 {
            return match app.page {
                Page::Edit => Some(Apply),
                Page::Saved if !app.book.saved.is_empty() => Some(Remove),
                _ => None,
            };
        }
    }
    if !(8..352).contains(&x) { return None; }
    match app.page {
        Page::Palette => match y {
            92..=491 => {
                let i = ((y - 92) / 80) as usize;
                Some(if x >= 280 { Lock(i) } else { Edit(i) })
            }
            502..=557 => Some(Generate(if x < 85 { -1 } else { 1 })),
            564..=627 if x < 110 => app.book.can_undo().then_some(Undo),
            564..=627 => Some(Generate(0)),
            635..=694 => Some(if x < 180 { Save } else { Export }),
            _ => None,
        },
        Page::Edit => match y {
            302..=355 => Some(Mode(TABS[((x - 8) / 116) as usize].0)),
            382..=617 if app.editor.space == Space::Hex => {
                Some(Type(DIGITS[((y - 382) / 59 * 4 + (x - 8) / 87) as usize] as char))
            }
            364..=627 if app.editor.space != Space::Hex => Some(Slide(((y - 364) / 88) as usize)),
            638..=697 if app.editor.space == Space::Hex && x > 180 => Some(Erase),
            638..=697 => Some(Camera),
            _ => None,
        },
        Page::Saved if (94..710).contains(&y) => {
            let i = ((y - 94) / 77) as usize;
            (i < app.book.saved.len()).then_some(Open(i))
        }
        Page::Camera if app.capture.is_none() && (637..699).contains(&y) => Some(Capture),
        Page::Camera if app.photo.is_some() && (20..340).contains(&x) && (150..470).contains(&y) => Some(Pick),
        _ => None,
    }
}

fn mid(c: &mut Canvas, f: &Typography, text: &str, x: f32, y: f32, col: Color) {
    f.label_mid(c, fp::t().caption, text, x - 60., x + 60., y, col);
}

fn button(app: &App, c: &mut Canvas, f: &Typography, act: Action, rect: [f32;4], text: &str, dark: bool) {
    let [x,y,w,h] = rect;
    st::key(c, f, x,y,w,h,text,dark, if app.pressed == Some(act) { 1.0f32 } else { 0. },0.,|_,_,_,_,_|{});
}

fn lock(c: &mut Canvas, x: f32, y: f32, color: Color, bg: Color, closed: bool) {
    let cx = if closed { x } else { x + 20. };
    c.circle(cx, y - 8., 14., color);
    c.circle(cx, y - 8., 10., bg);
    c.fill(Rect::new((cx - 15.) as i32, y as i32 - 8, (cx + 15.) as i32, y as i32 + 6), bg);
    c.fill(Rect::new(cx as i32 - 14, y as i32 - 9, cx as i32 - 10, y as i32 + 2), color);
    if closed { c.fill(Rect::new(cx as i32 + 10, y as i32 - 9, cx as i32 + 14, y as i32 + 2), color); }
    let r = Rect::new(x as i32 - 19, y as i32 - 2, x as i32 + 19, y as i32 + 25);
    c.round_rect(r, 7., color);
    if !closed { c.round_rect(Rect::new(r.x0+4, r.y0+4, r.x1-4, r.y1-4), 4., bg); }
    else { c.circle(x, y + 11., 3.8, bg); }
}

fn palette(app: &App, c: &mut Canvas, f: &Typography) {
    let p = app.book.now;
    let style = fp::Style { size: 21., line: 26., weight: 500, ..fp::t().heading };
    for (i, &color) in p.colors.iter().enumerate() {
        let y = 92. + i as f32 * 80.;
        let fg = ink(color);
        let bg = rgb(color);
        c.round_rect(st::rect(8., y, 344., 76.), 31., bg);
        f.label(c, style, &color.hex(), 27., y + 25., fg);
        lock(c, 622., 2. * (y + 37.), fg, bg, p.locks[i]);
        if app.pressed == Some(Lock(i)) || app.pressed == Some(Edit(i)) {
            c.fill(st::rect(28., y + 54., 93., 1.), fg);
        }
    }
    for (x, sign) in [(57.0, 1.0), (663.0, -1.0)] {
        for d in [-1., 1.] { c.line(x, 1058., x + 12.*sign, 1058. + d*12., 3.5, st::INK); }
    }
    st::words_centred(c,f,MODES[p.mode].1,180.,518.,st::INK);
    if app.book.can_undo() {
        button(app,c,f,Undo,[8.,564.,100.,63.],"Undo",false);
    } else {
        c.round_rect(st::rect(8.,564.,100.,63.),st::KEY_RADIUS*2.,st::TILE);
        st::words_centred(c,f,"Undo",58.,585.,0xff99999d);
    }
    button(app,c,f,Generate(0),[112.,564.,240.,63.],"Regenerate",true);
    button(app,c,f,Save,[8.,635.,170.,59.],"Save",false);
    button(app,c,f,Export,[182.,635.,170.,59.],"Export CSS",false);
}

fn badge(c: &mut Canvas, f: &Typography, x: f32, bg: Rgb, fg: Rgb, name: &str) {
    let ratio = bg.contrast(fg);
    let grade = if ratio >= 7. { "AAA" } else if ratio >= 4.5 { "AA" }
        else if ratio >= 3. { "AA large" } else { "Fail" };
    let score = (100. * ratio).floor() / 100.;
    mid(c,f,name,x,222.,rgb(fg));
    mid(c,f,&format!("{score:.2}×  {grade}"),x,246.,rgb(fg));
}

fn editor(app: &App, c: &mut Canvas, f: &Typography) {
    let e = &app.editor;
    let fg = ink(e.rgb);
    c.round_rect(st::rect(8.,92.,344.,195.),41.,rgb(e.rgb));
    let code = if e.space == Space::Hex && !e.digits.is_empty() {
        format!("#{:_<6}", e.digits)
    } else { e.rgb.hex() };
    let title = fp::Style { size: 31., line: 40., weight: 500, ..fp::t().heading };
    f.label_mid(c,title,&code,8.,352.,126.,fg);
    mid(c,f,"Text contrast",180.,182.,fg);
    c.round_rect(st::rect(20.,213.,158.,56.),27.,st::GROUND);
    c.round_rect(st::rect(182.,213.,158.,56.),27.,st::INK);
    badge(c,f,99.,e.rgb,BLACK,"Black");
    badge(c,f,261.,e.rgb,WHITE,"White");
    for (i,(space,name)) in TABS.into_iter().enumerate() {
        button(app,c,f,Mode(space),[8.+116.*i as f32,302.,112.,53.],name,space==e.space);
    }
    if e.space == Space::Hex {
        for (i, &b) in DIGITS.iter().enumerate() {
            button(app,c,f,Type(b as char),[8.+(i%4) as f32*87.,382.+(i/4) as f32*59.,83.,55.],&(b as char).to_string(),false);
        }
        button(app,c,f,Camera,[8.,638.,170.,59.],"Camera",false);
        button(app,c,f,Erase,[182.,638.,170.,59.],"Backspace",false);
    } else {
        let names = if e.space == Space::Oklch { ["Lightness","Chroma","Hue"] } else { ["Red","Green","Blue"] };
        for (i, label) in names.iter().enumerate() {
            let top = 376. + 88. * i as f32;
            let value = if e.space == Space::Oklch {
                match i {
                    0 => format!("{:.1}%", e.polar.l*100.),
                    1 => format!("{:.3}", e.polar.c),
                    _ => format!("{:.0}°", e.polar.h),
                }
            } else {
                let n = [e.rgb.r, e.rgb.g, e.rgb.b][i];
                format!("{n}  /  {n:02X}")
            };
            f.label(c,fp::t().caption,label,24.,top,st::INK);
            f.label_end(c,fp::t().caption,&value,336.,top,st::INK);
            let y = 2.*top + 86.;
            let mut sample = e.clone();
            for col in 0..156 {
                sample.slide(i, col as f64 / 155.);
                let x = 48 + 4 * col;
                c.fill(Rect::new(x,y as i32-17,x+4,y as i32+17),rgb(sample.rgb));
            }
            let x = 48. + e.position(i) as f32 * 624.;
            c.circle(x,y,25.,st::INK);
            c.circle(x,y,22.,st::GROUND);
            c.circle(x,y,15.,rgb(e.rgb));
        }
        button(app,c,f,Camera,[8.,638.,344.,59.],"Sample from camera",false);
    }
}

fn library(app: &App, c: &mut Canvas, f: &Typography) {
    if app.book.saved.is_empty() {
        st::words_centred(c,f,"No palettes yet",180.,338.,st::INK);
        mid(c,f,"Save a palette to see it here.",180.,371.,GREY);
    }
    for (i,p) in app.book.saved.iter().enumerate() {
        let y = 94.+i as f32*77.;
        for (j, &color) in p.colors.iter().enumerate() {
            let x = 8.+69.*j as f32;
            c.round_rect(st::rect(x,y,67.,69.),22.,rgb(color));
            if p.locks[j] { lock(c,(x+33.)*2.,2.*(y+34.),ink(color),rgb(color),true); }
        }
        if app.removing {
            c.circle(644.,2.*(y+34.),30.,st::PROBLEM);
            c.line(631.,2.*(y+34.),657.,2.*(y+34.),5.,st::GROUND);
        }
    }
}

pub fn draw(app: &App, c: &mut Canvas, f: &Typography) {
    st::page(c);
    let (left,title,right,hint) = match app.page {
        Page::Palette => ("Camera","Swatches","Saved",
            if app.book.now.locks.iter().all(|&v| v) { "Unlock a color to regenerate it" }
            else if app.book.now.locks.contains(&true) { "Regenerate changes only unlocked colors" }
            else if !app.book.can_undo() && app.book.saved.is_empty() { "Lock one color, then tap Regenerate" }
            else { "Tap a color to edit or a lock to keep it" }),
        Page::Edit => ("Cancel","Edit color","Done",if app.editor.space == Space::Hex { "Enter three or six hex digits" } else { "WCAG 2.1 contrast against this color" }),
        Page::Saved => ("Back","Saved",if app.book.saved.is_empty() { "" } else if app.removing { "Done" } else { "Remove" },
                       if app.removing { "Tap a palette twice to remove it" } else { "Choose a palette to restore its colors and locks" }),
        Page::Camera => ("Cancel","Camera","","The photo stays in memory and is never saved"),
    };
    if app.page == Page::Palette {
        crate::help::header_ink(c,f,title,crate::SUBTITLE,st::INK,GREY);
        st::words_centred(c,f,left,43.,35.,st::INK);
        st::words_centred(c,f,right,274.,35.,st::INK);
    } else {
        st::name(c,f,title,st::NAME_TOP);
        st::words_centred(c,f,left,43.,49.,st::INK);
        st::words_centred(c,f,right,317.,49.,st::INK);
    }
    match app.page {
        Page::Palette => palette(app,c,f),
        Page::Edit => editor(app,c,f),
        Page::Saved => library(app,c,f),
        Page::Camera => {
            mid(c,f,&format!("Choose a color for swatch {}", app.editor.slot + 1),180.,102.,GREY);
            if let Some(image) = &app.photo {
                for (row,src) in image.pixels.chunks_exact(640).take(640).enumerate() {
                    let offset = (300+row)*c.w+40;
                    c.px[offset..offset+640].copy_from_slice(src);
                }
                st::words_centred(c,f,"Tap a color in the photo",180.,512.,st::INK);
            } else {
                c.round_rect(st::rect(20.,150.,320.,320.),36.,st::TILE);
                let line = if app.capture.is_some() { "Waiting for camera" }
                    else if app.camera_error.is_some() { "Camera unavailable" }
                    else { "Point at a color" };
                st::words_centred(c,f,line,180.,280.,st::INK);
                let info = app.camera_error.unwrap_or(if app.capture.is_some() {
                    "Allow camera access if prompted"
                } else { "Take a photo, then tap to sample" });
                mid(c,f,&f.fit(fp::t().caption,info,302.),180.,318.,GREY);
            }
            if app.capture.is_none() {
                let caption = if app.photo.is_some() { "Retake" } else if app.camera_error.is_some() { "Try again" } else { "Take photo" };
                button(app,c,f,Capture,[8.,638.,344.,61.],caption,true);
            }
        }
    }
    let text = f.fit(fp::t().caption, if app.message.is_empty() {hint} else {&app.message}, 334.);
    mid(c,f,&text,180.,720.,GREY);
    fp::home_indicator(c);
}
