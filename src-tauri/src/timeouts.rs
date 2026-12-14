use crate::{
    models::{ConditionKind, Snapshot},
    rules,
    runtime::AppRuntime,
    store, tray,
};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const DISPLAY: Duration = Duration::from_secs(10);
const REPEAT: Duration = Duration::from_secs(60);
const MAX_LINE: usize = 8192;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Notice {
    domain: String,
    ruleset_id: String,
    #[serde(skip)]
    label: String,
    #[serde(skip)]
    generation: u64,
}

#[tauri::command]
pub async fn set_timeout_notifications(
    runtime: State<'_, Arc<AppRuntime>>,
    enabled: bool,
) -> Result<Snapshot, String> {
    let _gate = runtime.apply_gate.lock().await;
    let mut candidate = runtime.state.lock().clone();
    candidate.timeout_notifications = enabled;
    store::save_state(&runtime.paths, &candidate).map_err(|e| e.to_string())?;
    *runtime.state.lock() = candidate;
    if !enabled {
        dismiss(&runtime, None);
    }
    runtime.emit_snapshot();
    Ok(runtime.snapshot())
}

fn dismiss(runtime: &AppRuntime, label: Option<&str>) -> Option<Notice> {
    let notice = runtime
        .timeout_notice
        .lock()
        .take_if(|notice| label.is_none_or(|id| id == notice.label))?;
    if let Some(window) = runtime.app.get_webview_window(&notice.label) {
        let _ = window.destroy();
    }
    Some(notice)
}

#[tauri::command]
pub async fn finish_timeout_notice(
    runtime: State<'_, Arc<AppRuntime>>,
    window: WebviewWindow,
    add: bool,
) -> Result<(), String> {
    let Some(notice) = dismiss(&runtime, Some(window.label())) else {
        return Ok(());
    };
    if add
        && runtime
            .timeout_context()
            .is_some_and(|(generation, _, id)| {
                generation == notice.generation && id == notice.ruleset_id
            })
    {
        tray::show_window(&runtime.app);
        let _ = runtime.app.emit_to("main", "add-timeout-domain", notice);
    }
    Ok(())
}

// The live controller sends newline-delimited JSON. Only trust the destination
// between the routing decision and "error:", never a hostname from the error.
fn timeout_domain(line: &[u8]) -> Option<String> {
    let event: serde_json::Value = serde_json::from_slice(line).ok()?;
    let payload = event.get("payload")?.as_str()?;
    let dial = payload
        .strip_prefix("[TCP] dial ")
        .or_else(|| payload.strip_prefix("[UDP] dial "))?;
    let (target, rest) = dial.split_once(" (match ")?;
    if target != "DIRECT" && !target.starts_with("CF-") {
        return None;
    }
    let rest = rest
        .strip_prefix("Match/) ")
        .or_else(|| rest.strip_prefix("Network/udp) "))?;
    let (_, destination) = rest.split_once(" --> ")?;
    let (address, error) = destination.split_once(" error: ")?;
    let error = error.to_ascii_lowercase();
    if !error.contains("timed out")
        && !error.contains("deadline exceeded")
        && !error
            .split_whitespace()
            .any(|word| word.trim_matches([',', ';', ':', ')']) == "timeout")
    {
        return None;
    }
    let (host, port) = address.rsplit_once(':')?;
    if port.parse::<u16>().ok()? == 0 || host.trim() != host || host.starts_with('.') {
        return None;
    }
    let domain = rules::validate_condition_value(ConditionKind::Domain, host).ok()?;
    if !domain.contains('.')
        || domain.contains('_')
        || domain.parse::<std::net::IpAddr>().is_ok()
        || !domain
            .rsplit('.')
            .next()?
            .bytes()
            .any(|byte| byte.is_ascii_alphabetic())
    {
        return None;
    }
    Some(domain)
}

