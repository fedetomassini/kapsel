use std::{collections::BTreeSet, path::Path};

use serde_json::{Map, Value};

pub fn parse_favorites(source: &str) -> Result<BTreeSet<String>, String> {
    let value: Value = serde_json::from_str(source.trim_start_matches('\u{feff}'))
        .map_err(|_| "Preferences contain invalid JSON.".to_owned())?;
    let object = value.as_object().ok_or("Preferences must be an object.")?;
    if let Some(version) = field(object, "SchemaVersion")?
        && !matches!(version.as_u64(), Some(1 | 2))
    {
        return Err("Unsupported preferences schema; only schemas 1 and 2 are supported.".into());
    }
    let keys = field(object, "FavoriteKeys")?
        .and_then(Value::as_array)
        .ok_or("Preferences must contain a FavoriteKeys array.")?;
    let mut favorites = BTreeSet::new();
    for key in keys {
        let key = key
            .as_str()
            .ok_or("FavoriteKeys must contain only strings.")?
            .trim();
        if !key.is_empty() {
            favorites.insert(key.to_lowercase());
        }
    }
    Ok(favorites)
}

fn field<'a>(object: &'a Map<String, Value>, name: &str) -> Result<Option<&'a Value>, String> {
    let mut matches = object
        .iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case(name));
    let found = matches.next().map(|(_, value)| value);
    if matches.next().is_some() {
        return Err(format!("Ambiguous preferences field: {name}."));
    }
    Ok(found)
}

/// Read only: never creates, upgrades, repairs or rewrites a preferences file.
pub fn read_favorites(path: &Path) -> Result<BTreeSet<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(source) => parse_favorites(&source),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(_) => Err("The preferences file could not be read.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_existing_schemas_bom_and_case_insensitive_keys() {
        for schema in ["", r#""SchemaVersion":1,"#, r#""SchemaVersion":2,"#] {
            let source = format!(
                "\u{feff}{{{schema}\"favoritekeys\":[\" 7Zip \",\"7zip\",\"\", \"Unknown\"]}}"
            );
            assert_eq!(
                parse_favorites(&source).unwrap(),
                BTreeSet::from(["7zip".into(), "unknown".into()])
            );
        }
    }

    #[test]
    fn rejects_damaged_future_or_ambiguous_preferences() {
        for source in [
            "invalid",
            "null",
            "[]",
            "{}",
            r#"{"FavoriteKeys":null}"#,
            r#"{"FavoriteKeys":["7zip",4]}"#,
            r#"{"FavoriteKeys":[],"SchemaVersion":3}"#,
            r#"{"FavoriteKeys":[],"SchemaVersion":null}"#,
            r#"{"FavoriteKeys":[],"SchemaVersion":"2"}"#,
            r#"{"FavoriteKeys":[],"favoritekeys":["7zip"]}"#,
        ] {
            assert!(parse_favorites(source).is_err(), "Accepted: {source}");
        }
    }

    #[test]
    fn reading_never_changes_valid_or_broken_files_and_missing_is_empty() {
        let root = std::env::temp_dir().join("opencode").join(format!(
            "kapsel-preferences-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("preferences.json");
        assert!(read_favorites(&path).unwrap().is_empty());
        assert!(!path.exists());
        for source in [
            r#"{"SchemaVersion":2,"FavoriteKeys":["7zip"],"Window":{"future":"keep"}}"#,
            "broken",
        ] {
            std::fs::write(&path, source).unwrap();
            let result = read_favorites(&path);
            assert_eq!(result.is_ok(), source.starts_with('{'));
            assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
