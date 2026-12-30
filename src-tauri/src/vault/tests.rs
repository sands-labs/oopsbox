use super::*;

const PASS: &str = "깜빡함 round trip 12345";

fn sample() -> Entry {
    Entry {
        id: String::new(),
        title: "개인 이메일".into(),
        username: "desktop@example.invalid".into(),
        password: "Sène&<test-only>🗝️".into(),
        url: "https://example.invalid/?a=1&b=2".into(),
        notes: "첫째 줄\n둘째 줄".into(),
        category: "login".into(),
        favorite: true,
    }
}

#[test]
fn master_password_requires_four_code_points_and_rejects_blank_input() -> Result<()> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("invalid.kdbx");
    let mut vault = Vault::default();
    for password in ["", "123", "가나🔒", "    "] {
        assert!(vault.create(&path, password).is_err());
        assert!(!path.exists());
        assert!(!vault.is_open());
    }
    for (name, password) in [("pin.kdbx", "0427"), ("korean.kdbx", "가나다라")] {
        let path = dir.path().join(name);
        vault.create(&path, password)?;
        vault.lock();
        vault.open(&path, password)?;
        assert!(vault.is_open());
        vault.lock();
    }
    Ok(())
}

#[test]
fn create_edit_delete_reopen_and_backup() -> Result<()> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("한글.kdbx");
    let backup = dir.path().join("copy.kdbx");
    let mut vault = Vault::default();
    vault.create(&path, PASS)?;
    assert!(vault.create(&path, PASS).is_err());
    assert!(vault.list()?.is_empty());
    let id = vault.upsert(sample())?;
    vault.backup(&backup)?;
    assert!(vault.backup(&backup).is_err());
    assert_eq!(fs::read(&backup).unwrap(), fs::read(&path).unwrap());
    vault.lock();
    assert!(!vault.is_open());
    assert!(vault.detail(&id).is_err());
    assert!(vault.open(&path, "wrong password").is_err());
    assert!(!vault.is_open());
    vault.open(&path, PASS)?;
    let mut item = vault.detail(&id)?;
    assert!(item.favorite);
    assert_eq!(item.title, sample().title);
    assert_eq!(item.username, sample().username);
    assert_eq!(item.password, sample().password);
    assert_eq!(item.notes, sample().notes);
    assert_eq!(item.url, sample().url);
    item.category = "note".into();
    item.favorite = false;
    item.notes = "수정 후".into();
    assert_eq!(vault.upsert(item)?, id);
    vault.lock();
    vault.open(&path, PASS)?;
    let current = vault.detail(&id)?;
    assert!(!current.favorite);
    assert_eq!(current.category, "note");
    assert_eq!(current.notes, "수정 후");
    vault.delete(&id)?;
    vault.lock();
    vault.open(&path, PASS)?;
    assert!(vault.list()?.is_empty());
    vault.open(&backup, PASS)?;
    assert_eq!(vault.detail(&id)?.category, "login");
    Ok(())
}

#[test]
fn reopen_and_edit_after_moving_portable_folder() -> Result<()> {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("OopsBox Portable");
    let moved = dir.path().join("이동한 폴더");
    let relative = Path::new("Data/vaults/개인 깜빡함.kdbx");
    let mut vault = Vault::default();
    vault.create(&original.join(relative), PASS)?;
    let id = vault.upsert(sample())?;
    vault.lock();

    fs::rename(&original, &moved).unwrap();
    let path = moved.join(relative);
    vault.open(&path, PASS)?;
    let mut item = vault.detail(&id)?;
    assert_eq!(item.password, sample().password);
    item.title = "이동 후 저장".into();
    vault.upsert(item)?;
    vault.lock();
    vault.open(&path, PASS)?;
    assert_eq!(vault.detail(&id)?.title, "이동 후 저장");
    assert!(!original.exists());
    Ok(())
}

#[test]
fn relocate_preserves_original_and_edits_only_the_new_copy() -> Result<()> {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("개인 기록.kdbx");
    let folder = dir.path().join("새 저장 위치");
    let target = folder.join("개인 기록.kdbx");
    let mut vault = Vault::default();
    vault.create(&source, PASS)?;
    let id = vault.upsert(sample())?;
    let original = fs::read(&source).unwrap();
    let mut remembered = false;
    vault.relocate(&folder, || {
        assert_eq!(fs::read(&target).unwrap(), original);
        remembered = true;
        Ok(())
    })?;
    assert!(remembered);
    let mut item = vault.detail(&id)?;
    item.title = "새 폴더에서 수정".into();
    vault.upsert(item)?;
    vault.lock();
    assert_eq!(fs::read(&source).unwrap(), original);
    vault.open(&target, PASS)?;
    assert_eq!(vault.detail(&id)?.title, "새 폴더에서 수정");
    Ok(())
}

