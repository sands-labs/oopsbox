use super::{db, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;
use uuid::Uuid;

const INVALID: &str = "항목을 읽을 수 없습니다. 깜빡함을 다시 열어 주세요.";
const FAVORITE: &str = "Favorites";
const CATEGORIES: [(&str, &str); 3] = [
    ("card", "OopsBox:card"),
    ("identity", "OopsBox:identity"),
    ("note", "OopsBox:note"),
];

#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub username: String,
    pub password: String,
    pub url: String,
    pub notes: String,
    pub category: String,
    pub favorite: bool,
}

// OneKeePass exposes an opaque EntryFormData via serde. Project the fields
// OopsBox edits, retaining the rest (custom fields, attachments, auto-type,
// group, timestamps etc.) when submitting the full form back to the core.
#[derive(Serialize, Deserialize)]
struct Form {
    uuid: Uuid,
    title: String,
    notes: String,
    tags: Vec<String>,
    section_fields: HashMap<String, Vec<Field>>,
    #[serde(flatten)]
    metadata: Map<String, Value>,
}

#[derive(Serialize, Deserialize)]
struct Field {
    key: String,
    value: Option<String>,
    #[serde(flatten)]
    metadata: Map<String, Value>,
}

impl Form {
    fn from_core(form: db::EntryFormData) -> Result<Self> {
        serde_json::to_value(form)
            .and_then(serde_json::from_value)
            .map_err(|_| INVALID.into())
    }

    fn get(&mut self, name: &str) -> String {
        self.section_fields
            .values_mut()
            .flatten()
            .find(|field| field.key == name)
            .and_then(|field| field.value.take())
            .unwrap_or_default()
    }

    fn set(&mut self, name: &str, value: &str) -> Result<()> {
        if let Some(field) = self
            .section_fields
            .values_mut()
            .flatten()
            .find(|field| field.key == name)
        {
            field.value = Some(value.to_owned());
            if name == db::entry_keyvalue_key::PASSWORD {
                field.metadata.insert("protected".into(), Value::Bool(true));
            }
        } else if !value.is_empty() {
            return Err("이 항목의 사용자 지정 양식에는 해당 필드가 없습니다.".into());
        }
        Ok(())
    }
}

pub(super) fn entry_id(id: &str) -> Result<Uuid> {
    Uuid::parse_str(id).map_err(|_| INVALID.into())
}

fn existing(key: &str, id: &str) -> Result<Form> {
    let form = db::get_entry_form_data_by_id(key, &entry_id(id)?).map_err(|_| INVALID)?;
    Form::from_core(form)
}

pub(super) fn read(key: &str, id: &str) -> Result<Entry> {
    let mut form = existing(key, id)?;
    let category = CATEGORIES
        .iter()
        .find(|(_, tag)| form.tags.iter().any(|t| t == tag))
        .map_or("login", |(category, _)| *category);
    Ok(Entry {
        id: form.uuid.to_string(),
        username: form.get(db::entry_keyvalue_key::USER_NAME),
        password: form.get(db::entry_keyvalue_key::PASSWORD),
        url: form.get(db::entry_keyvalue_key::URL),
        title: form.title,
        notes: form.notes,
        category: category.to_owned(),
        favorite: form.tags.iter().any(|tag| tag == FAVORITE),
    })
}

pub(super) fn edited_form(key: &str, entry: &Entry) -> Result<(db::EntryFormData, String)> {
    if entry.title.trim().is_empty() {
        return Err("제목을 입력해 주세요.".into());
    }
    let mut form = if entry.id.is_empty() {
        let root = db::groups_summary_data(key).map_err(|_| INVALID)?.root_uuid;
        let template = Uuid::from_slice(db::entry_type_uuid::LOGIN).map_err(|_| INVALID)?;
        Form::from_core(
            db::new_entry_form_data_by_id(key, &template, Some(&root)).map_err(|_| INVALID)?,
        )?
    } else {
        existing(key, &entry.id)?
    };
    // Use standard KDBX fields for every OopsBox category so other clients
    // can display them without recognizing our optional category tags.
    form.title = entry.title.trim().to_owned();
    form.notes.clone_from(&entry.notes);
    form.set(db::entry_keyvalue_key::USER_NAME, &entry.username)?;
    form.set(db::entry_keyvalue_key::PASSWORD, &entry.password)?;
    form.set(db::entry_keyvalue_key::URL, &entry.url)?;
    form.tags
        .retain(|tag| tag != FAVORITE && !CATEGORIES.iter().any(|(_, value)| value == tag));
    if entry.favorite {
        form.tags.push(FAVORITE.into());
    }
    if entry.category != "login" {
        let (_, tag) = CATEGORIES
            .iter()
            .find(|(name, _)| *name == entry.category)
            .ok_or("지원하지 않는 분류입니다.")?;
        form.tags.push((*tag).into());
    }
    let id = form.uuid.to_string();
    let data = serde_json::to_value(form)
        .and_then(serde_json::from_value)
        .map_err(|_| INVALID)?;
    Ok((data, id))
}
