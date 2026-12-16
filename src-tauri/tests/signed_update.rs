#[path = "../src/updates/cache.rs"]
mod cache;
use cache::*;
use semver::Version;
use std::{fs, io::Write, path::Path};
use tauri_plugin_updater::UpdaterExt;

#[test]
#[ignore = "requires release artifacts prepared by npm run sign:updates"]
fn signed_release_round_trip() {
    let mut context = tauri::test::mock_context(tauri::test::noop_assets());
    context.package_info_mut().version = Version::new(0, 0, 0);
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    context.config_mut().plugins = serde_json::from_value(config["plugins"].clone()).unwrap();
    let app = tauri::test::mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .unwrap();
    let updater = app.updater().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let release = std::env::var_os("CLASHFORK_UPDATE_ARTIFACTS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/release/bundle/nsis")
        });
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(release.join("latest.json")).unwrap()).unwrap();
    let package = updater.restore_update(manifest.clone()).unwrap().unwrap();
    assert!(allowed(&package));
    assert_eq!(package.version, env!("CARGO_PKG_VERSION"));
    let bytes = fs::read(
        release.join(
            package
                .download_url
                .path_segments()
                .unwrap()
                .next_back()
                .unwrap(),
        ),
    )
    .unwrap();
    stage(root, &package, &bytes).unwrap();
    assert!(restore(root, &updater).unwrap().1);
    fs::rename(root.join(PENDING), root.join(RETRY)).unwrap();
    assert!(!restore(root, &updater).unwrap().1);
    fs::OpenOptions::new()
        .append(true)
        .open(root.join(RETRY))
        .unwrap()
        .write_all(&[1])
        .unwrap();
    assert!(restore(root, &updater).is_none());
    assert!(!root.join(RETRY).exists());
    manifest["version"] = serde_json::json!("99.0.0");
    assert!(
        updater
            .restore_update(manifest)
            .unwrap()
            .unwrap()
            .verify(&bytes)
            .is_err()
    );
}
