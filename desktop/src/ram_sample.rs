use std::collections::BTreeSet;

#[derive(Debug, PartialEq, Eq)]
pub struct Sample {
    pub app_bytes: Option<u64>,
    pub webview_bytes: Option<u64>,
    pub complete: bool,
}

pub fn summarize(
    app: u32,
    webviews: Option<Vec<u32>>,
    mut read: impl FnMut(u32) -> Option<u64>,
) -> Sample {
    let app_bytes = read(app);
    let mut complete = app_bytes.is_some();
    let mut webview_bytes = None;
    if let Some(ids) = webviews {
        let ids: BTreeSet<_> = ids.into_iter().filter(|id| *id > 0 && *id != app).collect();
        // An active Windows WebView must have at least its own browser process.
        complete &= !ids.is_empty();
        for id in ids {
            if let Some(bytes) = read(id) {
                webview_bytes = Some(webview_bytes.unwrap_or(0u64).saturating_add(bytes));
            } else {
                complete = false;
            }
        }
    } else {
        complete = false;
    }
    Sample {
        app_bytes,
        webview_bytes,
        complete,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deduplicates_pids_and_does_not_guess_missing_readings() {
        let read = |pid| match pid {
            10 => Some(24),
            20 => Some(42),
            30 => Some(76),
            40 => Some(65),
            _ => None,
        };
        assert_eq!(
            summarize(10, Some(vec![10, 20, 30, 30]), read),
            Sample {
                app_bytes: Some(24),
                webview_bytes: Some(118),
                complete: true,
            }
        );
        assert_eq!(
            summarize(10, Some(vec![20, 99]), read),
            Sample {
                app_bytes: Some(24),
                webview_bytes: Some(42),
                complete: false,
            }
        );
        assert_eq!(
            summarize(10, Some(vec![20, 40]), read),
            Sample {
                app_bytes: Some(24),
                webview_bytes: Some(107),
                complete: true,
            }
        );
        assert_eq!(
            summarize(10, None, |_| None),
            Sample {
                app_bytes: None,
                webview_bytes: None,
                complete: false,
            }
        );
    }
}
