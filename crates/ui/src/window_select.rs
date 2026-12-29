use gpui_kit::component::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::*;
use katsuragi_capture::{CaptureWindow, get_capture_targets};

use crate::live_preview::LivePreview;
use crate::timer_view::TimerView;

/// Window select dropdown row
#[derive(Clone)]
struct CaptureTargetItem {
    /// The window's scap target ID.
    id: u32,
    title: SharedString,
}

impl From<CaptureWindow> for CaptureTargetItem {
    fn from(window: CaptureWindow) -> Self {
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

pub fn open_window_select(main_view: WeakEntity<TimerView>, cx: &mut App) {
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
