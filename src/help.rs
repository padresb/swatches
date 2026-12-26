//! On-demand guide. Keep each Store package self-contained.
use std::{cell::RefCell, time::{Duration, Instant}};
use violet::{Canvas, Color, device::*, faceplate::{self as fp, parts, studio, scroll, Typography}};
use crate::GUIDE;

const START: f32 = 94.;
const VIEW: f32 = 760. - START;
const WIDTH: f32 = parts::W - 2. * (studio::EDGE + studio::IN);

fn fit(f: &Typography, mut style: fp::Style, text: &str, width: f32, line: f32) -> fp::Style {
    style.line = line;
    let measured = f.width(style, text);
    if measured > width { style.size *= width / measured; }
    style
}

pub fn header_ink(c: &mut Canvas, f: &Typography, name: &str, subtitle: &str, ink: Color, soft: Color) {
    // Align the two lines with the center of the page.
    f.label_mid(c, fit(f, fp::t().title, name, 151., 22.),  name, 0., parts::W, 35., ink);
    f.label_mid(c, fit(f, fp::t().body, subtitle, 264., 20.), subtitle, 0., parts::W, 56., soft);
    parts::square_key(c, 318., 36., "info", false);
}

fn info(x: f32, y: f32) -> bool {
    (310. ..356.).contains(&x) && (34. ..78.).contains(&y)
}

#[derive(Clone, Debug)]
pub struct Guide {
    visible: bool,
    down: Option<(f32, f32)>,
    dragged: bool,
    trail: fp::spring::Tracker,
    scroll: RefCell<scroll::Scroller>,
}

impl Default for Guide {
    fn default() -> Self {
        Self { visible: false, down: None, dragged: false, trail: Default::default(),
            scroll: RefCell::new(scroll::Scroller::new(VIEW, 0.)) }
    }
}

impl Guide {
    pub fn open(&self) -> bool { self.visible }

    pub fn cancel_touch(&mut self) {
        self.down = None;
        self.scroll.get_mut().cancel(Instant::now());
    }

    pub fn tick(&mut self) -> bool {
        let sc = self.scroll.get_mut();
        if !self.visible || !sc.moving() { return false; }
        sc.step(Instant::now());
        true
    }

    pub fn wait(&self, normal: Duration) -> Duration {
        if self.visible && self.scroll.borrow().moving() {
            normal.min(Duration::from_millis(16))
        } else { normal }
    }

    // Own the whole gesture, including release. Never send a guide tap to the app.
    pub fn handle(&mut self, e: &Event, enabled: bool) -> bool {
        if e.kind == LIFECYCLE { return false; }
        let (x,y) = (e.x as f32 / fp::SCALE, e.y as f32 / fp::SCALE);
        if !self.visible && self.down.is_none() &&
           !(enabled && e.kind == TOUCH_DOWN && info(x,y)) { return false; }
        let now = Instant::now();
        let t = scroll::stamp(e.t_us, now);
        let sc = self.scroll.get_mut();
        if e.kind == TOUCH_DOWN {
            self.down = Some((x,y));
            self.dragged = false;
            self.trail.start(t,x,y);
            if self.visible && y >= START { sc.down(y,t,now); }
            else if !self.visible || parts::back_hit(x,y) { fp::feel::haptic("press"); }
        } else if let Some((sx,sy)) = self.down {
            if e.kind != TOUCH_MOVE && e.kind != TOUCH_UP { return true; }
            let (dx,dy) = (x-sx,y-sy);
            self.dragged |= dx.abs().max(dy.abs()) > fp::tokens::gesture::SLOP;
            self.trail.add(t,x,y);
            let edge = sx < fp::back::edge() && dx > 10. && dx > dy.abs();
            if self.visible && sy >= START && self.dragged && !edge { sc.moved(y,t); }
            if e.kind == TOUCH_UP {
                self.down = None;
                if self.visible {
                    if sy >= START { sc.up(t,now); }
                    if (!self.dragged && parts::back_hit(sx,sy) && parts::back_hit(x,y))
                        || (edge && fp::back::release(&self.trail,dx / parts::W,parts::W).0) {
                        self.visible = false;
                        sc.set(0.);
                    }
                } else if enabled && !self.dragged && info(x,y) {
                    self.visible = true;
                    sc.set(0.);
                }
            }
        }
        true
    }

