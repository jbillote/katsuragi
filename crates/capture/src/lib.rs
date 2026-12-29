mod exp_font;
mod hud;
mod level_font;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::SystemTime;

use scap::Target;
use scap::capturer::{Capturer, Options};
use scap::frame::{Frame, FrameType};

/// A window that can be captured.
#[derive(Debug, Clone)]
pub struct CaptureWindow {
    pub id: u32,
    pub title: String,
    /// The scap target to hand to a capturer.
    target: Target,
}

impl CaptureWindow {
    pub fn target(&self) -> &Target {
        &self.target
    }
}

/// Returns the windows that can be captured, unless they have no title.
/// Displays are not returned.
pub fn get_capture_targets() -> Vec<CaptureWindow> {
    scap::get_all_targets()
        .into_iter()
        .filter_map(|target| match &target {
            Target::Window(w) if !w.title.trim().is_empty() => Some(CaptureWindow {
                id: w.id,
                title: w.title.clone(),
                target,
            }),
            _ => None,
        })
        .collect()
}

/// One captured frame, represented as BGRA pixels.
pub struct PreviewFrame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Live capture of one window that keeps only the most recent frame.
///
/// scap's capturer can't move between threads, so it lives on a thread of its
/// own. Dropping the preview asks that thread to stop. The thread only sees the
/// request when the next frame arrives, or when the captured window closes,
/// because scap has no way to wait for a frame with a timeout.
pub struct WindowPreview {
    latest: Arc<Mutex<Option<PreviewFrame>>>,
    stop: Arc<AtomicBool>,
}

impl WindowPreview {
    pub fn start(window: &CaptureWindow, fps: u32) -> Self {
        let latest = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let id = window.id;

        thread::spawn({
            let latest = latest.clone();
            let stop = stop.clone();
            move || run_capture(id, fps, &latest, &stop)
        });

        Self { latest, stop }
    }

    /// Takes the newest frame captured since the last call, if there is one.
    pub fn take_frame(&self) -> Option<PreviewFrame> {
        self.latest.lock().ok()?.take()
    }
}

impl Drop for WindowPreview {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn run_capture(id: u32, fps: u32, latest: &Mutex<Option<PreviewFrame>>, stop: &AtomicBool) {
    // scap's targets hold raw window handles and can't be sent to this thread,
    // so look the window up again here.
    let Some(target) = scap::get_all_targets()
        .into_iter()
        .find(|target| matches!(target, Target::Window(w) if w.id == id))
    else {
        eprintln!("window {id} is no longer available to capture");
        return;
    };

    let mut capturer = match Capturer::build(Options {
        fps,
        target: Some(target),
        show_cursor: false,
        output_type: FrameType::BGRAFrame,
        ..Default::default()
    }) {
        Ok(capturer) => capturer,
        Err(err) => {
            eprintln!("Failed to start window capture: {err}");
            return;
        }
    };

    capturer.start_capture();
    while !stop.load(Ordering::Relaxed) {
        // Errors once the capture ends, for example when the window closes.
        let Ok(frame) = capturer.get_next_frame() else {
            break;
        };
        if let Frame::BGRA(frame) = frame {
            if let Ok(mut latest) = latest.lock() {
                *latest = Some(PreviewFrame {
                    width: frame.width as u32,
                    height: frame.height as u32,
                    bgra: frame.data,
                });
            }
        }
    }
    capturer.stop_capture();
}

/// A single EXP reading at `timestamp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpReading {
    /// When the frame was read.
    pub timestamp: SystemTime,
    pub level: u32,
    /// EXP gained so far within the current level.
    pub exp: u64,
}

/// Reads the character's level and EXP from the status bar in a frame of the
/// MapleStory window.
///
/// Returns `None` if the status bar is hidden, covered, or scaled, or if a digit
/// can't be read with confidence.
pub fn read_exp(frame: &PreviewFrame) -> Option<ExpReading> {
    let timestamp = SystemTime::now();
    let (level, exp) = hud::read_level_and_exp(frame)?;
    Some(ExpReading {
        timestamp,
        level,
        exp,
    })
}
