//! Provider observations, not a complete Windows software inventory or a version comparator.
use std::sync::{Arc, atomic::AtomicBool};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant, SystemTime},
};
use unicode_width::UnicodeWidthChar;

use crate::packages::Provider;
mod query;

pub const FRESH_FOR: Duration = Duration::from_secs(300);
// winget HRESULT contracts: NO_APPLICATIONS_FOUND and UPDATE_NOT_APPLICABLE.
const WINGET_NO_APPLICATIONS: i32 = 0x8A150014_u32 as i32;
const WINGET_NO_APPLICABLE_UPDATE: i32 = 0x8A15002B_u32 as i32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub installed: String,
    pub available: Option<String>,
    pub pinned: bool,
}

#[derive(Default, Debug)]
pub struct Listing {
    pub packages: BTreeMap<String, Package>,
    pub omitted: usize,
    // A duplicate cannot identify a version, but still indicates package presence.
    duplicates: BTreeSet<String>,
}

pub struct Snapshot {
    pub installed: Listing,
    pub updates: Result<Listing, String>,
    pub checked_at: SystemTime,
    pub started: Instant,
}

impl Snapshot {
    pub fn conflicts_with_install(&self, id: &str) -> bool {
        let key = id.to_ascii_lowercase();
        self.installed.packages.contains_key(&key)
            || self.installed.duplicates.contains(&key)
            || self.updates.as_ref().is_ok_and(|updates| {
                updates.packages.contains_key(&key) || updates.duplicates.contains(&key)
            })
    }

    pub fn fresh(&self) -> bool {
        self.started.elapsed() < FRESH_FOR
    }

    pub fn candidate(&self, id: &str) -> Option<&Package> {
        if !self.fresh() {
            return None;
        }
        let key = id.to_ascii_lowercase();
        let installed = self.installed.packages.get(&key)?;
        let update = self.updates.as_ref().ok()?.packages.get(&key)?;
        (!update.pinned
            && installed.installed == update.installed
            && update.available.as_deref() != Some(installed.installed.as_str())
            && version_argument(&installed.installed)
            && update.available.as_deref().is_some_and(version_argument))
        .then_some(update)
    }
}

/// Best-effort provider CLI version for local, copyable system information.
/// Only a short version line is accepted; provider output is never uploaded or logged.
pub fn provider_version(provider: Provider) -> Option<String> {
    let executable = provider.resolve()?;
    let cancel = Arc::new(AtomicBool::new(false));
    let output = query::run(&executable, &["--version"], &cancel).ok()?;
    if output.code != 0 {
        return None;
    }
    let line = output
        .text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;
    let version = line.strip_prefix('v').unwrap_or(line);
    (line.len() <= 64 && version_argument(version) && version.contains('.'))
        .then(|| line.to_owned())
}

pub fn version_argument(version: &str) -> bool {
    !version.is_empty()
        && !version.ends_with("...")
        && version.len() <= 128
        && version.as_bytes()[0].is_ascii_digit()
        && version
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(&c))
}

fn identifier(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(&c))
        && !id.ends_with("...")
}

fn version_text(version: &str) -> bool {
    !version.is_empty() && version.len() <= 128 && !version.chars().any(char::is_control)
}

fn insert(list: &mut Listing, id: &str, package: Package) {
    let key = id.to_ascii_lowercase();
    if list.duplicates.contains(&key) {
        list.omitted += 1;
    } else {
        match list.packages.entry(key) {
            std::collections::btree_map::Entry::Occupied(entry) => {
                // Multiple installed versions must not resolve to whichever line happened to be last.
                list.duplicates.insert(entry.remove_entry().0);
                list.omitted += 2;
            }
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(package);
            }
        }
    }
}

