use super::*;
use serde_json::json;
use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
};

fn api() -> serde_json::Value {
    json!({
        "tag_name":"v1.6.10", "draft":false, "prerelease":false, "body":"Release notes",
        "assets":[{"name":asset_name("1.6.10"),
            "browser_download_url":format!("https://github.com/{REPOSITORY}/releases/download/v1.6.10/{}",asset_name("1.6.10")),
            "size":100, "state":"uploaded", "digest":format!("sha256:{}", "a".repeat(64))}]
    })
}

#[test]
fn release_selection_uses_numeric_versions_and_trusted_complete_metadata() {
    assert!(Version::parse("1.6.10").unwrap() > Version::parse("1.6.9").unwrap());
    let original = api();
    let parse =
        |value: &serde_json::Value| parse_release(&serde_json::to_vec(value).unwrap(), "1.6.5");
    assert_eq!(parse(&original).unwrap().unwrap().version, "1.6.10");
    assert!(
        parse_release(&serde_json::to_vec(&original).unwrap(), "1.6.10")
            .unwrap()
            .is_none()
    );
    for (key, value) in [
        ("draft", json!(true)),
        ("prerelease", json!(true)),
        ("tag_name", json!("v1.6.10-beta")),
    ] {
        let mut altered = original.clone();
        altered[key] = value;
        assert!(parse(&altered).is_err());
    }
    for (key, value) in [
        (
            "browser_download_url",
            json!("https://evil.invalid/kapsel.zip"),
        ),
        ("digest", json!(null)),
        ("digest", json!("sha256:bad")),
        ("state", json!("new")),
        ("size", json!(MAX_ZIP + 1)),
    ] {
        let mut altered = original.clone();
        altered["assets"][0][key] = value;
        assert!(parse(&altered).is_err());
    }
    let mut duplicate = original.clone();
    duplicate["assets"]
        .as_array_mut()
        .unwrap()
        .push(original["assets"][0].clone());
    assert!(parse(&duplicate).is_err());
    for value in ["01.2.3", "1.2", "1.2.3-beta", "65536.1.1", "1.-2.3"] {
        assert!(Version::parse(value).is_err());
    }
}

#[test]
fn redirects_never_downgrade_or_leave_the_explicit_github_origins() {
    for address in [
        "http://github.com/x",
        "https://evil.github.com/x",
        "https://github.com.evil.invalid/x",
        "https://user:password@github.com/x",
        "https://github.com:444/x",
        "file:///C:/test.exe",
    ] {
        assert!(!network::allowed(&url::Url::parse(address).unwrap()));
    }
    for address in [
        "https://api.github.com/repos/fedetomassini/kapsel/releases/latest",
        "https://release-assets.githubusercontent.com/a?token=example",
    ] {
        assert!(network::allowed(&url::Url::parse(address).unwrap()));
    }
}

fn fixture_files(version: &str) -> Vec<(String, Vec<u8>)> {
    let mut exe = vec![0; 128];
    exe[..2].copy_from_slice(b"MZ");
    exe[0x3c..0x40].copy_from_slice(&64u32.to_le_bytes());
    exe[64..70].copy_from_slice(b"PE\0\0\x64\x86");
    let notices = b"Kapsel third-party notices\nFixture attribution and permission text.";
    let audit = json!({"version":version, "target":"x86_64-pc-windows-msvc",
        "source_dirty":false, "executable_sha256":hash(&exe)});
    vec![
        ("kapsel.exe".into(), exe),
        ("kapsel.portable".into(), vec![]),
        ("LICENSE.txt".into(), b"license".to_vec()),
        ("README.txt".into(), b"readme".to_vec()),
        (
            "PACKAGE-AUDIT.json".into(),
            serde_json::to_vec(&audit).unwrap(),
        ),
        (NOTICES_FILE.into(), notices.to_vec()),
    ]
}

