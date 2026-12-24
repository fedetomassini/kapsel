use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use url::Url;

/// One canonical catalog, preserving existing application keys and provider identifiers.
pub const BUNDLED_CATALOG: &str = include_str!("../../src/applications.json");

#[derive(Debug)]
pub struct Application {
    pub key: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub link: String,
    pub winget_id: Option<String>,
    pub choco_id: Option<String>,
    pub foss: bool,
}

#[derive(Deserialize)]
struct CatalogEntry {
    content: Option<String>,
    category: Option<String>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    link: String,
    winget: Option<String>,
    choco: Option<String>,
    #[serde(default)]
    foss: bool,
}

pub fn parse_catalog(source: &str) -> Result<Vec<Application>, String> {
    // The existing catalog is UTF-8 with a BOM, which serde_json does not consume.
    let entries: BTreeMap<String, CatalogEntry> =
        serde_json::from_str(source.trim_start_matches('\u{feff}'))
            .map_err(|error| format!("Cannot read catalog JSON: {error}"))?;
    let mut keys = BTreeSet::new();
    let mut applications = Vec::with_capacity(entries.len());
    for (key, entry) in entries {
        let key = key.trim().to_owned();
        if key.is_empty() || !keys.insert(key.to_lowercase()) {
            return Err(format!("Empty or duplicate catalog key: '{key}'"));
        }
        let name = entry
            .content
            .unwrap_or_else(|| key.clone())
            .trim()
            .to_owned();
        if name.is_empty() {
            return Err(format!("Catalog entry '{key}' has an empty display name"));
        }
        let category = entry.category.unwrap_or_default().trim().to_owned();
        let link = entry.link.trim().to_owned();
        if !link.is_empty() {
            let valid = Url::parse(&link)
                .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.has_host());
            if !valid {
                return Err(format!("Catalog entry '{key}' has an invalid official URL"));
            }
        }
        applications.push(Application {
            winget_id: package_identifier(entry.winget, &key)?,
            choco_id: package_identifier(entry.choco, &key)?,
            key,
            name,
            category: if category.is_empty() {
                "Uncategorized".into()
            } else {
                category
            },
            description: entry.description,
            link,
            foss: entry.foss,
        });
    }
    applications.sort_by_cached_key(|app| (app.name.to_lowercase(), app.key.clone()));
    Ok(applications)
}

fn package_identifier(value: Option<String>, key: &str) -> Result<Option<String>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    let id = value.trim();
    if id.is_empty() || id.eq_ignore_ascii_case("na") {
        return Ok(None);
    }
    if !id.as_bytes()[0].is_ascii_alphanumeric()
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._+-".contains(&byte))
    {
        return Err(format!(
            "Catalog entry '{key}' has an invalid package identifier"
        ));
    }
    Ok(Some(id.to_owned()))
}

#[derive(Default)]
pub struct CatalogFilter {
    pub query: String,
    pub category: Option<String>,
    pub foss_only: bool,
}