pub fn parse_chocolatey(text: &str, updates: bool) -> Result<Listing, String> {
    let mut listing = Listing::default();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let fields: Vec<_> = line.split('|').collect();
        let expected = if updates { 4 } else { 2 };
        if fields.len() != expected
            || !identifier(fields[0])
            || !version_text(fields[1])
            || (updates && (!version_text(fields[2]) || !matches!(fields[3], "true" | "false")))
        {
            return Err(
                "Chocolatey returned unexpected output; no reliable result is available.".into(),
            );
        }
        insert(
            &mut listing,
            fields[0],
            Package {
                installed: fields[1].into(),
                available: updates.then(|| fields[2].into()),
                pinned: updates && fields[3] == "true",
            },
        );
    }
    Ok(listing)
}

// winget has no supported JSON list/upgrade output. Recognize the column contract explicitly;
// unsupported/localized formats remain unknown rather than inventing an empty successful scan.
pub fn parse_winget(text: &str, updates: bool) -> Result<Listing, String> {
    let lines: Vec<_> = text.lines().collect();
    let mut listing = Listing::default();
    let mut tables = 0;
    for (separator, line) in lines.iter().enumerate() {
        if line.trim().len() < 10 || !line.trim().bytes().all(|c| c == b'-') || separator == 0 {
            continue;
        }
        let header = lines[separator - 1];
        let tokens: Vec<_> = header.split_whitespace().collect();
        let Some(id_label) = tokens
            .iter()
            .copied()
            .find(|word| word.eq_ignore_ascii_case("id"))
        else {
            continue;
        };
        let version_label = tokens
            .iter()
            .copied()
            .find(|word| matches!(*word, "Version" | "Versión"));
        let available_label = tokens
            .iter()
            .copied()
            .find(|word| matches!(*word, "Available" | "Disponible"));
        let source_label = tokens
            .iter()
            .copied()
            .find(|word| matches!(*word, "Source" | "Origen"));
        let Some(version_label) = version_label else {
            continue;
        };
        let column = |label: &str| {
            let byte = header.find(label).unwrap();
            header[..byte]
                .chars()
                .map(|c| c.width().unwrap_or(0))
                .sum::<usize>()
        };
        let id_start = column(id_label);
        let version_start = column(version_label);
        let available_start = available_label.map(column);
        let source_start = source_label.map(column);
        if id_start >= version_start
            || available_start.is_some_and(|start| start <= version_start)
            || source_start.is_some_and(|start| start <= available_start.unwrap_or(version_start))
            || (updates && available_start.is_none())
        {
            continue;
        }
        tables += 1;
        if updates
            && lines[..separator - 1].iter().any(|line| {
                let line = line.trim();
                !line.is_empty()
                    && !line
                        .chars()
                        .all(|c| matches!(c, '-' | '/' | '\\' | '|' | ' '))
            })
        {
            return Err("winget printed a warning or a secondary/pinned section before its update table. No actionable updates were inferred.".into());
        }
        for row in lines.iter().skip(separator + 1) {
            if row.trim().is_empty() {
                break;
            }
            if *row == header || (row.trim().len() >= 10 && row.trim().bytes().all(|c| c == b'-')) {
                listing.omitted += 1;
                break;
            }
            if row.trim().split_once(' ').is_some_and(|(count, text)| {
                !count.is_empty()
                    && count.bytes().all(|c| c.is_ascii_digit())
                    && matches!(
                        text,
                        "upgrades available."
                            | "upgrade available."
                            | "actualizaciones disponibles."
                            | "actualización disponible."
                    )
            }) {
                continue;
            }
            let id = cell(row, id_start, Some(version_start));
            let installed = cell(row, version_start, available_start.or(source_start));
            let available = available_start.map(|start| cell(row, start, source_start));
            if !column_gap(row, id_start)
                || !column_gap(row, version_start)
                || available_start.is_some_and(|start| !column_gap(row, start))
                || !identifier(&id)
                || !version_text(&installed)
            {
                // Includes truncated IDs, unsupported terminal widths, progress and summary lines.
                listing.omitted += 1;
                continue;
            }
            if updates && !available.as_deref().is_some_and(version_text) {
                listing.omitted += 1;
                continue;
            }
            insert(
                &mut listing,
                &id,
                Package {
                    installed,
                    available: if updates { available } else { None },
                    pinned: false,
                },
            );
        }
        // Later tables may be pinned/explicit-upgrade sections. Do not make those actionable.
        break;
    }
    if tables == 0 {
        return Err("Cannot verify winget's table format (supported headers: English/Spanish). Results remain unknown.".into());
    }
    Ok(listing)
}

