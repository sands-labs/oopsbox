//! Only the native picker supplies custom paths. A window keeps the directory
//! it displayed even if a second process changes the preference on disk.
use crate::storage;
use serde::Serialize;
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Component, Path, PathBuf},
};
use tauri::{AppHandle, Manager};
use tempfile::NamedTempFile;

const SETTING: &str = "storage-folder.json";
const SETTINGS_ERROR: &str = "저장 위치를 읽지 못했어요. 폴더를 다시 선택해 주세요.";
const SAVE_ERROR: &str =
    "저장 위치를 기억하지 못했어요. 앱 데이터 폴더의 쓰기 권한을 확인해 주세요.";
pub const UNAVAILABLE: &str =
    "저장 폴더를 열 수 없어요. 드라이브 연결과 접근 권한을 확인하거나 다른 폴더를 선택해 주세요.";

pub struct Folders {
    root: PathBuf,
    portable: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    #[cfg_attr(mobile, serde(skip))]
    pub folder: Option<PathBuf>,
    is_default: bool,
    names: Vec<String>,
    pub error: Option<String>,
}

impl Folders {
    pub fn new(app: &AppHandle) -> Result<Self, String> {
        Ok(Self {
            root: app
                .path()
                .app_local_data_dir()
                .map_err(|_| SETTINGS_ERROR)?,
            portable: app.config().app.app_directories_override.is_some(),
        })
    }

    pub fn default_dir(&self) -> PathBuf {
        self.root.join("vaults")
    }

    fn load(&self) -> Result<PathBuf, String> {
        if cfg!(mobile) {
            return Ok(self.default_dir());
        }
        let bytes = match fs::read(self.root.join(SETTING)) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(self.default_dir()),
            Err(_) => return Err(SETTINGS_ERROR.into()),
        };
        let path: PathBuf = serde_json::from_slice(&bytes).map_err(|_| SETTINGS_ERROR)?;
        if path.is_absolute() {
            return Ok(path);
        }
        if self.portable
            && !path.as_os_str().is_empty()
            && !path
                .components()
                .any(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
        {
            // Rebase relative to the executable directory, never the process cwd.
            let base = self.root.parent().ok_or(SETTINGS_ERROR)?;
            return std::path::absolute(base.join(path)).map_err(|_| SETTINGS_ERROR.into());
        }
        Err(SETTINGS_ERROR.into())
    }

    pub fn remember(&self, dir: &Path) -> Result<(), String> {
        let settings = self.root.join(SETTING);
        if dir == self.default_dir() {
            return match fs::remove_file(settings) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
                Err(_) => Err(SAVE_ERROR.into()),
            };
        }
        let path = if self.portable {
            relative_on_same_drive(self.root.parent().ok_or(SAVE_ERROR)?, dir)
                .unwrap_or_else(|| dir.to_owned())
        } else {
            dir.to_owned()
        };
        fs::create_dir_all(&self.root).map_err(|_| SAVE_ERROR)?;
        let mut temp = NamedTempFile::new_in(&self.root).map_err(|_| SAVE_ERROR)?;
        let json = serde_json::to_vec(&path).map_err(|_| SAVE_ERROR)?;
        temp.write_all(&json)
            .and_then(|_| temp.as_file().sync_all())
            .map_err(|_| SAVE_ERROR)?;
        temp.persist(settings).map_err(|_| SAVE_ERROR)?;
        Ok(())
    }

    pub fn current(&self) -> Listing {
        match self.load() {
            Ok(dir) => self.inspect(dir),
            Err(error) => Listing {
                folder: None,
                is_default: false,
                names: vec![],
                error: Some(error),
            },
        }
    }

    pub fn inspect(&self, dir: PathBuf) -> Listing {
        let is_default = dir == self.default_dir();
        // Never recreate a disconnected or moved custom directory.
        let result = if is_default && fs::create_dir_all(&dir).is_err() {
            Err(UNAVAILABLE.to_owned())
        } else {
            storage::list(&dir)
        };
        let (names, error) = match result {
            Ok(names) => (names, None),
            Err(err) => (vec![], Some(err)),
        };
        Listing {
            folder: Some(dir),
            is_default,
            names,
            error,
        }
    }
}

fn relative_on_same_drive(base: &Path, dir: &Path) -> Option<PathBuf> {
    let common = base
        .components()
        .zip(dir.components())
        .take_while(|(a, b)| a == b)
        .count();
    if common == 0 {
        return None;
    }
    let mut path = PathBuf::new();
    for _ in base.components().skip(common) {
        path.push("..");
    }
    path.extend(dir.components().skip(common));
    if path.as_os_str().is_empty() {
        path.push(".");
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_folder_is_remembered_until_reset() {
        let tmp = tempfile::tempdir().unwrap();
        let folders = Folders {
            root: tmp.path().join("installed"),
            portable: false,
        };
        let original = folders.current().folder.unwrap();
        let other = tmp.path().join("업무 자료");
        fs::create_dir(&other).unwrap();
        fs::write(original.join("개인.kdbx"), b"original").unwrap();
        fs::write(other.join("업무.kdbx"), b"other").unwrap();
        folders.remember(&other).unwrap();
        assert_eq!(folders.current().names, ["업무"]);
        fs::rename(&other, tmp.path().join("offline")).unwrap();
        assert!(folders.current().error.is_some());
        assert!(!other.exists());
        folders.remember(&original).unwrap();
        assert_eq!(folders.current().names, ["개인"]);
        assert_eq!(fs::read(original.join("개인.kdbx")).unwrap(), b"original");
    }

    #[test]
    fn portable_folder_follows_drive_and_damaged_settings_can_be_reset() {
        let tmp = tempfile::tempdir().unwrap();
        let drive = tmp.path().join("USB");
        let mut folders = Folders {
            root: drive.join("app/Data"),
            portable: true,
        };
        let other = drive.join("내 문서");
        fs::create_dir_all(&other).unwrap();
        folders.remember(&other).unwrap();
        let moved = tmp.path().join("새 드라이브");
        fs::rename(&drive, &moved).unwrap();
        folders.root = moved.join("app/Data");
        assert_eq!(folders.load().unwrap(), moved.join("내 문서"));
        assert!(folders.current().error.is_none());
        fs::write(folders.root.join(SETTING), b"bad json").unwrap();
        assert!(folders.current().error.is_some());
        folders.remember(&folders.default_dir()).unwrap();
        assert!(folders.current().is_default);
    }

    #[cfg(windows)]
    #[test]
    fn different_drive_is_absolute() {
        assert_eq!(
            relative_on_same_drive(Path::new(r"C:\app"), Path::new(r"D:\files")),
            None
        );
    }
}
