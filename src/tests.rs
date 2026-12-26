use super::*;
use color::{Rgb, Oklch};

fn tap(app: &mut App, x:i32, y:i32) {
    app.down(x,y);
    app.up(x,y);
}

#[test]
fn palette_gestures_keep_a_locked_color_through_undo_save_and_reopen() {
    let mut app = App::new(Book::default());
    tap(&mut app,622,412);
    assert!(app.book.now.locks[1]);
    let first = app.book.now;
    tap(&mut app,443,1180);
    assert_eq!(app.book.now.colors[1],first.colors[1]);
    assert_ne!(app.book.now.colors,first.colors);
    tap(&mut app,93,1180);
    assert_eq!(app.book.now,first);
    tap(&mut app,160,1320);
    tap(&mut app,443,1180);
    tap(&mut app,548,100);
    tap(&mut app,240,230);
    assert_eq!(app.book.now,first);
    assert_eq!(app.page,Page::Palette);
}

#[test]
fn editing_can_be_cancelled_or_applied_once() {
    let mut app = App::new(Book::default());
    let old = app.book.now;
    tap(&mut app,136,245);
    app.down(86,838); app.drag(523); app.up(650,848);
    assert_ne!(old.colors[0],app.editor.rgb);
    tap(&mut app,60,118);
    assert_eq!(app.book.now,old);
    tap(&mut app,136,245);
    tap(&mut app,321,643);
    tap(&mut app,672,838);
    tap(&mut app,631,115);
    assert_eq!(app.book.now.colors[0].r,255);
    app.perform(Action::Undo);
    assert_eq!(app.book.now,old);
}

#[test]
fn wcag_reference_contrasts_and_thresholds() {
    let black = Rgb::default();
    let white = Rgb::from_hex("#fff").unwrap();
    assert_eq!(black.contrast(black),1.);
    assert_eq!(white.contrast(black),21.);
    for (hex, ratio) in [("#f00",3.99848),("#0F0",1.37219),("#00F",8.59247),("#777",4.4781)] {
        let rgb = Rgb::from_hex(hex).unwrap();
        assert!((rgb.contrast(white)-ratio).abs()<0.0001);
        assert_eq!(rgb.contrast(white),white.contrast(rgb));
    }
    assert!(Rgb::from_hex("#767676").unwrap().contrast(white) >= 4.5);
    assert!(Rgb::from_hex("#777").unwrap().contrast(white) < 4.5);
}

#[test]
fn gamut_keeps_lightness_and_hue_while_reducing_chroma() {
    for h in (0..360).step_by(10) {
        let p = Oklch { l:0.65, c:0.65, h:h as f64 };
        let rgb = p.to_rgb();
        let fit = rgb.to_oklch();
        assert!((fit.l-p.l).abs() < 0.003);
        assert!(((fit.h-p.h+180.).rem_euclid(360.)-180.).abs() < 2.);
        assert!(fit.c < p.c);
        assert!([rgb.r,rgb.g,rgb.b].iter().any(|&x| x==0 || x==255));
    }
}

#[test]
fn oklch_reference_and_srgb_roundtrips() {
    let red = Rgb::from_hex("f00").unwrap().to_oklch();
    assert!((red.l-0.627955).abs()<0.00001 && (red.c-0.257683).abs()<0.00001 && (red.h-29.234).abs()<0.001);
    for r in (0..256).step_by(17) {
        for g in (0..256).step_by(17) {
            for b in (0..256).step_by(17) {
                let rgb=Rgb {r:r as u8,g:g as u8,b:b as u8};
                assert_eq!(rgb.to_oklch().to_rgb(),rgb);
                assert_eq!(Rgb::from_hex(&rgb.hex()),Some(rgb));
            }
        }
    }
    for bad in ["#3x0","#12345","0000ff00","🐈",""] { assert_eq!(Rgb::from_hex(bad),None); }
}

#[test]
fn render_and_check_interactive_regions() {
    let f = Typography::load();
    let mut app = App::new(Book::default());
    let mut c = violet::Canvas::new(720,1600);
    app.perform(Action::Lock(1));
    for name in ["palette","edit","hex","colorsaved"] {
        match name {
            "edit" => { app.perform(Action::Edit(1)); }
            "hex" => { app.perform(Action::Mode(Space::Hex)); }
            "colorsaved" => {
                app.perform(Action::Cancel);
                for _ in 0..5 { app.perform(Action::Save); app.perform(Action::Generate(1)); }
                app.perform(Action::Library);
            }
            _ => {}
        }
        view::draw(&app,&mut c,&f);
        if name=="palette" {
            for i in 0..5 {
                let rgb = app.book.now.colors[i];
                assert_eq!(c.px[(260+160*i)*720+360],u32::from_be_bytes([255,rgb.r,rgb.g,rgb.b]));
            }
        }
        if let Some(dir) = std::env::var_os("SWATCHES_FRAMES") {
            let mut image = vec![0u8;54];
            image[..2].copy_from_slice(b"BM");
            for (off, v) in [(2,54+720*1600*3u32),(10,54),(14,40),(18,720),(22,1600)] {
                image[off..off+4].copy_from_slice(&v.to_le_bytes());
            }
            image[26]=1; image[28]=24;
            for row in c.px.chunks(720).rev() {
                for px in row { image.extend_from_slice(&px.to_le_bytes()[..3]); }
            }
            fs::write(Path::new(&dir).join(format!("{name}.bmp")),image).unwrap();
        }
    }
}

#[test]
fn camera_is_opt_in_and_color_remains_a_draft_until_done() {
    let mut app = App::new(Book::default());
    app.perform(Action::Lock(0));
    let initial = app.book.now;
    tap(&mut app,85,112);
    assert_eq!(app.page,Page::Camera);
    assert_eq!(app.editor.slot,1);
    assert!(app.capture.is_none());
    app.photo = Some(eyedrop::Photo { width:640, height:640, pixels:vec![0xff123456;640*640] });
    tap(&mut app,36,342);
    assert_eq!(app.page,Page::Camera);
    tap(&mut app,40,300);
    assert_eq!(app.page,Page::Edit);
    assert!(app.photo.is_none());
    assert_eq!(app.book.now,initial);
    assert_eq!(app.editor.rgb.hex(),"#123456");
    app.perform(Action::Apply);
    assert_eq!(app.book.now.colors[1].hex(),"#123456");
    assert_eq!(app.book.now.colors[0],initial.colors[0]);
}

#[test]
fn camera_failure_preserves_the_color_being_edited() {
    let mut app = App::new(Book::default());
    app.perform(Action::Edit(3));
    app.editor.slide(2,0.7);
    let old = app.editor.rgb;
    app.perform(Action::Camera);
    app.camera_error = Some("Camera access denied");
    app.perform(Action::Cancel);
    assert_eq!(app.page,Page::Edit);
    assert_eq!(app.editor.rgb,old);
    assert!(app.camera_error.is_none());
}

#[test]
fn guide_and_saved_have_independent_targets() {
    let mut app = App::new(Book::default());
    let first = app.book.now;
    assert_eq!(view::hit(&app,668,100),None);
    tap(&mut app,548,92);
    assert_eq!(app.page,Page::Saved);
    assert_eq!(app.book.now,first);
    assert!(app.capture.is_none());
    tap(&mut app,86,106);
    assert_eq!(app.page,Page::Palette);
}
