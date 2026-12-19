use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RamUsage {
    app_bytes: Option<u64>,
    webview_bytes: Option<u64>,
    complete: bool,
}

impl From<super::ram_sample::Sample> for RamUsage {
    fn from(sample: super::ram_sample::Sample) -> Self {
        Self {
            app_bytes: sample.app_bytes,
            webview_bytes: sample.webview_bytes,
            complete: sample.complete,
        }
    }
}

#[tauri::command]
pub async fn ram_usage(window: tauri::WebviewWindow) -> Result<RamUsage, String> {
    if window.label() != "main"
        || !window.is_visible().unwrap_or(false)
        || window.is_minimized().unwrap_or(true)
    {
        return Err("Memory sampling is paused while Burnout is hidden.".into());
    }

    #[cfg(windows)]
    {
        use std::sync::mpsc;
        use std::time::Duration;
        let (send, receive) = mpsc::sync_channel(1);
        // WebView2 COM calls stay on the webview's UI thread; only PIDs cross threads.
        window
            .with_webview(move |webview| {
                let _ = send.send(windows_metrics::webview_pids(webview.environment()));
            })
            .map_err(|_| "WebView2 is unavailable".to_string())?;
        tauri::async_runtime::spawn_blocking(move || {
            let pids = receive.recv_timeout(Duration::from_secs(2)).ok().flatten();
            super::ram_sample::summarize(
                std::process::id(),
                pids,
                windows_metrics::private_working_set,
            )
            .into()
        })
        .await
        .map_err(|_| "Memory sampling is unavailable".into())
    }

    #[cfg(not(windows))]
    {
        Err("Windows memory counters are unavailable on this platform".into())
    }
}

#[cfg(windows)]
mod windows_metrics {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Environment, ICoreWebView2Environment8,
    };
    use windows::{
        Win32::{
            Foundation::CloseHandle,
            System::{
                ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2},
                Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
            },
        },
        core::Interface,
    };

    pub fn webview_pids(environment: ICoreWebView2Environment) -> Option<Vec<u32>> {
        // SAFETY: caller runs on the owning COM thread; the generated bindings check HRESULTs.
        unsafe {
            let processes = environment
                .cast::<ICoreWebView2Environment8>()
                .ok()?
                .GetProcessInfos()
                .ok()?;
            let mut count = 0;
            processes.Count(&mut count).ok()?;
            (0..count)
                .map(|index| {
                    let mut id = 0;
                    processes
                        .GetValueAtIndex(index)
                        .ok()?
                        .ProcessId(&mut id)
                        .ok()?;
                    let pid = u32::try_from(id).ok()?;
                    (pid > 0).then_some(pid)
                })
                .collect()
        }
    }

    pub fn private_working_set(pid: u32) -> Option<u64> {
        let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let mut counters = PROCESS_MEMORY_COUNTERS_EX2 {
            cb: size,
            PrivateWorkingSetSize: usize::MAX,
            ..Default::default()
        };
        // SAFETY: the handle is opened for querying only and closed exactly once;
        // PSAPI accepts EX2 storage passed as its base pointer with the full size.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let ok = K32GetProcessMemoryInfo(
                process,
                (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(),
                size,
            );
            let _ = CloseHandle(process);
            (ok.as_bool() && counters.PrivateWorkingSetSize != usize::MAX)
                .then_some(counters.PrivateWorkingSetSize as u64)
        }
    }
}
