use scap::Target;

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
