use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Disableable};
use gpui_kit::*;

use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState};
use katsuragi_capture::{CaptureWindow, PreviewFrame, WindowPreview, get_capture_targets};

struct TimerView {
    timer: Entity<Timer>,
    /// Redraws the view once a second while the timer runs. Dropping it cancels it.
    ticker: Option<Task<()>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TimerState {
    Stopped,
    Running,
    Paused,
}

struct Timer {
    state: TimerState,
    /// Time accumulated from previous running segments (before the last pause).
    accumulated: Duration,
    /// When the current running segment began. Only meaningful while `Running`.
    resumed_at: Instant,
}

impl Timer {
    fn elapsed(&self) -> Duration {
        match self.state {
            TimerState::Running => self.accumulated + self.resumed_at.elapsed(),
            TimerState::Paused | TimerState::Stopped => self.accumulated,
        }
    }

    fn start(&mut self) {
        self.accumulated = Duration::ZERO;
        self.resumed_at = Instant::now();
        self.state = TimerState::Running;
    }

    fn stop(&mut self) {
        self.accumulated = self.elapsed();
        self.state = TimerState::Stopped;
    }

    fn pause(&mut self) {
        if self.state == TimerState::Running {
            self.accumulated = self.elapsed();
            self.state = TimerState::Paused;
        }
    }

    fn resume(&mut self) {
        if self.state == TimerState::Paused {
            self.resumed_at = Instant::now();
            self.state = TimerState::Running;
        }
    }
}

impl TimerView {
    fn new(cx: &mut Context<Self>) -> Self {
        let timer = cx.new(|_| Timer {
            state: TimerState::Stopped,
            accumulated: Duration::ZERO,
            resumed_at: Instant::now(),
        });

        Self {
            timer,
            ticker: None,
        }
    }

    fn start_ticker(&mut self, cx: &mut Context<Self>) {
        self.ticker = Some(cx.spawn(async move |this, cx| {
            loop {
                // Redraw, then sleep until the displayed seconds value next changes.
                let Ok(elapsed) = this.update(cx, |this, cx| {
                    cx.notify();
                    this.timer.read(cx).elapsed()
                }) else {
                    break;
                };
                let until_next_second =
                    Duration::from_secs(1) - Duration::from_nanos(elapsed.subsec_nanos() as u64);
                cx.background_executor().timer(until_next_second).await;
            }
        }));
    }

    fn stop_ticker(&mut self) {
        self.ticker = None;
    }
}

impl Render for TimerView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let timer = self.timer.read(cx);
        let state = timer.state;
        let elapsed = timer.elapsed().as_secs();

        div()
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .child(
                Button::new("window-select")
                    .primary()
                    .label("Select Window")
                    .on_click(cx.listener(|_, _, _, cx| {
                        open_window_select(cx);
                    })),
            )
            .child(format!(
                "{:02}:{:02}:{:02}",
                elapsed / 3600,
                (elapsed / 60) % 60,
                elapsed % 60
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("start-stop")
                            .primary()
                            .label(if state == TimerState::Stopped {
                                "Start"
                            } else {
                                "Stop"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                let starting = this.timer.update(cx, |timer, cx| {
                                    let starting = timer.state == TimerState::Stopped;
                                    if starting {
                                        timer.start();
                                    } else {
                                        timer.stop();
                                    }
                                    cx.notify();
                                    starting
                                });
                                if starting {
                                    this.start_ticker(cx);
                                } else {
                                    this.stop_ticker();
                                }
                            })),
                    )
                    .child(
                        Button::new("pause")
                            .primary()
                            .label(if state == TimerState::Paused {
                                "Resume"
                            } else {
                                "Pause"
                            })
                            .disabled(state == TimerState::Stopped)
                            .on_click(cx.listener(|this, _, _, cx| {
                                let running = this.timer.update(cx, |timer, cx| {
                                    match timer.state {
                                        TimerState::Running => timer.pause(),
                                        TimerState::Paused => timer.resume(),
                                        TimerState::Stopped => {}
                                    }
                                    cx.notify();
                                    timer.state == TimerState::Running
                                });
                                if running {
                                    this.start_ticker(cx);
                                } else {
                                    this.stop_ticker();
                                }
                            })),
                    ),
            )
    }
}

/// Window select dropdown row
#[derive(Clone)]
struct CaptureTargetItem {
    /// The window's scap target ID.
    id: u32,
    title: SharedString,
}

impl From<katsuragi_capture::CaptureWindow> for CaptureTargetItem {
    fn from(window: katsuragi_capture::CaptureWindow) -> Self {
        Self {
            id: window.id,
            title: window.title.into(),
        }
    }
}