fn cell(line: &str, start: usize, end: Option<usize>) -> String {
    let mut column = 0;
    line.chars()
        .filter(|c| {
            let here = column;
            column += c.width().unwrap_or(0);
            here >= start && end.is_none_or(|end| here < end)
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

fn column_gap(line: &str, start: usize) -> bool {
    let mut position = 0;
    line.chars().any(|c| {
        let here = position;
        position += c.width().unwrap_or(0);
        here + 1 == start && c == ' '
    })
}

/// These commands only enumerate. They never accept agreements, elevate or install software.
pub fn scan(provider: Provider, cancel: Arc<AtomicBool>) -> Result<Snapshot, String> {
    let executable = provider
        .resolve()
        .ok_or_else(|| format!("{} is unavailable on PATH.", provider.name()))?;
    let started = Instant::now();
    let checked_at = SystemTime::now();
    if provider == Provider::Chocolatey {
        let version = query::run(&executable, &["--version"], &cancel)?;
        let major = version
            .text
            .trim()
            .split('.')
            .next()
            .and_then(|v| v.parse::<u32>().ok());
        if version.code != 0 || major.is_none_or(|major| major < 2) {
            return Err(
                "Chocolatey 2 or later is required; legacy list semantics are not assumed.".into(),
            );
        }
    }
    let args: &[&str] = match provider {
        Provider::Winget => &["list", "--source", "winget", "--disable-interactivity"],
        Provider::Chocolatey => &["list", "--limit-output", "--no-color"],
    };
    let installed = parse_result(provider, false, query::run(&executable, args, &cancel)?)?;
    let args: &[&str] = match provider {
        Provider::Winget => &["upgrade", "--source", "winget", "--disable-interactivity"],
        Provider::Chocolatey => &["outdated", "--limit-output", "--no-color"],
    };
    let updates = query::run(&executable, args, &cancel)
        .and_then(|output| parse_result(provider, true, output));
    Ok(Snapshot {
        installed,
        updates,
        checked_at,
        started,
    })
}

fn parse_result(
    provider: Provider,
    updates: bool,
    output: query::Output,
) -> Result<Listing, String> {
    let success =
        output.code == 0 || (updates && provider == Provider::Chocolatey && output.code == 2);
    if !output.errors.trim().is_empty() {
        return Err(format!(
            "{} reported query diagnostics; check the provider directly before retrying.",
            provider.name()
        ));
    }
    if provider == Provider::Winget
        && (output.code == WINGET_NO_APPLICATIONS
            || (updates && output.code == WINGET_NO_APPLICABLE_UPDATE))
    {
        if output
            .text
            .lines()
            .filter(|line| {
                let line = line.trim();
                !line.is_empty()
                    && !line
                        .chars()
                        .all(|c| matches!(c, '-' | '/' | '\\' | '|' | ' '))
            })
            .count()
            > 1
        {
            return Err("winget returned additional diagnostics with its empty-result code; completeness is unknown.".into());
        }
        return Ok(Listing::default());
    }
    if !success {
        return Err(format!(
            "{} query failed (exit {}). No empty-success result was inferred.",
            provider.name(),
            output.code
        ));
    }
    match provider {
        Provider::Winget => parse_winget(&output.text, updates),
        Provider::Chocolatey => parse_chocolatey(&output.text, updates),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiguous_or_update_only_ids_block_install_without_authorizing_an_upgrade() {
        let snapshot = Snapshot {
            installed: parse_chocolatey("foo|1\nFOO|2\nfoo|3\n", false).unwrap(),
            updates: Ok(
                parse_chocolatey("bar|1|2|false\nbaz|1|2|false\nBAZ|1|3|false\n", true).unwrap(),
            ),
            started: Instant::now(),
            checked_at: SystemTime::now(),
        };
        assert_eq!(snapshot.installed.omitted, 3);
        for id in ["Foo", "BAR", "baz"] {
            assert!(snapshot.conflicts_with_install(id));
            assert!(snapshot.candidate(id).is_none());
        }
        assert!(!snapshot.conflicts_with_install("foo-extra"));
    }

    #[test]
    fn choco_preserves_pins_and_rejects_duplicates_or_diagnostics_as_evidence() {
        let list = parse_chocolatey("firefox|130.0|131.0|true\n", true).unwrap();
        assert!(list.packages["firefox"].pinned);
        let list = parse_chocolatey("firefox|130\nFIREFOX|129\n", false).unwrap();
        assert!(list.packages.is_empty());
        assert_eq!(list.omitted, 2);
        for output in ["Chocolatey v2.3\n", "firefox|1|2|maybe\n", "--all|1\n"] {
            assert!(parse_chocolatey(output, true).is_err());
        }
    }

    #[test]
    fn winget_uses_display_columns_and_never_maps_truncated_ids_or_prefix_names() {
        let text = "Nombre     Id                 Versión  Disponible  Origen\n--------------------------------------------------------\n火狐       Mozilla.Firefox    130.0    131.0       winget\nFirefoxESR Mozilla.Firefox... 128.0    129.0       winget\n";
        let list = parse_winget(text, true).unwrap();
        assert_eq!(
            list.packages["mozilla.firefox"].available.as_deref(),
            Some("131.0")
        );
        assert_eq!(list.packages.len(), 1);
        assert!(list.omitted > 0);
        assert!(parse_winget("network error\n", true).is_err());
    }

    #[test]
    fn candidate_requires_fresh_matching_versions_and_a_safe_explicit_target() {
        let mut snapshot = Snapshot {
            installed: parse_chocolatey("firefox|130\n", false).unwrap(),
            updates: Ok(parse_chocolatey("firefox|130|131|false\n", true).unwrap()),
            checked_at: SystemTime::now(),
            started: Instant::now(),
        };
        assert!(snapshot.candidate("FIREFOX").is_some());
        snapshot
            .updates
            .as_mut()
            .unwrap()
            .packages
            .get_mut("firefox")
            .unwrap()
            .pinned = true;
        assert!(snapshot.candidate("firefox").is_none());
        snapshot
            .updates
            .as_mut()
            .unwrap()
            .packages
            .get_mut("firefox")
            .unwrap()
            .pinned = false;
        assert!(snapshot.candidate("firefox-esr").is_none());
        snapshot.started = Instant::now() - FRESH_FOR;
        assert!(snapshot.candidate("firefox").is_none());
        snapshot.started = Instant::now();
        snapshot
            .installed
            .packages
            .get_mut("firefox")
            .unwrap()
            .installed = "129".into();
        assert!(snapshot.candidate("firefox").is_none());
        for version in ["", "--all", "unknown", "1;exit", "1 2", "../1"] {
            assert!(!version_argument(version));
        }
    }

    #[test]
    fn secondary_or_pinned_winget_tables_are_not_eligible_and_failures_are_not_empty_successes() {
        let table = "Name       Id                 Version  Available  Source\n--------------------------------------------------------\nFirefox    Mozilla.Firefox    130.0    131.0      winget\n";
        let normal = parse_winget(&format!("{table}\nPinned packages:\n{table}"), true).unwrap();
        assert_eq!(normal.packages.len(), 1);
        let adjacent = parse_winget(&format!("{table}Pinned packages:\n{table}"), true).unwrap();
        assert_eq!(adjacent.packages.len(), 1);
        for prefix in [
            "Source failed\n",
            "Pinned packages:\n",
            "Paquetes anclados:\n",
        ] {
            assert!(parse_winget(&format!("{prefix}{table}"), true).is_err());
        }
        let failure = query::Output {
            code: 1,
            text: "".into(),
            errors: "".into(),
        };
        assert!(parse_result(Provider::Chocolatey, true, failure).is_err());
        let empty = query::Output {
            code: 2,
            text: "".into(),
            errors: "".into(),
        };
        assert!(parse_result(Provider::Chocolatey, true, empty).is_ok());
        assert!(!version_argument("131..."));
    }
}