    pub fn draw(&self, c: &mut Canvas, f: &Typography) {
        if !self.visible {
            if self.down.is_some() && !self.dragged { parts::square_key(c,318.,36.,"info",true); }
            return;
        }
        let (g,b) = (fp::g(),fp::b());
        parts::ground(c);
        parts::back(c, !self.dragged && self.down.is_some_and(|(x,y)| parts::back_hit(x,y)));
        f.label_mid(c, fp::t().title, "How to use", 0., parts::W, studio::NAME_TOP, g.ink_1);
        let body = fp::t().body;
        let line = body.line;
        let text_ink = fp::colours::print_on(b.key, b.ink_2, 4.5);
        let offset = self.scroll.borrow().shown();
        c.set_clip(studio::rect(0.,START,parts::W,VIEW));
        let mut y = START - offset;
        for &(title, text) in GUIDE {
            let words = parts::wrap(f,body,text,WIDTH);
            let height = 40. + (1+words.len()) as f32 * line + 6.;
            if y+height > START && y < START+VIEW {
                studio::tile(c,studio::EDGE,y,parts::W-2.*studio::EDGE,height,b.key);
                let left = studio::EDGE + studio::IN;
                f.label(c,fit(f,body,title,WIDTH,line),title,left,y+20.,b.ink_1);
                for (i,word) in words.iter().enumerate() {
                    f.label(c,body,word,left,y+26.+line*(i+1) as f32,text_ink);
                }
            }
            y += height + studio::gap();
        }
        c.reset_clip();
        self.scroll.borrow_mut().resize(VIEW,(y+offset-START-VIEW).max(0.));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(kind: u16, x: i32, y: i32) -> Event {
        Event { kind, x, y, t_us:0, code:0, value:0 }
    }
    #[test]
    fn help_owns_taps_scrolls_and_returns() {
        let mut guide=Guide::default();
        let f=Typography::load();
        let mut c=Canvas::new(720,1600);
        assert!(!guide.handle(&event(TOUCH_DOWN,668,100),false));
        assert!(!guide.handle(&event(TOUCH_DOWN,540,100),true));
        for k in [TOUCH_DOWN,TOUCH_UP] { assert!(guide.handle(&event(k,668,100),true)); }
        assert!(guide.open());
        guide.draw(&mut c,&f);
        for (k,y) in [(TOUCH_DOWN,1120),(TOUCH_MOVE,700),(TOUCH_UP,500)] {
            assert!(guide.handle(&event(k,300,y),false));
        }
        guide.draw(&mut c,&f);
        assert!(guide.scroll.borrow().shown()>0.);
        for k in [TOUCH_DOWN,TOUCH_UP] { assert!(guide.handle(&event(k,56,120),false)); }
        assert!(!guide.open());
        assert!(!guide.handle(&event(TOUCH_DOWN,300,500),true));
    }
    #[test]
    fn edge_return_does_not_trigger_underlying_actions() {
        let mut g=Guide::default();
        for k in [TOUCH_DOWN,TOUCH_UP] { g.handle(&event(k,668,100),true); }
        for (kind,x) in [(TOUCH_DOWN,24),(TOUCH_MOVE,330),(TOUCH_UP,560)] {
            assert!(g.handle(&event(kind,x,500),true));
        }
        assert!(!g.open());
    }

    #[test]
    fn aborted_info_taps_do_not_open_and_guide_fits() {
        let mut guide=Guide::default();
        guide.handle(&event(TOUCH_DOWN,668,100),true);
        guide.cancel_touch();
        guide.handle(&event(TOUCH_UP,668,100),true);
        assert!(!guide.open());
        let f=Typography::load();
        let body=fp::t().body;
        assert!(fit(&f,body,crate::SUBTITLE,264.,20.).size>=12.);
        for &(heading,text) in GUIDE {
            assert!(!heading.is_empty() && !text.is_empty());
            assert!(parts::wrap(&f,body,text,WIDTH).iter().all(|s| f.width(body,s)<=WIDTH));
        }
    }
}