impl CatalogFilter {
    /// Return indices into the original snapshot; filtering never changes stable keys.
    pub fn matching_indices(&self, applications: &[Application]) -> Vec<usize> {
        let query = self.query.trim().to_lowercase();
        applications
            .iter()
            .enumerate()
            .filter(|(_, app)| {
                (!self.foss_only || app.foss)
                    && self
                        .category
                        .as_ref()
                        .is_none_or(|category| app.category.eq_ignore_ascii_case(category))
                    && (query.is_empty()
                        || [
                            app.key.as_str(),
                            &app.name,
                            &app.category,
                            &app.description,
                            app.winget_id.as_deref().unwrap_or_default(),
                            app.choco_id.as_deref().unwrap_or_default(),
                        ]
                        .iter()
                        .any(|field| field.to_lowercase().contains(&query)))
            })
            .map(|(index, _)| index)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_existing_bom_catalog_without_changing_keys_or_provider_ids() {
        let apps = parse_catalog(BUNDLED_CATALOG).unwrap();
        let raw: serde_json::Value =
            serde_json::from_str(BUNDLED_CATALOG.trim_start_matches('\u{feff}')).unwrap();
        assert_eq!(apps.len(), raw.as_object().unwrap().len());
        for app in &apps {
            let entry = &raw[&app.key];
            assert!(entry.is_object(), "Stable key was changed: {}", app.key);
            assert_eq!(app.name, entry["content"].as_str().unwrap());
        }
        let seven_zip = apps.iter().find(|app| app.key == "7zip").unwrap();
        assert_eq!(seven_zip.winget_id.as_deref(), Some("7zip.7zip"));
        assert_eq!(seven_zip.choco_id.as_deref(), Some("7zip"));
        assert!(seven_zip.foss);
    }

    #[test]
    fn chocolatey_targets_do_not_cross_winget_products() {
        let apps = parse_catalog(BUNDLED_CATALOG).unwrap();
        let mut targets = BTreeMap::new();
        for app in &apps {
            let (Some(choco), Some(winget)) = (&app.choco_id, &app.winget_id) else {
                continue;
            };
            if let Some(previous) = targets.insert(choco.to_ascii_lowercase(), winget) {
                assert!(
                    previous.eq_ignore_ascii_case(winget),
                    "Review shared Chocolatey target {choco}: {previous} and {winget}"
                );
            }
        }
        assert_eq!(targets["procmon"], "Microsoft.Sysinternals.ProcessMonitor");
        assert_eq!(targets["procexp"], "Microsoft.Sysinternals.ProcessExplorer");
    }

    #[test]
    fn preserves_legacy_defaults_and_normalizes_unavailable_providers() {
        let apps =
            parse_catalog(r#"{" app ":{"category":" ","winget":" NA ","choco":""}}"#).unwrap();
        let app = &apps[0];
        assert_eq!(app.key, "app");
        assert_eq!(app.name, "app");
        assert_eq!(app.category, "Uncategorized");
        assert!(app.winget_id.is_none() && app.choco_id.is_none());
        assert!(!app.foss);
    }

    #[test]
    fn rejects_malformed_or_unsafe_catalog_entries() {
        for source in [
            r#"{"app":null}"#,
            r#"{" ":{}}"#,
            r#"{"App":{},"app":{}}"#,
            r#"{"app":{}," app ":{}}"#,
            r#"{"app":{"content":" "}}"#,
            r#"{"app":{"foss":"true"}}"#,
            r#"{"app":{"winget":"id;shutdown"}}"#,
            r#"{"app":{"choco":"--help"}}"#,
            r#"{"app":{"winget":"foo bar"}}"#,
            r#"{"app":{"link":"file:///C:/secret"}}"#,
            r#"{"app":{"link":"not-a-url"}}"#,
        ] {
            assert!(parse_catalog(source).is_err(), "Accepted: {source}");
        }
    }

    #[test]
    fn searches_literals_and_combines_category_and_foss_filters() {
        let apps = parse_catalog(
            r#"{
                "alpha":{"content":"Editor [A]+","category":"Tools","winget":"Vendor.Alpha","foss":true},
                "beta":{"content":"Other","category":"Tools","description":"Editor","choco":"beta"},
                "gamma":{"content":"Third","category":"Games","foss":true}
            }"#,
        ).unwrap();
        for query in [" [a]+ ", "VENDOR.ALPHA", "alpha"] {
            let filter = CatalogFilter {
                query: query.into(),
                ..Default::default()
            };
            let found = filter.matching_indices(&apps);
            assert_eq!(found.len(), 1);
            assert_eq!(apps[found[0]].key, "alpha");
        }
        let filter = CatalogFilter {
            query: "editor".into(),
            category: Some("tools".into()),
            foss_only: true,
        };
        let found = filter.matching_indices(&apps);
        assert_eq!(found.len(), 1);
        assert_eq!(apps[found[0]].key, "alpha");
        assert!(
            CatalogFilter {
                query: "absent".into(),
                ..Default::default()
            }
            .matching_indices(&apps)
            .is_empty()
        );
    }
}
