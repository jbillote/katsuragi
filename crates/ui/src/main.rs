use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::accordion::Accordion;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Disableable};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState};
use katsuragi_capture::{
    CaptureWindow, PreviewFrame, WindowPreview, get_capture_targets, read_exp,
};

struct TimerView {
    timer: Entity<Timer>,
    /// Redraws the view once a second while the timer runs. Dropping it cancels it.
    ticker: Option<Task<()>>,
    /// Current window being read.
    selected_window: Option<CaptureWindow>,
    /// Reads EXP from the selected window. Dropping it cancels it.
    exp_reader: Option<Task<()>>,
    preview: Entity<LivePreview>,
    /// Whether the preview section is expanded. While collapsed, the preview captures nothing.
    preview_open: bool,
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
            selected_window: None,
            exp_reader: None,
            preview: cx.new(|_| LivePreview::new()),
            preview_open: true,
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

    fn set_selected_window(&mut self, window: CaptureWindow, cx: &mut Context<Self>) {
        self.start_exp_reader(&window, cx);
        self.selected_window = Some(window);
        self.sync_preview(cx);
        cx.notify();
    }

    /// Reads the level and EXP from `window` once a second.
    /// For now, prints any changes to the console.
    fn start_exp_reader(&mut self, window: &CaptureWindow, cx: &mut Context<Self>) {
        let capture = WindowPreview::start(window, EXP_READS_PER_SECOND);
        let executor = cx.background_executor().clone();
        self.exp_reader = Some(cx.background_spawn(async move {
            let interval = Duration::from_secs(1) / EXP_READS_PER_SECOND;
            let mut last = None;
            loop {
                executor.timer(interval).await;
                let Some(frame) = capture.take_frame() else {
                    continue;
                };
                let reading = read_exp(&frame);
                let progress = reading.map(|reading| (reading.level, reading.exp));
                if last == Some(progress) {
                    continue;
                }
                last = Some(progress);
                match reading {
                    Some(reading) => println!("{reading:?}"),
                    None => println!("Couldn't read level and EXP from the window"),
                }
            }
        }));
    }

    fn set_preview_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.preview_open = open;
        self.sync_preview(cx);
        cx.notify();
    }

    /// Captures the selected window only while the preview section is expanded.
    fn sync_preview(&mut self, cx: &mut Context<Self>) {
        let target = self
            .selected_window
            .as_ref()
            .filter(|_| self.preview_open);
        self.preview
            .update(cx, |preview, cx| preview.set_window(target, cx));
    }
}

impl Render for TimerView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let timer = self.timer.read(cx);
        let state = timer.state;
        let elapsed = timer.elapsed().as_secs();
        let view = cx.entity();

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
                        open_window_select(cx.weak_entity(), cx);
                    })),
            )
            .child(match &self.selected_window {
                Some(window) => format!("Window: {}", window.title),
                None => "No window selected".to_string(),
            })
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
            .when(self.selected_window.is_some(), |this| {
                this.child(
                    div().w(px(640.)).child(
                        Accordion::new("preview-section")
                            .item(|item| {
                                item.open(self.preview_open)
                                    .title("Preview")
                                    .child(div().h(px(360.)).child(self.preview.clone()))
                            })
                            .on_toggle_click(move |open, _, cx| {
                                view.update(cx, |this, cx| this.set_preview_open(!open.is_empty(), cx));
                            }),
                    ),
                )
            })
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
const EXP_READS_PER_SECOND: u32 = 1;

/// A live, scaled-to-fit view of one window's capture.
struct LivePreview {
    /// Capture of the shown window. Replacing or dropping it stops the old capture.
    capture: Option<WindowPreview>,
    /// Copies frames from `capture` into `frame`. Dropping it cancels it.
    poller: Option<Task<()>>,
    /// The frame currently on screen.
    frame: Option<Arc<RenderImage>>,
}

impl LivePreview {
    fn new() -> Self {
        Self {
            capture: None,
            poller: None,
            frame: None,
        }
    }

    /// Starts previewing `target`, or stops previewing for `None`.
    fn set_window(&mut self, target: Option<&CaptureWindow>, cx: &mut Context<Self>) {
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

type TargetSelect = SelectState<SearchableVec<CaptureTargetItem>>;

struct WindowSelectView {
    /// The main window's view, which receives the confirmed window.
    main_view: WeakEntity<TimerView>,
    windows: Vec<CaptureWindow>,
    targets: Entity<TargetSelect>,
    _targets_subscription: Subscription,
    preview: Entity<LivePreview>,
}

impl WindowSelectView {
    fn new(main_view: WeakEntity<TimerView>, window: &mut Window, cx: &mut Context<Self>) -> Self {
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
            |this, _, event: &SelectEvent<SearchableVec<CaptureTargetItem>>, _, cx| {
                let SelectEvent::Confirm(id) = event;
                let target = id.and_then(|id| this.windows.iter().find(|w| w.id == id));
                this.preview
                    .update(cx, |preview, cx| preview.set_window(target, cx));
                cx.notify();
            },
        );

        Self {
            main_view,
            windows,
            targets,
            _targets_subscription,
            preview: cx.new(|_| LivePreview::new()),
        }
    }

    /// Hands the selected window to the main window and closes this one.
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.targets.read(cx).selected_value().copied() else {
            return;
        };
        let Some(selected) = self.windows.iter().find(|w| w.id == id).cloned() else {
            return;
        };
        // Fails only if the main window is gone, and then there is nothing to update.
        let _ = self.main_view.update(cx, |main_view, cx| {
            main_view.set_selected_window(selected, cx);
        });
        window.remove_window();
    }
}

impl Render for WindowSelectView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_selection = self.targets.read(cx).selected_value().is_some();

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
                    .child(self.preview.clone()),
            )
            .child(
                div().flex().justify_center().child(
                    Button::new("confirm-window")
                        .primary()
                        .label("Confirm")
                        .disabled(!has_selection)
                        .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
                ),
            )
    }
}

fn open_window_select(main_view: WeakEntity<TimerView>, cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(640.), px(560.)), cx);

    open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        },
        cx,
        |window, cx| {
            window.set_window_title("Select Window");
            cx.new(|cx| WindowSelectView::new(main_view, window, cx))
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
