use anyhow::{Result, ensure};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};
use tauri_plugin_updater::{Update, Updater};

const MAX_MANIFEST: usize = 64 * 1024;
pub(crate) const MAX_PACKAGE: usize = 192 * 1024 * 1024;
pub(crate) const PENDING: &str = "update.pending";
pub(crate) const RETRY: &str = "update.retry";

fn expected_url(version: &str) -> String {
    #[cfg(windows)]
    let asset = format!("Clashfork_{version}_x64-setup.exe");
    #[cfg(target_os = "macos")]
    let asset = format!("Clashfork_{version}_universal.app.tar.gz");
    format!("https://github.com/contraliz/clashfork/releases/download/v{version}/{asset}")
}

pub(crate) fn allowed(update: &Update) -> bool {
    update.download_url.as_str() == expected_url(&update.version) && !update.signature.is_empty()
}

// Publish metadata and verified bytes together, so a partial download is never bootable.
pub(crate) fn stage(root: &Path, package: &Update, bytes: &[u8]) -> Result<()> {
    package.verify(bytes)?;
    let manifest = serde_json::to_vec(&package.raw_json)?;
    ensure!(manifest.len() <= MAX_MANIFEST);
    let mut file = tempfile::NamedTempFile::new_in(root)?;
    file.write_all(&(manifest.len() as u32).to_le_bytes())?;
    file.write_all(&manifest)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(root.join(PENDING))?;
    let _ = fs::remove_file(root.join(RETRY));
    Ok(())
}

pub(crate) fn read_cache(path: &Path) -> Result<(serde_json::Value, Vec<u8>)> {
    let mut file = fs::File::open(path)?;
    let mut length = [0; 4];
    file.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    ensure!(length <= MAX_MANIFEST);
    let mut manifest = vec![0; length];
    file.read_exact(&mut manifest)?;
    let mut bytes = Vec::new();
    file.take(MAX_PACKAGE as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(!bytes.is_empty() && bytes.len() <= MAX_PACKAGE);
    Ok((serde_json::from_slice(&manifest)?, bytes))
}

pub(crate) fn restore(root: &Path, updater: &Updater) -> Option<(Update, bool)> {
    for (name, resume) in [(PENDING, true), (RETRY, false)] {
        let path = root.join(name);
        if !path.is_file() {
            continue;
        }
        if let Ok((manifest, bytes)) = read_cache(&path)
            && let Ok(Some(package)) = updater.restore_update(manifest)
            && allowed(&package)
            && package.verify(&bytes).is_ok()
        {
            return Some((package, resume));
        }
        // Includes completed updates, invalid signatures, and stale versions.
        let _ = fs::remove_file(path);
    }
    None
}