impl SelectItem for CaptureTargetItem {
    type Value = u32;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &u32 {
        &self.id
    }
}

const PREVIEW_FPS: u32 = 10;

type TargetSelect = SelectState<SearchableVec<CaptureTargetItem>>;

struct WindowSelectView {
    windows: Vec<CaptureWindow>,
    targets: Entity<TargetSelect>,
    _targets_subscription: Subscription,
    /// Capture of the selected window. Replacing or dropping it stops the old capture.
    preview: Option<WindowPreview>,
    /// Copies frames from `preview` into `frame`. Dropping it cancels it.
    preview_poller: Option<Task<()>>,
    /// The frame currently on screen.
    frame: Option<Arc<RenderImage>>,
}

impl WindowSelectView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let windows = get_capture_targets();
        let items = windows
            .iter()
            .cloned()
            .map(CaptureTargetItem::from)
            .collect::<Vec<_>>();

        let targets = cx.new(|cx| {
            SelectState::new(SearchableVec::new(items), None, window, cx).searchable(true)
        });
        let _targets_subscription = cx.subscribe_in(
            &targets,
            window,
            |this, _, event: &SelectEvent<SearchableVec<CaptureTargetItem>>, window, cx| {
                let SelectEvent::Confirm(id) = event;
                this.show_preview(*id, window, cx);
            },
        );

        Self {
            windows,
            targets,
            _targets_subscription,
            preview: None,
            preview_poller: None,
            frame: None,
        }
    }

    /// Starts previewing the window with this ID, or clears the preview for `None`.
    fn show_preview(&mut self, id: Option<u32>, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_poller = None;
        self.preview = id
            .and_then(|id| self.windows.iter().find(|w| w.id == id))
            .map(|w| WindowPreview::start(w, PREVIEW_FPS));
        self.set_frame(None, window, cx);

        if self.preview.is_some() {
            self.preview_poller = Some(cx.spawn_in(window, async move |this, cx| {
                let interval = Duration::from_secs(1) / PREVIEW_FPS;
                loop {
                    cx.background_executor().timer(interval).await;
                    let updated = this.update_in(cx, |this, window, cx| {
                        let Some(frame) = this.preview.as_ref().and_then(WindowPreview::take_frame)
                        else {
                            return;
                        };
                        let image = frame_to_image(frame);
                        if image.is_some() {
                            this.set_frame(image, window, cx);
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
    fn set_frame(
        &mut self,
        frame: Option<Arc<RenderImage>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(old) = std::mem::replace(&mut self.frame, frame) {
            if let Err(err) = window.drop_image(old) {
                eprintln!("failed to free preview frame: {err}");
            }
        }
        cx.notify();
    }
}

/// Wraps a captured BGRA frame for gpui, which expects BGRA pixels.
fn frame_to_image(frame: PreviewFrame) -> Option<Arc<RenderImage>> {
    let buffer = image::RgbaImage::from_raw(frame.width, frame.height, frame.bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

impl Render for WindowSelectView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_selection = self.targets.read(cx).selected_value().is_some();
        let theme = cx.theme();
        let preview: AnyElement = match (&self.frame, &self.preview) {
            (Some(frame), _) => img(frame.clone())
                .size_full()
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            (None, Some(_)) => "Waiting for the window…".into_any_element(),
            (None, None) => "Select a window to preview it".into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .p_4()
            .gap_4()
            .child(
                div().w_full().child(
                    Select::new(&self.targets)
                        .id("capture-target")
                        .placeholder("Select a window")
                        .w_full(),
                ),
            )
            .child(
                div()
                    .id("window-preview")
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .p_2()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(theme.border)
                    .rounded(theme.radius)
                    .bg(theme.muted)
                    .text_color(theme.muted_foreground)
                    .child(preview),
            )
            .child(
                div().flex().justify_center().child(
                    Button::new("confirm-window")
                        .primary()
                        .label("Confirm")
                        .disabled(!has_selection),
                ),
            )
    }
}

fn open_window_select(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(640.), px(560.)), cx);

    open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        },
        cx,
        |window, cx| {
            window.set_window_title("Select Window");
            cx.new(|cx| WindowSelectView::new(window, cx))
        },
    )
    .detach_and_log_err(cx);
}

fn main() {
    application().with_assets(assets::Assets).run(|cx| {
        init(cx);

        let bounds = Bounds::centered(None, size(px(1024.), px(768.)), cx);

        open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            |window, cx| {
                window.set_window_title("Katsuragi");
                cx.new(TimerView::new)
            },
        )
        .detach_and_log_err(cx);
    })
}
