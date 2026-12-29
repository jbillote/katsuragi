mod live_preview;
mod timer;
mod timer_view;
mod window_select;

use gpui_kit::*;

use crate::timer_view::TimerView;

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
