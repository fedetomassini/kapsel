use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use url::Url;

/// One canonical catalog, preserving existing application keys and provider identifiers.
pub const BUNDLED_CATALOG: &str = include_str!("../../src/applications.json");

// Retired keys remain reserved so an old favorite can never select a different product.
pub const LEGACY_KEYS: &[(&str, &str)] = &[
    ("gog", "goggalaxy"),
    ("golang", "go"),
    ("heroiclauncher", "heroic"),
    ("jetbrains", "jetbrainstoolbox"),
    ("matrix", "element"),
    ("notepadplus", "notepadplusplus"),
    ("OVirtualBox", "virtualbox"),
    ("processexplorer", "processxp"),
];

pub(crate) fn canonical_key(key: &str) -> &str {
    let key = key.trim();
    LEGACY_KEYS
        .iter()
        .find_map(|&(old, current)| old.eq_ignore_ascii_case(key).then_some(current))
        .unwrap_or(key)
}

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
    // Direct BTreeMap deserialization would silently replace duplicate package targets.
    let document = crate::preferences::parse_json(source)
        .map_err(|_| "Catalog contains invalid JSON or duplicate properties.".to_owned())?;
    let entries: BTreeMap<String, CatalogEntry> = serde_json::from_value(document)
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

impl Application {
    fn search_fields(&self) -> [&str; 6] {
        [
            &self.key,
            &self.name,
            &self.category,
            &self.description,
            self.winget_id.as_deref().unwrap_or_default(),
            self.choco_id.as_deref().unwrap_or_default(),
        ]
    }
}

/// The desktop catalog is immutable. Build the lowercase fields only on the first search.
pub struct SearchCatalog {
    apps: Vec<Application>,
    fields: std::sync::OnceLock<Vec<[String; 6]>>,
}

impl SearchCatalog {
    pub fn new(apps: Vec<Application>) -> Self {
        Self {
            apps,
            fields: Default::default(),
        }
    }

    pub fn cache_bytes(&self) -> usize {
        self.fields.get().map_or(0, |fields| {
            fields.capacity() * std::mem::size_of::<[String; 6]>()
                + fields.iter().flatten().map(String::capacity).sum::<usize>()
        })
    }

    pub fn clear_cache(&mut self) {
        self.fields.take();
    }

    pub fn matching_indices(&self, filter: &CatalogFilter) -> Vec<usize> {
        self.search(filter, true)
    }

    pub fn search(&self, filter: &CatalogFilter, include_descriptions: bool) -> Vec<usize> {
        filter.select(&self.apps, |i, query| {
            let fields = self.fields.get_or_init(|| {
                self.apps
                    .iter()
                    .map(|app| app.search_fields().map(str::to_lowercase))
                    .collect()
            });
            // The description is the fourth field; both provider IDs remain searchable.
            fields[i]
                .iter()
                .enumerate()
                .any(|(index, s)| (include_descriptions || index != 3) && s.contains(query))
        })
    }
}

impl std::ops::Deref for SearchCatalog {
    type Target = [Application];
    fn deref(&self) -> &Self::Target {
        &self.apps
    }
}

impl CatalogFilter {
    /// Return indices into the original snapshot; filtering never changes stable keys.
    pub fn matching_indices(&self, applications: &[Application]) -> Vec<usize> {
        self.select(applications, |i, query| {
            applications[i]
                .search_fields()
                .iter()
                .any(|field| field.to_lowercase().contains(query))
        })
    }

    fn select(
        &self,
        applications: &[Application],
        matches: impl Fn(usize, &str) -> bool,
    ) -> Vec<usize> {
        let query = self.query.trim().to_lowercase();
        applications
            .iter()
            .enumerate()
            .filter(|(index, app)| {
                (!self.foss_only || app.foss)
                    && self
                        .category
                        .as_ref()
                        .is_none_or(|category| app.category.eq_ignore_ascii_case(category))
                    && (query.is_empty() || matches(*index, &query))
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
            r#"{"app":{"winget":"One"},"app":{"winget":"Two"}}"#,
            r#"{"app":{"choco":"one","choco":"two"}}"#,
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
    fn cached_search_preserves_field_boundaries_unicode_and_filters() {
        let mut apps=SearchCatalog::new(parse_catalog(r#"{"abc":{"content":"Éditeur","category":"Tools","winget":"Vendor.Editor","foss":true},"abc2":{"category":"Tools","choco":"other"}}"#).unwrap());
        assert_eq!(apps.matching_indices(&CatalogFilter::default()), [0, 1]);
        assert_eq!(apps.cache_bytes(), 0);
        let search = CatalogFilter {
            query: "éditeur".into(),
            ..Default::default()
        };
        let matches = apps.matching_indices(&search);
        assert!(apps.cache_bytes() > 0);
        apps.clear_cache();
        assert_eq!(apps.cache_bytes(), 0);
        assert_eq!(apps.matching_indices(&search), matches);
        for query in [
            "céd",
            "ÉDIT",
            " other ",
            "vendor.editor",
            "abc",
            "tools",
            "",
        ] {
            for foss_only in [true, false] {
                let filter = CatalogFilter {
                    query: query.into(),
                    category: Some("tools".into()),
                    foss_only,
                };
                assert_eq!(
                    apps.matching_indices(&filter),
                    filter.matching_indices(&apps)
                );
            }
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
