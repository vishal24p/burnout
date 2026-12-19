use std::collections::HashSet;
use tauri::{AppHandle, Runtime};
use tauri_plugin_notification::NotificationExt;

#[derive(Default)]
pub struct PendingNotifications {
    seen: HashSet<String>,
}

impl PendingNotifications {
    pub fn pending(&mut self, enabled: bool, pending: &[String]) -> Vec<String> {
        if !enabled {
            self.seen.clear();
            return Vec::new();
        }
        let current: HashSet<_> = pending.iter().cloned().collect();
        self.seen.retain(|path| current.contains(path));
        current.difference(&self.seen).cloned().collect()
    }

    pub fn delivered(&mut self, pending: Vec<String>) {
        self.seen.extend(pending);
    }
}

pub fn notify<R: Runtime>(app: &AppHandle<R>, count: usize) -> tauri_plugin_notification::Result<()> {
    if count == 0 { return Ok(()); }
    let body = if count == 1 {
        "A project needs monitoring approval.".to_owned()
    } else {
        format!("{count} projects need monitoring approval.")
    };
    app.notification().builder().title("Burnout").body(body).show()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_new_pending_projects_notify() {
        let mut tracker = PendingNotifications::default();
        let first = tracker.pending(true, &["a".into()]);
        assert_eq!(first.len(), 1);
        assert_eq!(tracker.pending(true, &["a".into()]).len(), 1); // failed delivery retries
        tracker.delivered(first);
        assert_eq!(tracker.pending(true, &["a".into()]).len(), 0);
        assert_eq!(tracker.pending(true, &["a".into(), "b".into()]).len(), 1);
        assert_eq!(tracker.pending(false, &["c".into()]).len(), 0);
        assert_eq!(tracker.pending(true, &["c".into()]).len(), 1);
    }
}
