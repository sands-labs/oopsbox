//! The native picker selects directories and import/export files. KDBX imports
//! always create independent copies in the currently selected directory.
use crate::folders::UNAVAILABLE as ACCESS;
use crate::vault::Vault;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};
use tempfile::NamedTempFile;

const READ: &str = "파일을 읽지 못했습니다. 기기에 다운로드한 뒤 다시 선택해 주세요.";
const WRITE: &str = "파일을 저장하지 못했습니다. 다른 위치를 선택해 주세요.";
const DUPLICATE: &str = "같은 이름의 깜빡함이 있어요. 다른 이름을 입력해 주세요.";

fn vault_path(dir: &Path, name: &str) -> Result<PathBuf, String> {
    if name.trim().is_empty()
        || name.len() > 150
        || name.trim() != name
        || name.starts_with('.')
        || name.ends_with('.')
        || name
            .chars()
            .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
    {
        return Err("깜빡함 이름에는 글자, 숫자, 공백 등을 사용해 주세요.".into());
    }
    let path = dir.join(format!("{name}.kdbx"));
    if !dir.is_dir() || path.is_symlink() {
        return Err(ACCESS.into());
    }
    Ok(path)
}

pub fn list(dir: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    for file in fs::read_dir(dir).map_err(|_| ACCESS)? {
        let file = file.map_err(|_| ACCESS)?;
        let path = file.path();
        if !file.file_type().map_err(|_| ACCESS)?.is_file() {
            continue;
        }
        if let Some(name) = path.file_stem().and_then(|s| s.to_str()).filter(|_| {
            path.extension().is_some_and(|ext| {
                ext == "kdbx" || (cfg!(windows) && ext.eq_ignore_ascii_case("kdbx"))
            })
        }) {
            let modified = file.metadata().ok().and_then(|m| m.modified().ok());
            files.push((modified, name.to_owned()));
        }
    }
    files.sort_by(|a, b| b.cmp(a));
    Ok(files.into_iter().map(|(_, name)| name).collect())
}

pub fn pick(app: &AppHandle) -> Option<FilePath> {
    let picker = app
        .dialog()
        .file()
        .set_title("깜빡함으로 가져올 KDBX 4 파일 선택");
    #[cfg(desktop)]
    let picker = picker.add_filter("KeePass KDBX 4", &["kdbx"]);
    picker.blocking_pick_file()
}

pub fn unlock(
    app: &AppHandle,
    dir: &Path,
    vault: &mut Vault,
    mode: &str,
    name: &str,
    password: &str,
    source: Option<FilePath>,
) -> Result<(), String> {
    let path = vault_path(dir, name)?;
    match mode {
        "open" => vault.open(&path, password),
        "create" => vault.create(&path, password),
        "import" => {
            if path.exists() {
                return Err(DUPLICATE.into());
            }
            let mut opts = OpenOptions::new();
            opts.read(true);
            let input = app.fs().open(source.ok_or(READ)?, opts).map_err(|_| READ)?;
            let mut temp = NamedTempFile::new_in(dir).map_err(|_| WRITE)?;
            const MAX: u64 = 64 * 1024 * 1024;
            let size = std::io::copy(&mut input.take(MAX + 1), &mut temp).map_err(|_| READ)?;
            if size > MAX {
                return Err("64 MiB 이하의 KDBX 파일을 선택해 주세요.".into());
            }
            temp.as_file().sync_all().map_err(|_| WRITE)?;
            vault.open(temp.path(), password)?;
            vault.lock();
            temp.persist_noclobber(&path).map_err(|_| DUPLICATE)?;
            vault.open(&path, password)
        }
        _ => Err("깜빡함을 다시 선택해 주세요.".into()),
    }
}

pub fn destination(app: &AppHandle) -> Option<FilePath> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let dialog = app
        .dialog()
        .file()
        .set_title("암호화된 깜빡함 사본 내보내기")
        .set_file_name(format!("깜빡함-{now}.kdbx"));
    #[cfg(desktop)]
    let dialog = dialog.add_filter("KeePass KDBX 4", &["kdbx"]);
    #[cfg(target_os = "android")]
    let dialog = dialog.add_filter("KDBX", &["application/octet-stream"]);
    dialog.blocking_save_file()
}

pub fn export(app: &AppHandle, vault: &Vault, target: FilePath) -> Result<(), String> {
    if let FilePath::Path(path) = target {
        return vault.backup(&path);
    }
    // A provider URI does not offer atomic rename. Verify the encrypted
    // snapshot locally before streaming to the system-created file.
    let temp = tempfile::tempdir_in(app.path().app_local_data_dir().map_err(|_| ACCESS)?)
        .map_err(|_| WRITE)?;
    let snapshot = temp.path().join("export.kdbx");
    vault.backup(&snapshot)?;
    let mut input = fs::File::open(snapshot).map_err(|_| READ)?;
    let mut opts = OpenOptions::new();
    opts.write(true).truncate(true);
    let mut output = app.fs().open(target, opts).map_err(|_| WRITE)?;
    std::io::copy(&mut input, &mut output)
        .and_then(|_| output.flush())
        .map_err(|_| WRITE.to_owned())
}
