mod cache;
use crate::{models::Snapshot, runtime::AppRuntime};
use anyhow::{Result, ensure};
use cache::*;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    sync::{Arc, atomic::Ordering},
    time::Duration,
};
use tauri::State;
use tauri_plugin_updater::{Update, Updater, UpdaterExt};

const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
const RETRY_INTERVAL: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Phase {
    Available,
    Downloading,
    DownloadFailed,
    Ready,
    Installing,
    InstallFailed,
    StopFailed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateView {
    version: String,
    phase: Phase,
}

pub(crate) struct PendingUpdate {
    package: Update,
    phase: Phase,
}

impl PendingUpdate {
    pub(crate) fn view(&self) -> UpdateView {
        UpdateView {
            version: self.package.version.clone(),
            phase: self.phase,
        }
    }
}

fn newer_stable(installed: &Version, offered: &Version) -> bool {
    offered.pre.is_empty() && offered.cmp_precedence(installed).is_gt()
}

fn updater(runtime: &AppRuntime) -> Result<Updater> {
    // Never let the macOS installer treat an unbundled development directory as an app.
    #[cfg(target_os = "macos")]
    ensure!(
        std::env::current_exe()?.parent()
            == Some(std::path::Path::new(
                "/Applications/Clashfork.app/Contents/MacOS"
            ))
    );
    Ok(runtime
        .app
        .updater_builder()
        .version_comparator(|installed, release| newer_stable(&installed, &release.version))
        .configure_client(|client| client.https_only(true))
        .timeout(Duration::from_secs(20))
        // Keep the tray and webview usable if Windows elevation is cancelled.
        .on_before_exit(|| {})
        .restart_after_install(true)
        .build()?)
}

pub(crate) async fn watch(runtime: Arc<AppRuntime>) {
    let Ok(updater) = updater(&runtime) else {
        return;
    };
    let root = runtime.paths.data_root.clone();
    let cached = restore(&root, &updater);
    if let Some((package, resume)) = cached {
        let phase = if resume {
            Phase::Ready
        } else {
            Phase::InstallFailed
        };
        *runtime.available_update.lock() = Some(PendingUpdate { package, phase });
        runtime.emit_snapshot();
        if resume {
            install(&runtime, true).await;
        }
    }
    while !runtime.quit_requested.load(Ordering::SeqCst) {
        let Ok(next) = updater.check().await else {
            tokio::time::sleep(RETRY_INTERVAL).await;
            continue;
        };
        let next = next.filter(allowed);
        let changed = {
            let mut current = runtime.available_update.lock();
            if current
                .as_ref()
                .is_none_or(|u| matches!(u.phase, Phase::Available | Phase::DownloadFailed))
                && current.as_ref().map(|u| &u.package.version) != next.as_ref().map(|u| &u.version)
            {
                *current = next.map(|package| PendingUpdate {
                    package,
                    phase: Phase::Available,
                });
                true
            } else {
                false
            }
        };
        if changed {
            runtime.emit_snapshot();
        }
        tokio::time::sleep(CHECK_INTERVAL).await;
    }
}

fn begin(runtime: &AppRuntime, phase: Phase) -> Option<Update> {
    let mut state = runtime.available_update.lock();
    let pending = state.as_mut()?;
    match (pending.phase, phase) {
        (Phase::Available | Phase::DownloadFailed, Phase::Downloading)
        | (Phase::Ready | Phase::InstallFailed | Phase::StopFailed, Phase::Installing) => {}
        _ => return None,
    }
    pending.phase = phase;
    let package = pending.package.clone();
    drop(state);
    runtime.emit_snapshot();
    Some(package)
}

fn finish(runtime: &AppRuntime, phase: Phase) {
    if let Some(update) = runtime.available_update.lock().as_mut() {
        update.phase = phase;
    }
    runtime.emit_snapshot();
}

async fn fetch(package: &Update) -> Result<Vec<u8>> {
    let mut response = reqwest::Client::builder()
        .user_agent("Clashfork")
        .https_only(true)
        .timeout(Duration::from_secs(600))
        .connect_timeout(Duration::from_secs(15))
        .build()?
        .get(package.download_url.clone())
        .send()
        .await?
        .error_for_status()?;
    ensure!(
        response
            .content_length()
            .is_none_or(|n| n <= MAX_PACKAGE as u64)
    );
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(bytes.len() + chunk.len() <= MAX_PACKAGE);
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

#[tauri::command]
pub async fn download_update(runtime: State<'_, Arc<AppRuntime>>) -> Result<Snapshot, String> {
    let package =
        begin(&runtime, Phase::Downloading).ok_or("Update unavailable or already started.")?;
    let result = async {
        let bytes = fetch(&package).await?;
        let root = runtime.paths.data_root.clone();
        tokio::task::spawn_blocking(move || stage(&root, &package, &bytes)).await?
    }
    .await;
    finish(
        &runtime,
        if result.is_ok() {
            Phase::Ready
        } else {
            Phase::DownloadFailed
        },
    );
    Ok(runtime.snapshot())
}

#[tauri::command]
pub async fn restart_for_update(runtime: State<'_, Arc<AppRuntime>>) -> Result<Snapshot, String> {
    install(&runtime, false).await;
    Ok(runtime.snapshot())
}

async fn install(runtime: &Arc<AppRuntime>, automatic: bool) {
    let _gate = runtime.apply_gate.lock().await;
    if runtime.quit_requested.load(Ordering::SeqCst) {
        return;
    }
    if automatic {
        // A recovered live tunnel or uncertain session needs an explicit restart.
        let status = runtime.snapshot().runtime;
        if status.vpn_active || status.recovery_pending {
            return;
        }
    }
    let Some(package) = begin(runtime, Phase::Installing) else {
        return;
    };
    let root = &runtime.paths.data_root;
    let pending = root.join(PENDING);
    let retry = root.join(RETRY);
    // A failed handoff must not keep triggering elevation at every startup.
    if pending.exists() && fs::rename(&pending, &retry).is_err() {
        finish(runtime, Phase::InstallFailed);
        return;
    }
    let Ok((_, bytes)) = read_cache(&retry) else {
        finish(runtime, Phase::DownloadFailed);
        return;
    };
    if package.verify(&bytes).is_err() {
        let _ = fs::remove_file(retry);
        finish(runtime, Phase::DownloadFailed);
        return;
    }
    let _samples = runtime.sample_gate.write().await;
    if !runtime.stop_owned_core().await {
        finish(runtime, Phase::StopFailed);
        return;
    }
    runtime.paths.cleanup_runtime();
    runtime.emit_snapshot();
    crate::tray::refresh(runtime).ok();
    // NSIS takes over and relaunches the unprivileged GUI. On macOS the bundle
    // is swapped in place and the process must request a restart itself.
    match tokio::task::spawn_blocking(move || package.install(bytes)).await {
        Ok(Ok(())) => runtime.app.restart(),
        _ => finish(runtime, Phase::InstallFailed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_only_newer_stable_versions() {
        let installed = Version::new(1, 2, 9);
        assert!(newer_stable(&installed, &Version::new(1, 2, 10)));
        for version in ["1.2.9", "1.2.9+build2", "1.1.99", "2.0.0-rc.1"] {
            assert!(!newer_stable(&installed, &Version::parse(version).unwrap()));
        }
    }

    #[test]
    fn rejects_oversized_truncated_or_empty_cache() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(PENDING);
        for bytes in [
            b"".as_slice(),
            &[255, 255, 255, 255],
            b"\x02\0\0\0{}",
            b"\x05\0\0\0{}",
        ] {
            fs::write(&path, bytes).unwrap();
            assert!(read_cache(&path).is_err());
        }
    }
}