fn zip_fixture(files: &[(String, Vec<u8>)]) -> (Release, Vec<u8>) {
    let current = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    let version = format!("{}.0.0", current.0 + 1);
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        archive
            .start_file(
                format!("kapsel-{version}/{name}"),
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored),
            )
            .unwrap();
        archive.write_all(bytes).unwrap();
    }
    let bytes = archive.finish().unwrap().into_inner();
    (
        Release {
            version: version.clone(),
            notes: "".into(),
            asset_url: format!(
                "https://github.com/{REPOSITORY}/releases/download/v{version}/{}",
                asset_name(&version)
            ),
            sha256: hash(&bytes),
            size: bytes.len(),
        },
        bytes,
    )
}

#[test]
fn archive_validation_rejects_tampering_paths_duplicates_and_mismatched_executables() {
    let version = format!(
        "{}.0.0",
        Version::parse(env!("CARGO_PKG_VERSION")).unwrap().0 + 1
    );
    let files = fixture_files(&version);
    let (release, bytes) = zip_fixture(&files);
    assert_eq!(
        download::verify_archive(&bytes, &release).unwrap().len(),
        files.len()
    );
    let mut tampered = bytes.clone();
    tampered[10] ^= 1;
    assert!(download::verify_archive(&tampered, &release).is_err());
    let mut linked = bytes.clone();
    let central = linked
        .windows(4)
        .position(|bytes| bytes == b"PK\x01\x02")
        .unwrap();
    linked[central + 5] = 3; // Unix creator; a valid CRC must not make a symlink acceptable.
    linked[central + 38..central + 42].copy_from_slice(&(0o120777u32 << 16).to_le_bytes());
    let mut linked_release = release.clone();
    linked_release.sha256 = hash(&linked);
    assert!(download::verify_archive(&linked, &linked_release).is_err());
    for name in [
        "../escape.exe",
        "Data/preferences.json",
        "licenses/../../escape",
        "licenses/C:/escape",
        "licenses/NUL.txt",
        "licenses/CON",
        "licenses/notice.",
        "licenses/a\\escape",
        "licenses/AUX/notice",
    ] {
        let mut altered = files.clone();
        altered.push((name.into(), b"bad".to_vec()));
        let (release, bytes) = zip_fixture(&altered);
        assert!(
            download::verify_archive(&bytes, &release).is_err(),
            "{name}"
        );
    }
    let mut duplicate = files.clone();
    duplicate.push(("LICENSE.TXT".into(), b"duplicate".to_vec()));
    let (release, bytes) = zip_fixture(&duplicate);
    assert!(download::verify_archive(&bytes, &release).is_err());
    let mut altered = files.clone();
    altered[0].1.push(1);
    let (release, bytes) = zip_fixture(&altered);
    assert!(download::verify_archive(&bytes, &release).is_err());
    let mut altered_notices = files.clone();
    altered_notices.last_mut().unwrap().1.clear();
    let (release, bytes) = zip_fixture(&altered_notices);
    assert!(
        download::verify_archive(&bytes, &release).is_err(),
        "A packaged attribution file must not be empty"
    );
    let (release, bytes) = zip_fixture(&files[..files.len() - 1]);
    assert!(download::verify_archive(&bytes, &release).is_err());
}