fn show(
    runtime: &Arc<AppRuntime>,
    generation: u64,
    ruleset_id: &str,
    domain: String,
) -> tauri::Result<()> {
    let label = rules::generate_id("timeout");
    let monitor = runtime.app.primary_monitor()?;
    let mut builder =
        WebviewWindowBuilder::new(&runtime.app, &label, WebviewUrl::App("index.html".into()))
            .title("Clashfork")
            .inner_size(360., 126.)
            .resizable(false)
            .decorations(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .focused(false)
            .initialization_script(format!(
                "window.__CLASHFORK_TIMEOUT__ = {};",
                serde_json::Value::String(domain.clone())
            ));
    if let Some(monitor) = monitor {
        let scale = monitor.scale_factor();
        let work = monitor.work_area();
        let origin = work.position.to_logical::<f64>(scale);
        let size = work.size.to_logical::<f64>(scale);
        builder = builder.position(origin.x + size.width - 376., origin.y + size.height - 142.);
    }
    builder.build()?;
    *runtime.timeout_notice.lock() = Some(Notice {
        domain,
        ruleset_id: ruleset_id.to_owned(),
        label: label.clone(),
        generation,
    });
    let runtime = runtime.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(DISPLAY).await;
        dismiss(&runtime, Some(&label));
    });
    Ok(())
}

pub(crate) async fn watch(runtime: Arc<AppRuntime>) {
    let mut recent = HashMap::<String, Instant>::new();
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let Some((generation, controller, ruleset_id)) = runtime.timeout_context() else {
            continue;
        };
        let Ok(mut response) = controller.warning_stream().await else {
            continue;
        };
        let mut line = Vec::new();
        let mut tick = tokio::time::interval(Duration::from_millis(500));
        'stream: loop {
            let chunk = tokio::select! {
                value = response.chunk() => match value {
                    Ok(Some(bytes)) => Some(bytes),
                    _ => break,
                },
                _ = tick.tick() => None,
            };
            if !runtime
                .timeout_context()
                .is_some_and(|(current, _, id)| current == generation && id == ruleset_id)
            {
                dismiss(&runtime, None);
                break;
            }
            let Some(chunk) = chunk else { continue };
            for byte in chunk {
                if byte != b'\n' {
                    if line.len() >= MAX_LINE {
                        break 'stream;
                    }
                    line.push(byte);
                    continue;
                }
                let domain = timeout_domain(&line);
                line.clear();
                let Some(domain) = domain else { continue };
                recent.retain(|_, sent| sent.elapsed() < REPEAT);
                if recent.contains_key(&domain)
                    || recent.len() >= 32
                    || runtime.timeout_notice.lock().is_some()
                {
                    continue;
                }
                if show(&runtime, generation, &ruleset_id, domain.clone()).is_ok() {
                    recent.insert(domain, Instant::now());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(payload: &str) -> Option<String> {
        timeout_domain(
            &serde_json::to_vec(&serde_json::json!({"type": "warning", "payload": payload}))
                .unwrap(),
        )
    }

    #[test]
    fn only_catch_all_dial_timeouts_with_a_domain_are_actionable() {
        let line = "[TCP] dial DIRECT (match Match/) 127.0.0.1:8100 --> Fixture.TEST:443 error: dial tcp 192.0.2.1:443: i/o timeout";
        assert_eq!(parse(line).as_deref(), Some("fixture.test"));
        assert_eq!(parse("[UDP] dial CF-001 (match Network/udp) local --> site.test:443 error: context deadline exceeded").as_deref(), Some("site.test"));
        for other in [
            "DomainSuffix/test",
            "ProcessName/app.exe",
            "IPCIDR/192.0.2.0/24",
            "Domain/fixture.test",
        ] {
            assert!(parse(&line.replace("Match/", other)).is_none());
        }
        for host in [
            "192.0.2.3",
            "[::1]",
            "https://example.test",
            "a@site.test",
            "localhost",
            "site.test/path",
        ] {
            assert!(parse(&line.replace("Fixture.TEST", host)).is_none());
        }
        assert!(parse(&line.replace("i/o timeout", "connection refused")).is_none());
        assert!(parse(&line.replace("i/o timeout", "lookup timeout.test: no such host")).is_none());
        assert!(parse(&line.replace("DIRECT", "GLOBAL")).is_none());
        assert!(timeout_domain(b"unstructured").is_none());
    }
}
