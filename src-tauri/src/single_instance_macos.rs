use fs2::FileExt as _;
use std::{
    fs::OpenOptions,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    sync::OnceLock,
};

static INSTANCE_LOCK: OnceLock<std::fs::File> = OnceLock::new();

pub fn acquire() -> bool {
    let Some(home) = std::env::var_os("HOME") else {
        return false;
    };
    let directory = std::path::PathBuf::from(home)
        .join("Library")
        .join("Application Support")
        .join("Clashfork");
    if std::fs::create_dir_all(&directory).is_err() {
        return false;
    }
    let _ = std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700));
    let Ok(file) = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .open(directory.join(".instance-lock"))
    else {
        return false;
    };
    // LaunchServices can start the replacement just before the previous process exits.
    for attempt in 0..=20 {
        match file.try_lock_exclusive() {
            Ok(()) => return INSTANCE_LOCK.set(file).is_ok(),
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock && attempt < 20 => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(_) => return false,
        }
    }
    false
}
