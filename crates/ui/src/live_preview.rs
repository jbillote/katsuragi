use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::ActiveTheme;
use gpui_kit::*;
use katsuragi_capture::{CaptureWindow, PreviewFrame, WindowPreview};

const PREVIEW_FPS: u32 = 10;

/// A live, scaled-to-fit view of one window's capture.
pub struct LivePreview {
    /// Capture of the shown window. Replacing or dropping it stops the old capture.
    capture: Option<WindowPreview>,
    /// Copies frames from `capture` into `frame`. Dropping it cancels it.
    poller: Option<Task<()>>,
    /// The frame currently on screen.
    frame: Option<Arc<RenderImage>>,
}

impl LivePreview {
    pub fn new() -> Self {
        Self {
            capture: None,
            poller: None,
            frame: None,
        }
    }

    /// Starts previewing `target`, or stops previewing for `None`.
    pub fn set_window(&mut self, target: Option<&CaptureWindow>, cx: &mut Context<Self>) {
        self.poller = None;
        self.capture = target.map(|w| WindowPreview::start(w, PREVIEW_FPS));
        self.set_frame(None, cx);

        if self.capture.is_some() {
            self.poller = Some(cx.spawn(async move |this, cx| {
                let interval = Duration::from_secs(1) / PREVIEW_FPS;
                loop {
                    cx.background_executor().timer(interval).await;
                    let updated = this.update(cx, |this, cx| {
                        let image = this
                            .capture
                            .as_ref()
                            .and_then(WindowPreview::take_frame)
                            .and_then(frame_to_image);
                        if image.is_some() {
                            this.set_frame(image, cx);
                        }
                    });
                    if updated.is_err() {
                        break;
                    }
                }
            }));
        }
    }

    /// Replaces the frame on screen, freeing the old one's GPU texture.
    fn set_frame(&mut self, frame: Option<Arc<RenderImage>>, cx: &mut Context<Self>) {
        if let Some(old) = std::mem::replace(&mut self.frame, frame) {
            cx.drop_image(old, None);
        }
        cx.notify();
    }
}

impl Render for LivePreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let content: AnyElement = match (&self.frame, &self.capture) {
            (Some(frame), _) => img(frame.clone())
                .size_full()
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            (None, Some(_)) => "Waiting for the window…".into_any_element(),
            (None, None) => "Select a window to preview it".into_any_element(),
        };

        div()
            .flex()
            .size_full()
            .p_2()
            .items_center()
            .justify_center()
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius)
            .bg(theme.muted)
            .text_color(theme.muted_foreground)
            .child(content)
    }
}

/// Wraps a captured BGRA frame for gpui, which expects BGRA pixels.
fn frame_to_image(frame: PreviewFrame) -> Option<Arc<RenderImage>> {
    let buffer = image::RgbaImage::from_raw(frame.width, frame.height, frame.bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}