#[test]
fn failed_handshake_publication_never_leaves_an_authorization_marker() {
    let root = temporary("permit");
    let marker = root.join("permit-123");
    let pending = marker.with_extension("pending");
    fs::create_dir(&pending).unwrap();
    assert!(download::publish_marker(&marker, b"apply").is_err());
    assert!(!marker.exists());
    fs::remove_dir(pending).unwrap();
    download::publish_marker(&marker, b"apply").unwrap();
    assert_eq!(fs::read(&marker).unwrap(), b"apply");
    assert!(download::publish_marker(&marker, b"different").is_err());
    assert_eq!(fs::read(&marker).unwrap(), b"apply");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn update_settings_schema_one_and_two_parse_serialize_and_migrate() {
    let legacy = json!({"schema":1, "check_on_startup":true});
    let migrated = parse_update_settings(&legacy).unwrap();
    assert_eq!(
        migrated,
        UpdateSettings {
            check_on_startup: true,
            frequency: CheckFrequency::Launch,
            last_check: None,
        }
    );
    let rewritten: serde_json::Value =
        crate::preferences::parse_json(&serialize_update_settings(&migrated)).unwrap();
    assert_eq!(rewritten["schema"], 2);
    assert_eq!(rewritten["check_frequency"], "launch");
    assert_eq!(rewritten["check_on_startup"], true);
    assert!(rewritten.get("last_check").is_none());
    assert_eq!(parse_update_settings(&rewritten).unwrap(), migrated);

    for frequency in CheckFrequency::OPTIONS {
        let settings = UpdateSettings {
            check_on_startup: false,
            frequency,
            last_check: Some(1_700_000_000),
        };
        let document: serde_json::Value =
            crate::preferences::parse_json(&serialize_update_settings(&settings)).unwrap();
        assert_eq!(document["check_frequency"], frequency.key());
        assert_eq!(parse_update_settings(&document).unwrap(), settings);
    }
    let null_last_check = json!({
        "schema": 2,
        "check_on_startup": true,
        "check_frequency": "daily",
        "last_check": null,
    });
    assert_eq!(
        parse_update_settings(&null_last_check).unwrap().last_check,
        None
    );
}

#[test]
fn malformed_or_unknown_update_settings_are_rejected() {
    for source in [
        json!({"schema": 2}),
        json!({"schema": 2, "check_on_startup": true}),
        json!({"schema": 2, "check_on_startup": true, "check_frequency": "hourly"}),
        json!({"schema": 2, "check_on_startup": true, "check_frequency": 1}),
        json!({"schema": 2, "check_on_startup": "yes", "check_frequency": "launch"}),
        json!({
            "schema": 2, "check_on_startup": true, "check_frequency": "launch",
            "last_check": -1
        }),
        json!({
            "schema": 2, "check_on_startup": true, "check_frequency": "launch",
            "last_check": 1.5
        }),
        json!({
            "schema": 2, "check_on_startup": true, "check_frequency": "launch",
            "last_check": "1700000000"
        }),
        json!({
            "schema": 2, "check_on_startup": true, "check_frequency": "launch",
            "last_check": 1, "Future": true
        }),
        json!({"schema": 1, "check_on_startup": true, "Future": true}),
        json!({"schema": 1}),
        json!({"schema": 1, "check_on_startup": 1}),
        json!({"schema": 3, "check_on_startup": true, "check_frequency": "launch"}),
    ] {
        assert!(
            parse_update_settings(&source).is_none(),
            "unexpectedly accepted {source}"
        );
    }
}

#[test]
fn update_check_frequency_respects_startup_preference_and_schedule() {
    let settings = |check_on_startup, frequency, last_check| UpdateSettings {
        check_on_startup,
        frequency,
        last_check,
    };
    assert!(!settings(false, CheckFrequency::Launch, None).due(1_000));
    assert!(!settings(false, CheckFrequency::Daily, None).due(1_000));
    assert!(!settings(true, CheckFrequency::Manual, None).due(1_000));
    assert!(!settings(true, CheckFrequency::Manual, Some(0)).due(u64::MAX));
    assert!(settings(true, CheckFrequency::Launch, None).due(0));
    assert!(settings(true, CheckFrequency::Launch, Some(1_000)).due(1_000));
    assert!(settings(true, CheckFrequency::Daily, None).due(0));
    let daily = settings(true, CheckFrequency::Daily, Some(1_000_000));
    assert!(!daily.due(1_000_000 + 86_399));
    assert!(daily.due(1_000_000 + 86_400));
    let weekly = settings(true, CheckFrequency::Weekly, Some(2_000_000));
    assert!(!weekly.due(2_000_000 + 604_799));
    assert!(weekly.due(2_000_000 + 604_800));
    // A clock that moves backwards never makes a check due until the interval elapses again.
    assert!(!daily.due(500_000));
    assert!(!weekly.due(0));
    assert!(!settings(true, CheckFrequency::Daily, Some(u64::MAX)).due(u64::MAX));
}

#[test]
fn legacy_update_settings_migrate_on_safe_rewrite_only() {
    let root = temporary("migration");
    let path = root.join("update-settings.json");
    let legacy = r#"{"schema":1,"check_on_startup":false}"#;
    fs::write(&path, legacy).unwrap();
    assert!(!read_startup_setting(&path));
    write_startup_setting(&path, true).unwrap();
    let rewritten: serde_json::Value =
        crate::preferences::parse_json(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(rewritten["schema"], 2);
    assert_eq!(rewritten["check_on_startup"], true);
    assert_eq!(rewritten["check_frequency"], "launch");
    assert!(rewritten.get("last_check").is_none());
    // A malformed schema-2 file stays byte-for-byte intact after any attempted update.
    let damaged = r#"{"schema":2,"check_on_startup":true,"check_frequency":"weekly","Future":1}"#;
    fs::write(&path, damaged).unwrap();
    assert!(!read_startup_setting(&path));
    assert!(write_startup_setting(&path, false).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), damaged);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn startup_check_defaults_on_and_damaged_unknown_or_ambiguous_settings_are_preserved() {
    let root = temporary("settings");
    let preferences = root.join("preferences.json");
    fs::write(
        &preferences,
        br#"{"FavoriteKeys":["Unknown.Key"],"Extra":{"keep":true}}"#,
    )
    .unwrap();
    let before = fs::read(&preferences).unwrap();
    let path = root.join("update-settings.json");
    assert!(read_startup_setting(&path));
    write_startup_setting(&path, true).unwrap();
    assert!(read_startup_setting(&path));
    write_startup_setting(&path, false).unwrap();
    assert!(!read_startup_setting(&path));
    for source in [
        "broken",
        r#"{"schema":2,"check_on_startup":true}"#,
        r#"{"schema":2,"check_on_startup":true,"check_frequency":"launch","check_frequency":"daily"}"#,
        r#"{"schema":2,"check_on_startup":true,"check_frequency":"hourly"}"#,
        r#"{"schema":2,"check_on_startup":true,"check_frequency":"daily","last_check":-1}"#,
        r#"{"schema":2,"check_on_startup":true,"check_frequency":"daily","last_check":1.5}"#,
        r#"{"schema":2,"check_on_startup":true,"check_frequency":"daily","Future":true}"#,
        r#"{"schema":1,"check_on_startup":true,"Future":"keep"}"#,
        r#"{"schema":1,"check_on_startup":false,"check_on_startup":true}"#,
    ] {
        fs::write(&path, source).unwrap();
        assert!(!read_startup_setting(&path));
        assert!(write_startup_setting(&path, true).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), source);
    }
    assert_eq!(fs::read(&preferences).unwrap(), before);
    assert!(fs::read_dir(&root).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".tmp")
    }));
    fs::remove_dir_all(root).unwrap();
}

pub(super) fn temporary(label: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir()
        .join("opencode")
        .join(format!("kapsel-update-{label}-{}", new_id().unwrap()));
    fs::create_dir_all(&directory).unwrap();
    directory
}

pub(super) fn managed_fixture(root: &Path, value: &str) {
    fs::create_dir_all(root.join("licenses")).unwrap();
    for name in download::ITEMS {
        fs::write(
            root.join(name),
            if name == "kapsel.portable" {
                b"".as_slice()
            } else {
                value.as_bytes()
            },
        )
        .unwrap();
    }
    fs::write(root.join("licenses/NOTICE.txt"), value).unwrap();
}
