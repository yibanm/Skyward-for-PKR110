//! Where the settings the pages keep between starts live: a file of the
//! recovery's own on /metadata, which every phone here has, which needs no
//! screen lock to open, and which is there before the data partition opens,
//! in fastboot too. Skyward keeps /metadata read-only; it is writable only
//! while the file is written.

use anyhow::{Context, Result};
use skyward_block::mount;
use skyward_ui::settings::{Kept, Settings};
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

const METADATA: &str = "/metadata";
const FOLDER: &str = "/metadata/skyward";
const FILE: &str = "/metadata/skyward/settings.json";
/// What the file holds. The recovery starts as well where it cannot be
/// read, as with /metadata damaged, so why goes to the kernel log.
pub fn read() -> Result<Kept> {
    match with_metadata(read_file) {
        Ok(kept) => Ok(kept),
        Err(e) => {
            skyward_sys::kmsg(&format!("the settings were not read: {e:#}"))?;
            Ok(Kept::Unreadable)
        }
    }
}

fn read_file() -> Result<Kept> {
    match fs::read_to_string(FILE) {
        Ok(text) => match Settings::read(&text) {
            Ok(settings) => Ok(Kept::Settings(Box::new(settings))),
            Err(e) => {
                skyward_sys::kmsg(&format!("{FILE} does not read as settings, and is written afresh: {e:#}"))?;
                Ok(Kept::Nothing)
            }
        },
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Kept::Nothing),
        Err(e) => Err(e).with_context(|| format!("read {FILE}")),
    }
}

/// Write `settings` whole: into a file beside theirs, flushed, then moved
/// over it, with /metadata writable only meanwhile.
pub fn write(settings: &Settings) -> Result<()> {
    with_metadata(|| skyward_block::mount::with_writable(Path::new(METADATA), || write_file(settings)))
}

fn write_file(settings: &Settings) -> Result<()> {
    write_at(Path::new(FOLDER), settings)
}

fn write_at(folder: &Path, settings: &Settings) -> Result<()> {
    fs::create_dir_all(folder).with_context(|| format!("make {}", folder.display()))?;
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
    let writing = folder.join("settings.json.new");
    let mut file = fs::OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(&writing).with_context(|| format!("make {}", writing.display()))?;
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    file.write_all(settings.text().as_bytes())?;
    file.sync_all()?;
    fs::rename(&writing, folder.join("settings.json"))?;
    File::open(folder).and_then(|folder| folder.sync_all()).with_context(|| format!("write {}", folder.display()))
}

/// Reset this recovery's preferences only. The operation credential is
/// removed last, after the default settings and other credential removals.
pub fn reset() -> Result<()> {
    with_metadata(|| mount::with_writable(Path::new(METADATA), || reset_at(Path::new(FOLDER))))
}

fn reset_at(folder: &Path) -> Result<()> {
    write_at(folder, &Settings::default())?;
    for name in ["unlock", "unlock.new", "mcp-connection.json", "mcp-connection.json.new", "operation-lock.json.new", "operation-lock.json"] {
        match fs::remove_file(folder.join(name)) {
            Ok(()) => {},
            Err(error) if error.kind() == ErrorKind::NotFound => {},
            Err(error) => return Err(error).with_context(|| format!("remove {name}")),
        }
    }
    File::open(folder)?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod reset_tests {
    use super::*;

    #[test]
    fn reset_removes_only_preferences_and_credentials() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["unlock", "mcp-connection.json", "operation-lock.json", "backup-manifest.json"] {
            fs::write(folder.path().join(name), b"fixture").unwrap();
        }
        reset_at(folder.path()).unwrap();
        for name in ["unlock", "mcp-connection.json", "operation-lock.json"] {
            assert!(!folder.path().join(name).exists());
        }
        assert_eq!(fs::read(folder.path().join("backup-manifest.json")).unwrap(), b"fixture");
        let settings = Settings::read(&fs::read_to_string(folder.path().join("settings.json")).unwrap()).unwrap();
        assert!((settings.brightness - 0.1).abs() < 0.001 && settings.screenshot_ball);
    }

    #[test]
    fn a_failed_removal_does_not_erase_the_operation_credential() {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join("unlock")).unwrap();
        fs::write(folder.path().join("operation-lock.json"), b"retained credential").unwrap();
        assert!(reset_at(folder.path()).is_err());
        assert_eq!(fs::read(folder.path().join("operation-lock.json")).unwrap(), b"retained credential");
    }
}

