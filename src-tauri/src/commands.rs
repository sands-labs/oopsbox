use crate::{
    folders::{Folders, Listing, UNAVAILABLE},
    storage,
    vault::{Entry, Vault},
};
use rand::Rng;
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_fs::FilePath;
use zeroize::{Zeroize, Zeroizing};

type Result<T> = std::result::Result<T, String>;
const BUSY: &str = "작업을 마칠 수 없습니다. 앱을 다시 시작해 주세요.";
const TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Default)]
pub struct Session {
    vault: Vault,
    directory: Option<PathBuf>,
    pending: Option<FilePath>,
    active: Option<Instant>,
    clipboard: Option<([u8; 32], Instant)>,
}

impl Session {
    fn clear_clipboard(&mut self, app: &AppHandle) {
        let Some((digest, _)) = self.clipboard else {
            return;
        };
        let clipboard = app.clipboard();
        if let Ok(value) = clipboard.read_text() {
            let value = Zeroizing::new(value);
            if Sha256::digest(value.as_bytes())[..] != digest || clipboard.clear().is_ok() {
                self.clipboard = None;
            }
        }
    }
    fn lock(&mut self, app: &AppHandle) {
        self.active = None;
        self.pending = None;
        self.vault.lock();
        // On mobile, switching apps to paste also locks the vault.
        // Keep the expiry timer running until the OS allows clipboard access.
        #[cfg(desktop)]
        self.clear_clipboard(app);
        let _ = app.emit("vault-locked", ());
    }
}

pub fn start_timer(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        let handle = app.state::<Mutex<Session>>();
        let Ok(mut state) = handle.try_lock() else {
            continue;
        };
        if state.active.is_some_and(|time| time.elapsed() >= TIMEOUT) {
            state.lock(&app);
        }
        if state
            .clipboard
            .is_some_and(|(_, when)| when.elapsed() >= Duration::from_secs(20))
        {
            state.clear_clipboard(&app);
        }
    });
}

// Keep the webview responsive during Argon2 and native file dialogs. All
// mutations, including a lock requested during save, run under the same mutex.
async fn run<T: Send + 'static>(
    app: AppHandle,
    action: impl FnOnce(&AppHandle, &mut Session) -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(move || {
        let handle = app.state::<Mutex<Session>>();
        let mut state = handle.lock().map_err(|_| BUSY)?;
        if state.active.is_some_and(|time| time.elapsed() >= TIMEOUT) {
            state.lock(&app);
        }
        let result = action(&app, &mut state);
        if state.vault.is_open() {
            state.active = Some(Instant::now());
        } else if state.active.is_some() {
            state.lock(&app);
        }
        result
    })
    .await
    .map_err(|_| BUSY.to_string())?
}

#[derive(serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum FolderAction {
    Load,
    Choose,
    Reset,
    Relocate,
}

#[tauri::command]
pub async fn box_folder(app: AppHandle, action: FolderAction) -> Result<Option<Listing>> {
    use FolderAction::*;
    if cfg!(mobile) && action != Load {
        return Err("이 기기에서는 앱 전용 폴더를 사용합니다.".into());
    }
    let folders = Folders::new(&app)?;
    // The picker must not hold the session lock or suspend the inactivity timer.
    let selected = match action {
        Load => None,
        Reset => Some(folders.default_dir()),
        #[cfg(desktop)]
        Choose | Relocate => {
            use tauri_plugin_dialog::DialogExt;
            let picker = app.clone();
            let picked = tauri::async_runtime::spawn_blocking(move || {
                picker
                    .dialog()
                    .file()
                    .set_title("깜빡함을 저장할 폴더 선택")
                    .blocking_pick_folder()
            })
            .await
            .map_err(|_| BUSY)?;
            let Some(path) = picked else { return Ok(None) };
            Some(path.into_path().map_err(|_| UNAVAILABLE)?)
        }
        #[cfg(mobile)]
        Choose | Relocate => return Err(UNAVAILABLE.into()),
    };
    run(app, move |_, state| {
        if action == Relocate && !state.vault.is_open() {
            return Err("깜빡함이 잠겼어요. 다시 열어 주세요.".into());
        }
        if action != Relocate && state.vault.is_open() {
            return Err("먼저 깜빡함을 잠가 주세요.".into());
        }
        let listing = if let Some(dir) = selected {
            let listing = folders.inspect(dir.clone());
            if let Some(error) = listing.error {
                return Err(error);
            }
            if action == Relocate {
                state.vault.relocate(&dir, || folders.remember(&dir))?;
                folders.inspect(dir)
            } else {
                folders.remember(&dir)?;
                listing
            }
        } else {
            folders.current()
        };
        state.directory = listing.folder.clone().filter(|_| listing.error.is_none());
        Ok(Some(listing))
    })
    .await
}

