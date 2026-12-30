use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use crate::packages::Provider;
use serde_json::{Map, Value};

mod storage;
pub use storage::{load, path};

pub const MIN_WIDTH: i32 = 940;
pub const MIN_HEIGHT: i32 = 480;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct WindowRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct WindowState {
    #[serde(flatten)]
    pub bounds: WindowRect,
    pub maximized: bool,
}

impl WindowState {
    pub fn valid(self) -> bool {
        (-20_000..=20_000).contains(&self.bounds.left)
            && (-20_000..=20_000).contains(&self.bounds.top)
            && (800..=20_000).contains(&self.bounds.width)
            && (MIN_HEIGHT..=20_000).contains(&self.bounds.height)
    }

    /// Recover partially off-screen bounds; reject disconnected displays and undersized screens.
    pub fn restore(self, displays: &[WindowRect]) -> Option<Self> {
        if !self.valid() {
            return None;
        }
        let area = |screen: &WindowRect| {
            let width = (self.bounds.left + self.bounds.width).min(screen.left + screen.width)
                - self.bounds.left.max(screen.left);
            let height = (self.bounds.top + self.bounds.height).min(screen.top + screen.height)
                - self.bounds.top.max(screen.top);
            i64::from(width.max(0)) * i64::from(height.max(0))
        };
        let screen = displays
            .iter()
            .filter(|screen| {
                screen.width >= MIN_WIDTH && screen.height >= MIN_HEIGHT && area(screen) > 0
            })
            .max_by_key(|screen| area(screen))?;
        let width = self.bounds.width.clamp(MIN_WIDTH, screen.width);
        let height = self.bounds.height.clamp(MIN_HEIGHT, screen.height);
        Some(Self {
            bounds: WindowRect {
                left: self
                    .bounds
                    .left
                    .clamp(screen.left, screen.left + screen.width - width),
                top: self
                    .bounds
                    .top
                    .clamp(screen.top, screen.top + screen.height - height),
                width,
                height,
            },
            maximized: self.maximized,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StartupPage {
    #[default]
    All,
    Favorites,
    Installed,
    Updates,
}

impl StartupPage {
    pub const OPTIONS: [Self; 4] = [Self::All, Self::Favorites, Self::Installed, Self::Updates];

    pub fn name(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Favorites => "Favorites",
            Self::Installed => "Installed",
            Self::Updates => "Updates",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    Compact,
    #[default]
    Default,
    Comfortable,
}

impl Density {
    pub const OPTIONS: [Self; 3] = [Self::Compact, Self::Default, Self::Comfortable];

    pub fn name(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Default => "Default",
            Self::Comfortable => "Comfortable",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogFlag {
    Icons,
    FavoritesFirst,
    HideUnsupported,
    CategoryCounts,
    FossLabel,
    InstalledIndicator,
    PackageIds,
    SearchDescriptions,
    StartupFossOnly,
    RememberLastCategory,
    RememberLastSearch,
    CheckProviderOnStartup,
    ReducedMotion,
    ActivityAutoScroll,
    ActivityTimestamps,
    ReopenActivityOnFailure,
}

impl CatalogFlag {
    pub const ALL: [Self; 16] = [
        Self::Icons,
        Self::FavoritesFirst,
        Self::HideUnsupported,
        Self::CategoryCounts,
        Self::FossLabel,
        Self::InstalledIndicator,
        Self::PackageIds,
        Self::SearchDescriptions,
        Self::StartupFossOnly,
        Self::RememberLastCategory,
        Self::RememberLastSearch,
        Self::CheckProviderOnStartup,
        Self::ReducedMotion,
        Self::ActivityAutoScroll,
        Self::ActivityTimestamps,
        Self::ReopenActivityOnFailure,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Icons => "ShowApplicationIcons",
            Self::FavoritesFirst => "FavoritesFirst",
            Self::HideUnsupported => "HideUnsupported",
            Self::CategoryCounts => "ShowCategoryCounts",
            Self::FossLabel => "ShowFossLabel",
            Self::InstalledIndicator => "ShowInstalledIndicator",
            Self::PackageIds => "ShowPackageIds",
            Self::SearchDescriptions => "SearchDescriptions",
            Self::StartupFossOnly => "StartupFossOnly",
            Self::RememberLastCategory => "RememberLastCategory",
            Self::RememberLastSearch => "RememberLastSearch",
            Self::CheckProviderOnStartup => "CheckProviderOnStartup",
            Self::ReducedMotion => "ReducedMotion",
            Self::ActivityAutoScroll => "ActivityAutoScroll",
            Self::ActivityTimestamps => "ActivityTimestamps",
            Self::ReopenActivityOnFailure => "ReopenActivityOnFailure",
        }
    }

    pub fn default_enabled(self) -> bool {
        matches!(
            self,
            Self::Icons
                | Self::CategoryCounts
                | Self::FossLabel
                | Self::InstalledIndicator
                | Self::SearchDescriptions
                | Self::CheckProviderOnStartup
                | Self::ActivityAutoScroll
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

impl SortOrder {
    pub const OPTIONS: [Self; 2] = [Self::Ascending, Self::Descending];
    pub fn name(self) -> &'static str {
        match self {
            Self::Ascending => "A–Z",
            Self::Descending => "Z–A",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidebarWidth {
    Compact,
    #[default]
    Default,
    Wide,
}

impl SidebarWidth {
    pub const OPTIONS: [Self; 3] = [Self::Compact, Self::Default, Self::Wide];
    pub fn name(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Default => "Default",
            Self::Wide => "Wide",
        }
    }
    pub fn pixels(self) -> f32 {
        match self {
            Self::Compact => 200.,
            Self::Default => 224.,
            Self::Wide => 252.,
        }
    }
}

pub const RETENTION_DAY_OPTIONS: [u64; 5] = [7, 14, 30, 60, 90];

#[derive(Clone)]
pub struct Preferences {
    pub favorites: BTreeSet<String>,
    pub provider: Option<Provider>,
    pub window: Option<WindowState>,
    document: Map<String, Value>,
    source: Option<Vec<u8>>,
    path: PathBuf,
}

impl Preferences {
    pub fn density(&self) -> Density {
        let name = field(&self.document, "CatalogDensity")
            .ok()
            .flatten()
            .and_then(Value::as_str);
        Density::OPTIONS
            .into_iter()
            .find(|option| name.is_some_and(|s| s.eq_ignore_ascii_case(option.name())))
            .unwrap_or_default()
    }

    pub fn set_density(&mut self, density: Density) {
        set_field(&mut self.document, "CatalogDensity", density.name().into());
    }

    pub fn catalog_flag(&self, flag: CatalogFlag) -> bool {
        self.flag(flag.key(), flag.default_enabled())
    }

    pub fn set_catalog_flag(&mut self, flag: CatalogFlag, enabled: bool) {
        set_field(&mut self.document, flag.key(), enabled.into());
        if !enabled {
            match flag {
                CatalogFlag::RememberLastSearch => self.set_last_search(""),
                CatalogFlag::RememberLastCategory => self.set_last_category(None),
                _ => {}
            }
        }
    }

    pub fn sort_order(&self) -> SortOrder {
        let name = field(&self.document, "CatalogSort")
            .ok()
            .flatten()
            .and_then(Value::as_str);
        SortOrder::OPTIONS
            .into_iter()
            .find(|option| name.is_some_and(|s| s.eq_ignore_ascii_case(&format!("{option:?}"))))
            .unwrap_or_default()
    }

    pub fn set_sort_order(&mut self, order: SortOrder) {
        set_field(
            &mut self.document,
            "CatalogSort",
            format!("{order:?}").into(),
        );
    }

    pub fn sidebar_width(&self) -> SidebarWidth {
        let name = field(&self.document, "SidebarWidth")
            .ok()
            .flatten()
            .and_then(Value::as_str);
        SidebarWidth::OPTIONS
            .into_iter()
            .find(|option| name.is_some_and(|s| s.eq_ignore_ascii_case(option.name())))
            .unwrap_or_default()
    }

    pub fn set_sidebar_width(&mut self, width: SidebarWidth) {
        set_field(&mut self.document, "SidebarWidth", width.name().into());
    }

    pub fn retention_days(&self) -> u64 {
        let days = field(&self.document, "LogRetentionDays")
            .ok()
            .flatten()
            .and_then(Value::as_u64);
        days.filter(|days| RETENTION_DAY_OPTIONS.contains(days))
            .unwrap_or(30)
    }

    pub fn set_retention_days(&mut self, days: u64) {
        if RETENTION_DAY_OPTIONS.contains(&days) {
            set_field(&mut self.document, "LogRetentionDays", days.into());
        }
    }

    pub fn last_category(&self) -> Option<String> {
        field(&self.document, "LastCategory")
            .ok()
            .flatten()
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    }

    pub fn set_last_category(&mut self, category: Option<&str>) {
        let value = category.map(str::trim).filter(|value| !value.is_empty());
        if let Some(value) = value {
            set_field(&mut self.document, "LastCategory", value.into());
        } else {
            remove_field(&mut self.document, "LastCategory");
        }
    }

    pub fn last_search(&self) -> Option<String> {
        field(&self.document, "LastSearch")
            .ok()
            .flatten()
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    }

    pub fn set_last_search(&mut self, query: &str) {
        if query.is_empty() {
            remove_field(&mut self.document, "LastSearch");
        } else {
            set_field(&mut self.document, "LastSearch", query.into());
        }
    }

    pub fn appearance(&self) -> (&str, &str) {
        let read = |key| {
            field(&self.document, key)
                .ok()
                .flatten()
                .and_then(Value::as_str)
                .unwrap_or_default()
        };
        (read("ColorTheme"), read("ColorMode"))
    }

    pub fn set_appearance(&mut self, scheme: &str, mode: &str) {
        set_field(&mut self.document, "ColorTheme", scheme.into());
        set_field(&mut self.document, "ColorMode", mode.into());
    }

    pub fn startup_page(&self) -> StartupPage {
        let name = field(&self.document, "StartupPage")
            .ok()
            .flatten()
            .and_then(Value::as_str);
        StartupPage::OPTIONS
            .into_iter()
            .find(|page| name.is_some_and(|s| s.eq_ignore_ascii_case(page.name())))
            .unwrap_or_default()
    }

    pub fn set_startup_page(&mut self, page: StartupPage) {
        set_field(&mut self.document, "StartupPage", page.name().into());
    }

    fn flag(&self, key: &str, default: bool) -> bool {
        field(&self.document, key)
            .ok()
            .flatten()
            .and_then(Value::as_bool)
            .unwrap_or(default)
    }

    pub fn focus_search_on_startup(&self) -> bool {
        self.flag("FocusSearchOnStartup", true)
    }

    pub fn set_focus_search_on_startup(&mut self, enabled: bool) {
        set_field(&mut self.document, "FocusSearchOnStartup", enabled.into());
    }

    pub fn show_details_on_startup(&self) -> bool {
        self.flag("ShowDetailsOnStartup", true)
    }

    pub fn set_show_details_on_startup(&mut self, enabled: bool) {
        set_field(&mut self.document, "ShowDetailsOnStartup", enabled.into());
    }

    pub fn remember_window(&self) -> bool {
        self.flag("RememberWindow", true)
    }

    pub fn set_remember_window(&mut self, enabled: bool) {
        set_field(&mut self.document, "RememberWindow", enabled.into());
    }

    pub fn word_wrap(&self) -> bool {
        self.flag("ActivityWordWrap", false)
    }

    pub fn set_word_wrap(&mut self, enabled: bool) {
        set_field(&mut self.document, "ActivityWordWrap", enabled.into());
    }

    /// Change only the requested key; retain spelling, order and duplicates of unrelated entries.
    pub fn set_favorite(&mut self, key: &str, enabled: bool) {
        let key = crate::catalog::canonical_key(key);
        let normalized = key.to_lowercase();
        if normalized.is_empty() || self.favorites.contains(&normalized) == enabled {
            return;
        }
        let mut keys = field(&self.document, "FavoriteKeys")
            .expect("validated preferences")
            .and_then(Value::as_array)
            .expect("validated favorite array")
            .clone();
        if enabled {
            keys.push(Value::String(key.to_owned()));
            self.favorites.insert(normalized);
        } else {
            keys.retain(|value| {
                let stored = value.as_str().expect("validated favorite key");
                crate::catalog::canonical_key(stored).to_lowercase() != normalized
            });
            self.favorites.remove(&normalized);
        }
        set_field(&mut self.document, "FavoriteKeys", Value::Array(keys));
    }

    pub fn save(&self, provider: Provider, window: Option<WindowState>) -> Result<(), String> {
        self.save_snapshot(provider, window).map(|_| ())
    }

    /// Retain the exact committed snapshot if an update handoff fails and the app must remain open.
    pub fn save_snapshot(
        &self,
        provider: Provider,
        window: Option<WindowState>,
    ) -> Result<Self, String> {
        storage::save(self, provider, window)
    }
}

pub fn parse_favorites(source: &str) -> Result<BTreeSet<String>, String> {
    let value = parse_json(source)?;
    let object = value.as_object().ok_or("Preferences must be an object.")?;
    favorites(object)
}

fn favorites(object: &Map<String, Value>) -> Result<BTreeSet<String>, String> {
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
            favorites.insert(crate::catalog::canonical_key(key).to_lowercase());
        }
    }
    Ok(favorites)
}

fn window_state(value: Option<&Value>) -> Result<Option<WindowState>, String> {
    let Some(object) = value.and_then(Value::as_object) else {
        return Ok(None);
    };
    let number = |name| -> Result<Option<i32>, String> {
        Ok(field(object, name)?
            .and_then(Value::as_i64)
            .and_then(|n| n.try_into().ok()))
    };
    let (left, top, width, height) = (
        number("Left")?,
        number("Top")?,
        number("Width")?,
        number("Height")?,
    );
    let maximized = field(object, "Maximized")?;
    let Some(maximized) = maximized.map_or(Some(false), Value::as_bool) else {
        return Ok(None);
    };
    Ok(match (left, top, width, height) {
        (Some(left), Some(top), Some(width), Some(height)) => {
            let state = WindowState {
                bounds: WindowRect {
                    left,
                    top,
                    width,
                    height,
                },
                maximized,
            };
            state.valid().then_some(state)
        }
        _ => None,
    })
}

fn set_field(object: &mut Map<String, Value>, name: &str, value: Value) {
    let key = object
        .keys()
        .find(|key| key.eq_ignore_ascii_case(name))
        .cloned()
        .unwrap_or_else(|| name.into());
    object.insert(key, value);
}

fn remove_field(object: &mut Map<String, Value>, name: &str) {
    if let Some(key) = object
        .keys()
        .find(|key| key.eq_ignore_ascii_case(name))
        .cloned()
    {
        object.remove(&key);
    }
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

// Reject duplicate JSON properties recursively: rewriting ambiguous input could lose user data.
pub(crate) fn parse_json(source: &str) -> Result<Value, String> {
    use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
    struct Unique(Value);
    impl<'de> Deserialize<'de> for Unique {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            struct JsonVisitor;
            impl<'de> Visitor<'de> for JsonVisitor {
                type Value = Unique;
                fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                    formatter.write_str("JSON without duplicate properties")
                }
                fn visit_unit<E: de::Error>(self) -> Result<Unique, E> {
                    Ok(Unique(Value::Null))
                }
                fn visit_bool<E: de::Error>(self, value: bool) -> Result<Unique, E> {
                    Ok(Unique(value.into()))
                }
                fn visit_i64<E: de::Error>(self, value: i64) -> Result<Unique, E> {
                    Ok(Unique(value.into()))
                }
                fn visit_u64<E: de::Error>(self, value: u64) -> Result<Unique, E> {
                    Ok(Unique(value.into()))
                }
                fn visit_f64<E: de::Error>(self, value: f64) -> Result<Unique, E> {
                    serde_json::Number::from_f64(value)
                        .map(Value::Number)
                        .map(Unique)
                        .ok_or_else(|| E::custom("Invalid number"))
                }
                fn visit_str<E: de::Error>(self, value: &str) -> Result<Unique, E> {
                    Ok(Unique(value.into()))
                }
                fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Unique, M::Error> {
                    let mut object = Map::new();
                    while let Some((key, Unique(value))) = map.next_entry::<String, Unique>()? {
                        if object.insert(key, value).is_some() {
                            return Err(de::Error::custom("Duplicate JSON property"));
                        }
                    }
                    Ok(Unique(Value::Object(object)))
                }
                fn visit_seq<S: SeqAccess<'de>>(self, mut sequence: S) -> Result<Unique, S::Error> {
                    let mut values = Vec::new();
                    while let Some(Unique(value)) = sequence.next_element()? {
                        values.push(value);
                    }
                    Ok(Unique(Value::Array(values)))
                }
            }
            deserializer.deserialize_any(JsonVisitor)
        }
    }
    serde_json::from_str::<Unique>(source.trim_start_matches('\u{feff}'))
        .map(|Unique(value)| value)
        .map_err(|_| "Preferences contain invalid JSON or duplicate properties.".into())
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
            r#"{"FavoriteKeys":[],"FavoriteKeys":["7zip"]}"#,
            r#"{"FavoriteKeys":[],"Future":{"same":1,"same":2}}"#,
        ] {
            assert!(parse_favorites(source).is_err(), "Accepted: {source}");
        }
    }

    #[test]
    fn restores_bounds_on_current_displays_and_rejects_disconnected_or_invalid_placements() {
        let displays = [
            WindowRect {
                left: -1920,
                top: 0,
                width: 1920,
                height: 1080,
            },
            WindowRect {
                left: 0,
                top: 0,
                width: 1920,
                height: 1080,
            },
        ];
        let original = WindowState {
            bounds: WindowRect {
                left: -1700,
                top: 50,
                width: 1280,
                height: 800,
            },
            maximized: true,
        };
        assert_eq!(original.restore(&displays), Some(original));
        let partial = WindowState {
            bounds: WindowRect {
                left: -100,
                top: -300,
                width: 800,
                height: 600,
            },
            maximized: false,
        };
        let restored = partial.restore(&displays).unwrap();
        let mut short = partial;
        short.bounds.height = 400;
        assert!(short.restore(&displays).is_none());
        short.bounds.height = MIN_HEIGHT;
        assert_eq!(short.restore(&displays).unwrap().bounds.height, MIN_HEIGHT);
        assert_eq!(
            restored.bounds,
            WindowRect {
                left: 0,
                top: 0,
                width: MIN_WIDTH,
                height: 600
            }
        );
        let disconnected = WindowState {
            bounds: WindowRect {
                left: 15000,
                ..original.bounds
            },
            ..original
        };
        assert!(disconnected.restore(&displays).is_none());
        let invalid = WindowState {
            bounds: WindowRect {
                width: i32::MAX,
                ..original.bounds
            },
            ..original
        };
        assert!(invalid.restore(&displays).is_none());
        assert!(original.restore(&[]).is_none());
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
