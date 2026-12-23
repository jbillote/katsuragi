use std::time::{Duration, Instant};

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::Disableable;
use gpui_kit::*;

use gpui_kit::component::select::{Select, SelectItem, SelectState, SearchableVec};
use katsuragi_capture::get_capture_targets;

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

        Self { timer, ticker: None }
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
            .child(format!("{:02}:{:02}:{:02}", elapsed / 3600, (elapsed / 60) % 60, elapsed % 60))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("start-stop")
                            .primary()
                            .label(if state == TimerState::Stopped { "Start" } else { "Stop" })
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
                            .label(if state == TimerState::Paused { "Resume" } else { "Pause" })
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
        Self { id: window.id, title: window.title.into() }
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

struct WindowSelectView {
    targets: Entity<SelectState<SearchableVec<CaptureTargetItem>>>,
}

impl WindowSelectView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let items = get_capture_targets()
            .into_iter()
            .map(CaptureTargetItem::from)
            .collect::<Vec<_>>();

        let targets = cx.new(|cx| {
            SelectState::new(SearchableVec::new(items), None, window, cx).searchable(true)
        });

        Self { targets }
    }
}

impl Render for WindowSelectView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .p_4()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .child(
                        Select::new(&self.targets)
                            .id("capture-target")
                            .placeholder("Select a window")
                            .w_full(),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_center()
                    .child(Button::new("confirm-window").primary().label("Confirm")),
            )
    }
}

fn open_window_select(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(480.), px(360.)), cx);

    open_window(WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..Default::default()
    }, cx, |window, cx| {
        window.set_window_title("Select Window");
        cx.new(|cx| WindowSelectView::new(window, cx))
    })
    .detach_and_log_err(cx);
}

fn main() {
    application()
        .with_assets(assets::Assets)
        .run(|cx| { 
            init(cx);

            let bounds = Bounds::centered(None, size(px(1024.), px(768.)), cx);

            open_window(WindowOptions{
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            }, cx, |window,cx| {
                window.set_window_title("Katsuragi");
                cx.new(TimerView::new)
            })
            .detach_and_log_err(cx);
        })
}