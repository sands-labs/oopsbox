//! OneKeePass's in-memory database API is shared by desktop and mobile.
//! Only encrypted KDBX buffers cross the storage boundary.

mod entries;
#[cfg(test)]
mod tests;

pub use entries::Entry;

use onekeepass_core::db_service as db;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, Once},
};
use tempfile::NamedTempFile;
use uuid::Uuid;
use zeroize::Zeroizing;

type Result<T> = std::result::Result<T, String>;

const LOCKED: &str = "깜빡함을 먼저 열어 주세요.";
const CHANGED: &str = "다른 곳에서 파일이 변경됐습니다. 깜빡함을 잠근 후 다시 열어 주세요.";
const WRITE_FAILED: &str = "파일을 저장하지 못했습니다. 폴더 권한과 남은 용량을 확인해 주세요.";
const EXISTS: &str = "같은 이름의 파일이 이미 있습니다. 다른 이름이나 폴더를 선택해 주세요.";
const TOO_LARGE: &str = "KDBX 파일 크기는 64 MiB 이하여야 합니다.";
const MAX_FILE_SIZE: usize = 64 * 1024 * 1024;

// The core requires an application-provided key store. Each unlock gets a
// distinct handle, even when two sessions opened the same physical file.
#[derive(Default)]
struct SessionKeys(HashMap<String, Zeroizing<Vec<u8>>>);

impl db::KeyStoreService for SessionKeys {
    fn store_key(&mut self, key: &str, value: Vec<u8>) -> db::Result<()> {
        self.0.insert(key.to_owned(), Zeroizing::new(value));
        Ok(())
    }

    fn get_key(&self, key: &str) -> Option<Vec<u8>> {
        self.0.get(key).map(|bytes| bytes.to_vec())
    }

    fn delete_key(&mut self, key: &str) -> db::Result<()> {
        self.0.remove(key);
        Ok(())
    }

    fn copy_key(&mut self, source: &str, target: &str) -> db::Result<()> {
        let bytes = self.get_key(source).ok_or(db::Error::DbKeyNotFound)?;
        self.store_key(target, bytes)
    }
}

struct Session {
    key: String,
    path: PathBuf,
    fingerprint: [u8; 32],
}

impl Session {
    fn new(path: &Path) -> Self {
        static INIT: Once = Once::new();
        INIT.call_once(|| {
            db::KeyStoreOperation::init(Arc::new(Mutex::new(SessionKeys::default())));
        });
        Self {
            key: format!("{}.kdbx", Uuid::new_v4()),
            path: path.to_owned(),
            fingerprint: [0; 32],
        }
    }

    fn current_bytes(&self) -> Result<Vec<u8>> {
        let bytes = read_file(&self.path)?;
        if Sha256::digest(&bytes)[..] != self.fingerprint {
            return Err(CHANGED.into());
        }
        Ok(bytes)
    }

    fn save(&mut self) -> Result<()> {
        let mut writer = Cursor::new(Vec::new());
        db::save_kdbx_to_writer(&mut writer, &self.key).map_err(|_| WRITE_FAILED)?;
        let bytes = writer.into_inner();
        let temp = write_encrypted(&self.path, &bytes)?;
        // Check after serialization, while the OopsBox writer lock is held.
        self.current_bytes()?;
        temp.persist(&self.path).map_err(|_| WRITE_FAILED)?;
        self.fingerprint = Sha256::digest(&bytes).into();
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Ask the core to wipe the decrypted entry graph before releasing the
        // database and its session key. Cleanup also covers failed unlocks.
        if db::is_db_opened(&self.key) {
            let _ = db::lock_kdbx(&self.key);
        }
        let _ = db::close_kdbx(&self.key);
    }
}

#[derive(Default)]
pub struct Vault {
    session: Option<Session>,
}

impl Vault {
    pub fn is_open(&self) -> bool {
        self.session.is_some()
    }

    pub fn lock(&mut self) {
        self.session = None;
    }

