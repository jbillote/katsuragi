use std::time::Duration;

use gpui_kit::component::Disableable;
use gpui_kit::component::accordion::Accordion;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use katsuragi_capture::{CaptureWindow, WindowPreview, read_exp};

use crate::live_preview::LivePreview;
use crate::timer::{Timer, TimerState};
use crate::window_select::open_window_select;

const EXP_READS_PER_SECOND: u32 = 1;

pub struct TimerView {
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

impl TimerView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let timer = cx.new(|_| Timer::new());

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

    pub fn set_selected_window(&mut self, window: CaptureWindow, cx: &mut Context<Self>) {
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
        let target = self.selected_window.as_ref().filter(|_| self.preview_open);
        self.preview
            .update(cx, |preview, cx| preview.set_window(target, cx));
    }
}

impl Render for TimerView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let timer = self.timer.read(cx);
        let state = timer.state();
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
                                    let starting = timer.state() == TimerState::Stopped;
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
                                    match timer.state() {
                                        TimerState::Running => timer.pause(),
                                        TimerState::Paused => timer.resume(),
                                        TimerState::Stopped => {}
                                    }
                                    cx.notify();
                                    timer.state() == TimerState::Running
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
                                view.update(cx, |this, cx| {
                                    this.set_preview_open(!open.is_empty(), cx)
                                });
                            }),
                    ),
                )
            })
    }
}
