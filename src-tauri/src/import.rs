use anyhow::{Context, Result, bail};
use std::path::PathBuf;

pub const MAX_WIREGUARD_CONF_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct SelectedWireGuardFile {
    pub contents: String,
    pub display_name: String,
}

pub fn load_wireguard_file(selection: Option<PathBuf>) -> Result<Option<SelectedWireGuardFile>> {
    let Some(path) = selection else {
        return Ok(None);
    };
    if !path
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case("conf"))
    {
        bail!("Choose a WireGuard .conf file.");
    }
    let metadata =
        std::fs::metadata(&path).context("The selected WireGuard file could not be read.")?;
    if metadata.len() > MAX_WIREGUARD_CONF_BYTES as u64 {
        bail!("WireGuard configuration files must be 64 KiB or smaller.");
    }
    let bytes = std::fs::read(&path).context("The selected WireGuard file could not be read.")?;
    if bytes.len() > MAX_WIREGUARD_CONF_BYTES {
        bail!("WireGuard configuration files must be 64 KiB or smaller.");
    }
    let contents =
        String::from_utf8(bytes).context("The selected WireGuard file must be UTF-8 text.")?;
    let display_name = path
        .file_stem()
        .and_then(|value| value.to_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("WireGuard node")
        .to_owned();
    Ok(Some(SelectedWireGuardFile {
        contents,
        display_name,
    }))
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn choose_wireguard_file_path(owner: Option<isize>) -> Result<Option<PathBuf>> {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR,
        OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let mut file_buffer = vec![0u16; 32_768];
    let filter: Vec<u16> = "WireGuard configuration (*.conf)\0*.conf\0All files\0*.*\0\0"
        .encode_utf16()
        .collect();
    let default_extension: Vec<u16> = "conf\0".encode_utf16().collect();
    let title: Vec<u16> = "Import WireGuard configuration\0".encode_utf16().collect();

    let mut dialog = OPENFILENAMEW::default();
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = owner.map_or(std::ptr::null_mut(), |value| value as HWND);
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrFile = file_buffer.as_mut_ptr();
    dialog.nMaxFile = file_buffer.len() as u32;
    dialog.lpstrDefExt = default_extension.as_ptr();
    dialog.lpstrTitle = title.as_ptr();
    dialog.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    let selected = unsafe { GetOpenFileNameW(&mut dialog) };
    if selected == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 {
            Ok(None)
        } else {
            bail!("The WireGuard file picker failed (code {error}).")
        };
    }
    let length = file_buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(file_buffer.len());
    let path = PathBuf::from(String::from_utf16_lossy(&file_buffer[..length]));
    if path.as_os_str().is_empty() {
        bail!("The WireGuard file picker returned no filename.");
    }
    Ok(Some(path))
}

#[cfg(not(windows))]
fn choose_wireguard_file_path(_owner: Option<isize>) -> Result<Option<PathBuf>> {
    bail!("Native WireGuard file import is available only in the Windows desktop app.")
}

pub fn choose_wireguard_file(owner: Option<isize>) -> Result<Option<SelectedWireGuardFile>> {
    load_wireguard_file(choose_wireguard_file_path(owner)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellation_returns_none_without_touching_the_filesystem() {
        assert!(load_wireguard_file(None).unwrap().is_none());
    }

    #[test]
    fn reads_utf8_conf_and_uses_the_file_stem_as_the_node_name() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("office tunnel.conf");
        std::fs::write(&path, "[Interface]\nPrivateKey = fixture\n").unwrap();
        let selected = load_wireguard_file(Some(path)).unwrap().unwrap();
        assert_eq!(selected.display_name, "office tunnel");
        assert!(selected.contents.contains("PrivateKey"));
    }

    #[test]
    fn rejects_wrong_extensions_oversized_and_non_utf8_files_without_paths() {
        let directory = tempfile::tempdir().unwrap();
        let wrong = directory.path().join("tunnel.txt");
        std::fs::write(&wrong, "fixture").unwrap();
        let error = load_wireguard_file(Some(wrong)).unwrap_err();
        assert!(error.to_string().contains(".conf"));

        let oversized = directory.path().join("oversized.conf");
        std::fs::write(
            &oversized,
            vec![b'a'; MAX_WIREGUARD_CONF_BYTES.saturating_add(1)],
        )
        .unwrap();
        let error = load_wireguard_file(Some(oversized)).unwrap_err();
        assert!(error.to_string().contains("64 KiB"));
        assert!(
            !error
                .to_string()
                .contains(directory.path().to_string_lossy().as_ref())
        );

        let invalid = directory.path().join("invalid.conf");
        std::fs::write(&invalid, [0xff, 0xfe, 0xfd]).unwrap();
        let error = load_wireguard_file(Some(invalid)).unwrap_err();
        assert!(error.to_string().contains("UTF-8"));
        assert!(
            !error
                .to_string()
                .contains(directory.path().to_string_lossy().as_ref())
        );
    }
}