    fn session(&self) -> Result<&Session> {
        self.session.as_ref().ok_or_else(|| LOCKED.to_owned())
    }

    pub fn create(&mut self, path: &Path, password: &str) -> Result<()> {
        if password.chars().count() < 4 {
            return Err("마스터 비밀번호를 4자 이상 입력해 주세요.".into());
        }
        if password.trim().is_empty() {
            return Err("마스터 비밀번호는 공백만으로 설정할 수 없어요.".into());
        }
        fs::create_dir_all(parent(path)).map_err(|_| WRITE_FAILED)?;
        let _lock = writer_lock(path)?;
        if path.try_exists().map_err(|_| WRITE_FAILED)? {
            return Err(EXISTS.into());
        }
        let mut session = Session::new(path);
        // NewDatabase's configuration fields are private. Use its public
        // serde interface, leaving random salt generation to OneKeePass.
        let config: db::NewDatabase = serde_json::from_value(json!({
            "database_name": path.file_stem().and_then(|s| s.to_str()).unwrap_or("깜빡함"),
            "database_description": "깜빡함",
            "database_file_name": session.key,
            "file_name": "personal.kdbx",
            "cipher_id": "Aes256",
            "kdf": {
                "algorithm": "Argon2id", "variant": 2, "version": 19,
                "memory": 67_108_864, "iterations": 4, "parallelism": 2
            },
            "password": password,
            "key_file_name": null
        }))
        .map_err(|_| "새 깜빡함 파일의 설정을 읽지 못했습니다.")?;
        let mut writer = Cursor::new(Vec::new());
        db::create_and_write_to_writer(&mut writer, config).map_err(|_| WRITE_FAILED)?;
        let bytes = writer.into_inner();
        save_new(path, &bytes)?;
        session.fingerprint = Sha256::digest(&bytes).into();
        self.session = Some(session);
        Ok(())
    }

