//! A single local still. Dropping the request cancels a pending capture.
use crate::color::Rgb;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
    Arc,
};
use std::thread;
use std::time::{Duration, Instant};
use violet::{camera, Canvas};

const TIMEOUT: Duration = Duration::from_secs(30);
const UNAVAILABLE: &str = "Camera unavailable. Try the color sliders.";
const TIMED_OUT: &str = "Camera timed out. Try again.";

pub struct Photo {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u32>,
}

impl Photo {
    /// Coordinates are in the original photo, measured from its top left.
    pub fn pick(&self, x: usize, y: usize) -> Option<Rgb> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let pixel = *self.pixels.get(y.checked_mul(self.width)?.checked_add(x)?)?;
        Some(Rgb { r: (pixel >> 16) as u8, g: (pixel >> 8) as u8, b: pixel as u8 })
    }
}

type Capture = Result<Photo, &'static str>;

fn capture(stop: &AtomicBool, started: Instant) -> Capture {
    let active = || !stop.load(Ordering::Relaxed) && started.elapsed() < TIMEOUT;
    while active() {
        match violet::sys("consent camera").as_str() {
            "allow" => break,
            "pending" => thread::sleep(Duration::from_millis(150)),
            "deny" => return Err("Camera access denied. Use the sliders or change Settings."),
            _ => return Err(UNAVAILABLE),
        }
    }
    if !active() {
        return Err(TIMED_OUT);
    }
    let mut device = camera::Camera::open().map_err(|_| UNAVAILABLE)?;
    while active() {
        let frame = device.next().map_err(|_| UNAVAILABLE)?;
        if !active() {
            break;
        }
        let info = frame.info;
        if info.state & camera::TORN != 0 || info.state & 0xff != camera::STREAMING {
            thread::sleep(Duration::from_millis(30));
            continue;
        }
        return develop(&frame);
    }
    Err(TIMED_OUT)
}

fn develop(frame: &camera::Frame<'_>) -> Capture {
    const SIDE: usize = 640;
    let info = frame.info;
    let row_bytes = match info.format & 0xff {
        camera::RAW8 => info.width as usize,
        camera::RAW10 => (info.width as usize).div_ceil(4) * 5,
        _ => return Err(UNAVAILABLE),
    };
    let shortest = info.width.min(info.height) as usize / 2;
    let stride = info.stride as usize;
    if shortest == 0 || stride < row_bytes || frame.data.len() / stride < info.height as usize {
        return Err(UNAVAILABLE);
    }
    let mut image = Canvas::new(SIDE, SIDE);
    let bounds = image.bounds();
    let mut develop = camera::Develop::default();
    develop.balance(frame);
    develop.draw(frame, &mut image, bounds, SIDE.div_ceil(shortest) as i32);
    Ok(Photo { width: SIDE, height: SIDE, pixels: image.px.to_vec() })
}

pub struct Eyedrop {
    rx: Receiver<Capture>,
    cancelled: Arc<AtomicBool>,
    started: Instant,
}

impl Eyedrop {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&cancelled);
        let started = Instant::now();
        // A failed spawn disconnects the channel, handled by poll().
        let _ = thread::Builder::new().name("eyedrop".into()).spawn(move || {
            let result = capture(&stop, started);
            if !stop.load(Ordering::Relaxed) {
                let _ = tx.send(result);
            }
        });
        Self { rx, cancelled, started }
    }

    /// Returns a result once. No waiting or camera operations on the UI thread.
    pub fn poll(&mut self) -> Option<Capture> {
        if self.cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let result = match self.rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => Err(UNAVAILABLE),
            Err(TryRecvError::Empty) if self.started.elapsed() >= TIMEOUT => Err(TIMED_OUT),
            Err(TryRecvError::Empty) => return None,
        };
        self.cancelled.store(true, Ordering::Relaxed);
        Some(result)
    }
}

impl Drop for Eyedrop {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picking_uses_photo_coordinates_and_ignores_alpha() {
        let photo = Photo {
            width: 2,
            height: 2,
            pixels: vec![0xff00_0000, 0xff00_0001, 0xff98_4321, 0xffff_ffff],
        };
        assert_eq!(photo.pick(0, 1), Some(Rgb { r: 0x98, g: 0x43, b: 0x21 }));
        assert_eq!(photo.pick(2, 0), None);
        assert_eq!(photo.pick(0, 2), None);
        assert_eq!(photo.pick(usize::MAX, 1), None);
    }

    #[test]
    fn develop_only_accepts_complete_supported_frames() {
        let mut frame = camera::Frame {
            info: camera::Info { width: 2, height: 2, stride: 2, format: camera::RAW8, ..Default::default() },
            data: &[255, 16, 16, 16],
        };
        let image = develop(&frame).unwrap();
        assert_eq!((image.width, image.height), (640, 640));
        assert_eq!(image.pick(0, 0), Some(Rgb { r: 255, g: 0, b: 0 }));
        frame.data = &[1, 2, 3];
        assert!(develop(&frame).is_err());
        frame.info.format = 0;
        assert!(develop(&frame).is_err());
    }
}