#[tauri::command]
pub async fn pick_import(app: AppHandle) -> Result<bool> {
    let picker = app.clone();
    let file = tauri::async_runtime::spawn_blocking(move || storage::pick(&picker))
        .await
        .map_err(|_| BUSY)?;
    run(app, move |_, state| {
        state.pending = file;
        Ok(state.pending.is_some())
    })
    .await
}

#[tauri::command]
pub async fn unlock(app: AppHandle, mode: String, name: String, password: String) -> Result<()> {
    let secret = Zeroizing::new(password);
    run(app, move |app, state| {
        if state.vault.is_open() {
            return Err("이미 열려 있는 깜빡함을 잠가 주세요.".into());
        }
        storage::unlock(
            app,
            state.directory.as_deref().ok_or(UNAVAILABLE)?,
            &mut state.vault,
            &mode,
            &name,
            &secret,
            state.pending.clone(),
        )?;
        state.pending = None;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn lock(app: AppHandle) -> Result<()> {
    run(app, |app, state| {
        state.lock(app);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn touch(app: AppHandle) -> Result<bool> {
    run(app, |_, state| Ok(state.vault.is_open())).await
}

#[tauri::command]
pub async fn list_entries(app: AppHandle) -> Result<Vec<Entry>> {
    run(app, |_, state| {
        let mut items = state.vault.list()?;
        // Keep secrets out of the list payload. Request a single detail on selection.
        for item in &mut items {
            item.password.zeroize();
            item.notes.zeroize();
            if item.category != "login" {
                item.username.zeroize();
                item.url.zeroize();
            }
        }
        Ok(items)
    })
    .await
}

#[tauri::command]
pub async fn details(app: AppHandle, id: String) -> Result<Entry> {
    run(app, move |_, state| state.vault.detail(&id)).await
}

#[tauri::command]
pub async fn save_entry(app: AppHandle, entry: Entry) -> Result<String> {
    run(app, move |_, state| state.vault.upsert(entry)).await
}

#[tauri::command]
pub async fn delete_entry(app: AppHandle, id: String) -> Result<()> {
    run(app, move |_, state| state.vault.delete(&id)).await
}

#[tauri::command]
pub async fn copy_field(app: AppHandle, id: String, field: String) -> Result<()> {
    run(app, move |app, state| {
        let entry = state.vault.detail(&id)?;
        let value = match field.as_str() {
            "username" => entry.username,
            "password" => entry.password,
            "url" => entry.url,
            "notes" => entry.notes,
            _ => return Err("복사할 항목이 없습니다.".into()),
        };
        let digest = Sha256::digest(value.as_bytes()).into();
        app.clipboard()
            .write_secret(value)
            .map_err(|_| "복사하지 못했습니다.")?;
        state.clipboard = Some((digest, Instant::now()));
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn export_vault(app: AppHandle) -> Result<bool> {
    let picker = app.clone();
    let destination = tauri::async_runtime::spawn_blocking(move || storage::destination(&picker))
        .await
        .map_err(|_| BUSY)?;
    let Some(target) = destination else {
        return Ok(false);
    };
    run(app, move |app, state| {
        storage::export(app, &state.vault, target)?;
        Ok(true)
    })
    .await
}

#[tauri::command]
pub fn generate_password() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%&*+-_?";
    let mut rng = rand::rng();
    loop {
        let value: String = (0..24)
            .map(|_| ALPHABET[rng.random_range(0..ALPHABET.len())] as char)
            .collect();
        if value.chars().any(|c| c.is_ascii_uppercase())
            && value.chars().any(|c| c.is_ascii_lowercase())
            && value.chars().any(|c| c.is_ascii_digit())
            && value.chars().any(|c| c.is_ascii_punctuation())
        {
            return value;
        }
    }
}

pub fn close(app: &AppHandle) {
    let handle = app.state::<Mutex<Session>>();
    if let Ok(mut state) = handle.lock() {
        state.lock(app);
    };
}