/// Do `work` on /metadata, mounted read-only for the moment where it is not
/// mounted, as in fastboot, and taken away again after.
fn with_metadata<T>(work: impl FnOnce() -> Result<T>) -> Result<T> {
    let at = Path::new(METADATA);
    if mount::is_mount_point(at)? {
        return work();
    }
    mount::mount_ro(&Path::new(skyward_block::BY_NAME).join("metadata"), at)?;
    let done = work();
    mount::umount(at)?;
    done
}

const OPERATION_PASSWORD: &str = "/metadata/skyward/operation-lock.json";

/// Only an explicitly edited key is retained; random session keys stay temporary.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct McpConnection {
    pub port: u16,
    pub loopback: bool,
    pub key: String,
}

impl McpConnection {
    fn validate(&self) -> Result<()> {
        anyhow::ensure!(self.port >= 1024, "MCP port must be at least 1024");
        anyhow::ensure!(skyward_ui::mcp_key::valid(&self.key), "Invalid saved MCP key");
        Ok(())
    }
}

pub fn read_mcp_connection() -> Result<Option<McpConnection>> {
    with_metadata(|| match fs::read(format!("{FOLDER}/mcp-connection.json")) {
        Ok(raw) => {
            let value: McpConnection = serde_json::from_slice(&raw)?;
            value.validate()?;
            Ok(Some(value))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).context("Read saved MCP connection"),
    })
}

pub fn write_mcp_connection(value: &McpConnection) -> Result<()> {
    value.validate()?;
    with_metadata(|| mount::with_writable(Path::new(METADATA), || {
        fs::create_dir_all(FOLDER)?;
        fs::set_permissions(FOLDER, fs::Permissions::from_mode(0o700))?;
        let path = format!("{FOLDER}/mcp-connection.json");
        let writing = format!("{path}.new");
        let mut file = fs::OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(&writing)?;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
        file.write_all(&serde_json::to_vec(value)?)?;
        file.sync_all()?;
        fs::rename(writing, path)?;
        File::open(FOLDER)?.sync_all()?;
        Ok(())
    }))
}

/// A broken credential must never silently disable the lock.
pub fn read_operation_password() -> Result<Option<skyward_ui::operation_lock::PasswordRecord>> {
    with_metadata(|| match fs::read(OPERATION_PASSWORD) {
        Ok(raw) => {
            let record: skyward_ui::operation_lock::PasswordRecord = serde_json::from_slice(&raw)?;
            record.validate()?;
            Ok(Some(record))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).context("Read independent operation credential"),
    })
}

pub fn write_operation_password(record: Option<&skyward_ui::operation_lock::PasswordRecord>) -> Result<()> {
    with_metadata(|| mount::with_writable(Path::new(METADATA), || {
        fs::create_dir_all(FOLDER)?;
        fs::set_permissions(FOLDER, fs::Permissions::from_mode(0o700))?;
        if let Some(record) = record {
            record.validate()?;
            let writing = format!("{OPERATION_PASSWORD}.new");
            let mut file = fs::OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(&writing)?;
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
            file.write_all(&serde_json::to_vec(record)?)?;
            file.sync_all()?;
            fs::rename(writing, OPERATION_PASSWORD)?;
        } else {
            match fs::remove_file(OPERATION_PASSWORD) { Ok(()) => {}, Err(e) if e.kind() == ErrorKind::NotFound => {}, Err(e) => return Err(e.into()) }
        }
        File::open(FOLDER)?.sync_all()?;
        Ok(())
    }))
}