    pub fn open(&mut self, path: &Path, password: &str) -> Result<()> {
        let bytes = read_file(path)?;
        let mut session = Session::new(path);
        db::read_kdbx(
            &mut Cursor::new(&bytes),
            &session.key,
            Some(password),
            None,
            None,
        )
        .map_err(|error| match error {
            db::Error::InvalidKeePassFile | db::Error::OldUnsupportedKeePass1 |
            db::Error::OldUnsupportedKdbxFormat => "KDBX 4 형식의 파일을 선택해 주세요.",
            db::Error::UnsupportedKdfAlgorithm(_) | db::Error::SupportedOnlyArgon2dKdfAlgorithm =>
                "Argon2d 또는 Argon2id를 사용하는 파일만 지원합니다.",
            _ => "비밀번호가 맞지 않거나 지원하지 않는 파일입니다. 별도의 키 파일이 필요하면 깜빡함에서 열 수 없습니다.",
        })?;
        session.fingerprint = Sha256::digest(&bytes).into();
        self.session = Some(session);
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<Entry>> {
        let key = &self.session()?.key;
        let summaries = db::entry_summary_data(key, db::EntryCategory::AllEntries)
            .map_err(|_| "항목 목록을 읽지 못했습니다.")?;
        summaries
            .into_iter()
            .map(|row| self.detail(&row.uuid))
            .collect()
    }

    pub fn detail(&self, id: &str) -> Result<Entry> {
        entries::read(&self.session()?.key, id)
    }

    pub fn upsert(&mut self, entry: Entry) -> Result<String> {
        let key = &self.session()?.key;
        let (form, id) = entries::edited_form(key, &entry)?;
        self.modify(|key| {
            if entry.id.is_empty() {
                db::insert_entry_from_form_data(key, form)
            } else {
                db::update_entry_from_form_data(key, form)
            }
        })?;
        Ok(id)
    }

    pub fn delete(&mut self, id: &str) -> Result<()> {
        let uuid = entries::entry_id(id)?;
        self.modify(|key| db::move_entry_to_recycle_bin(key, uuid))
    }

    fn modify(&mut self, edit: impl FnOnce(&str) -> db::Result<()>) -> Result<()> {
        let session = self.session.as_mut().ok_or(LOCKED)?;
        let _lock = writer_lock(&session.path)?;
        session.current_bytes()?;
        // The core owns a mutable cache. A failed commit must never leave a
        // pending mutation that could be written by a later, unrelated edit.
        let result = edit(&session.key)
            .map_err(|_| "항목 변경을 적용하지 못했습니다.".to_owned())
            .and_then(|_| session.save());
        if result.is_err() {
            self.lock();
        }
        result
    }

    pub fn backup(&self, destination: &Path) -> Result<()> {
        let bytes = self.session()?.current_bytes()?;
        save_new(destination, &bytes)
    }

    pub fn relocate(
        &mut self,
        directory: &Path,
        remember: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let session = self.session.as_mut().ok_or(LOCKED)?;
        let destination = directory.join(session.path.file_name().ok_or(WRITE_FAILED)?);
        let _source_lock = writer_lock(&session.path)?;
        let bytes = session.current_bytes()?;
        fs::create_dir_all(directory).map_err(|_| WRITE_FAILED)?;
        if destination.try_exists().map_err(|_| WRITE_FAILED)? {
            return Err(EXISTS.into());
        }
        let _destination_lock = writer_lock(&destination)?;
        save_new(&destination, &bytes)?;
        // Keep the original active until the location is saved. The copy is
        // byte-for-byte identical, so the session fingerprint remains valid.
        remember().map_err(|_| {
            "새 저장 위치를 기록하지 못했습니다. 새 폴더에 암호화된 사본이 남아 있으며 기존 파일을 계속 사용합니다."
        })?;
        session.path = destination;
        Ok(())
    }
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

// Lock a stable sibling across atomic file replacements. The OS releases
// the lock when the handle closes, including after an unexpected exit.
fn writer_lock(path: &Path) -> Result<File> {
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("kdbx.lock"))
        .map_err(|_| WRITE_FAILED)?;
    try_writer_lock(&lock).map_err(|err| {
        if err.kind() == std::io::ErrorKind::WouldBlock {
            "다른 창에서 저장 중입니다. 잠시 후 다시 시도해 주세요."
        } else {
            WRITE_FAILED
        }
    })?;
    Ok(lock)
}

#[cfg(not(target_os = "android"))]
fn try_writer_lock(file: &File) -> std::io::Result<()> {
    file.try_lock().map_err(Into::into)
}

// Rust 1.94's File::try_lock returns Unsupported on Android. Keep the
// same nonblocking, handle-scoped exclusive lock via Bionic's flock.
#[cfg(target_os = "android")]
fn try_writer_lock(file: &File) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;

    // SAFETY: the borrowed File keeps the descriptor valid for the call.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_FILE_SIZE as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| "깜빡함 파일을 읽지 못했습니다. 저장 위치와 접근 권한을 확인해 주세요.")?;
    if bytes.len() > MAX_FILE_SIZE {
        return Err(TOO_LARGE.into());
    }
    Ok(bytes)
}

fn write_encrypted(destination: &Path, bytes: &[u8]) -> Result<NamedTempFile> {
    if bytes.len() > MAX_FILE_SIZE {
        return Err(TOO_LARGE.into());
    }
    let mut temp = NamedTempFile::new_in(parent(destination)).map_err(|_| WRITE_FAILED)?;
    temp.write_all(bytes)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|_| WRITE_FAILED)?;
    Ok(temp)
}

fn save_new(destination: &Path, bytes: &[u8]) -> Result<()> {
    write_encrypted(destination, bytes)?
        .persist_noclobber(destination)
        .map_err(|e| match e.error.kind() {
            std::io::ErrorKind::AlreadyExists => EXISTS,
            _ => WRITE_FAILED,
        })?;
    Ok(())
}