#[test]
fn relocate_rejects_conflicts_before_saving_the_location() -> Result<()> {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("personal.kdbx");
    let folder = dir.path().join("other");
    let target = folder.join("personal.kdbx");
    let mut vault = Vault::default();
    let unexpected = || -> Result<()> { panic!("must not change location") };
    assert_eq!(vault.relocate(&folder, unexpected).unwrap_err(), LOCKED);
    vault.create(&source, PASS)?;
    let original = fs::read(&source).unwrap();
    fs::create_dir(&folder).unwrap();
    for path in [&source, &target] {
        let _lock = writer_lock(path)?;
        assert!(vault.relocate(&folder, unexpected).is_err());
        assert!(!target.exists());
    }
    fs::write(&target, b"existing file").unwrap();
    assert_eq!(vault.relocate(&folder, unexpected).unwrap_err(), EXISTS);
    assert_eq!(fs::read(&target).unwrap(), b"existing file");
    assert_eq!(fs::read(&source).unwrap(), original);
    Ok(())
}

#[test]
fn failed_location_setting_keeps_copy_and_continues_writing_to_source() -> Result<()> {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("personal.kdbx");
    let folder = dir.path().join("other");
    let target = folder.join("personal.kdbx");
    let mut vault = Vault::default();
    vault.create(&source, PASS)?;
    let original = fs::read(&source).unwrap();
    let error = vault
        .relocate(&folder, || Err("settings".into()))
        .unwrap_err();
    assert!(error.contains("암호화된 사본"));
    assert_eq!(fs::read(&source).unwrap(), original);
    let id = vault.upsert(sample())?;
    vault.lock();
    assert_eq!(fs::read(&target).unwrap(), original);
    vault.open(&source, PASS)?;
    assert_eq!(vault.detail(&id)?.title, sample().title);
    Ok(())
}

#[test]
fn categories_keep_distinct_ids_and_allow_notes_without_passwords() -> Result<()> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("categories.kdbx");
    let mut vault = Vault::default();
    vault.create(&path, PASS)?;
    let mut items = Vec::new();
    for category in ["login", "card", "identity", "note"] {
        let mut item = sample();
        item.category = category.to_owned();
        if category == "note" {
            item.username.clear();
            item.password.clear();
            item.url.clear();
        }
        items.push((vault.upsert(item.clone())?, item));
    }
    let bytes = fs::read(&path).unwrap();
    let mut invalid = sample();
    invalid.category = "unknown".into();
    assert!(vault.upsert(invalid).is_err());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    vault.lock();
    vault.open(&path, PASS)?;
    assert_eq!(vault.list()?.len(), items.len());
    for (id, item) in items {
        let saved = vault.detail(&id)?;
        assert_eq!(saved.category, item.category);
        assert_eq!(saved.password, item.password);
        assert_eq!(saved.notes, item.notes);
    }
    Ok(())
}

#[test]
fn changed_files_and_concurrent_writes_are_rejected() -> Result<()> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shared.kdbx");
    let mut first = Vault::default();
    let mut second = Vault::default();
    first.create(&path, PASS)?;
    second.open(&path, PASS)?;
    let lock = writer_lock(&path)?;
    assert!(first.upsert(sample()).is_err());
    drop(lock);
    assert!(first.list()?.is_empty());
    first.upsert(sample())?;
    let mut bytes = fs::read(&path).unwrap();
    assert_eq!(second.upsert(sample()).unwrap_err(), CHANGED);
    assert!(second.backup(&dir.path().join("stale.kdbx")).is_err());
    let folder = dir.path().join("relocated");
    assert_eq!(
        second.relocate(&folder, || unreachable!()).unwrap_err(),
        CHANGED
    );
    assert!(!folder.join("shared.kdbx").exists());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    first.lock();
    second.lock();
    let index = bytes.len() - 48;
    bytes[index] ^= 1;
    fs::write(&path, &bytes).unwrap();
    assert!(first.open(&path, PASS).is_err());
    assert!(!first.is_open());
    assert_eq!(fs::read(path).unwrap(), bytes);
    Ok(())
}
