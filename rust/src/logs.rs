use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

pub mod retention;

pub fn directory() -> Result<std::path::PathBuf, String> {
    if let Some(directory) = crate::data::portable_directory()? {
        let logs = directory.join("Logs");
        crate::data::check_directory(&logs)?;
        return Ok(logs);
    }
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|path| path.join("Kapsel").join("Logs"))
        .ok_or("An absolute LOCALAPPDATA directory is required for logs.".into())
}

/// Bound both disk reads and the amount of provider output retained by the UI.
pub const PREVIEW_LIMIT: usize = 64 * 1024;

pub struct LogPreview {
    pub text: String,
    pub truncated: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogSummary {
    pub files: usize,
    pub bytes: u64,
    pub inaccessible: usize,
    pub missing: bool,
}

const MAX_SUMMARY_ENTRIES: usize = 10_000;

/// Count regular native log files without creating, opening for write or deleting anything.
pub fn summarize(directory: &Path) -> Result<LogSummary, String> {
    if !directory.is_absolute() {
        return Err("Log directory must be an absolute path.".into());
    }
    let metadata = match std::fs::symlink_metadata(directory) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(LogSummary {
                missing: true,
                ..Default::default()
            });
        }
        Err(_) => return Err("Cannot inspect the logs directory.".into()),
    };
    if !metadata.is_dir() || is_linked(&metadata) {
        return Err("The logs location is not a regular directory.".into());
    }
    let entries =
        std::fs::read_dir(directory).map_err(|_| "Cannot list the logs directory.".to_string())?;
    let mut summary = LogSummary::default();
    for (index, entry) in entries.enumerate() {
        if index >= MAX_SUMMARY_ENTRIES {
            return Err("Too many log directory entries to summarize.".into());
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                summary.inaccessible += 1;
                continue;
            }
        };
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            summary.inaccessible += 1;
            continue;
        };
        if !name.ends_with(".stdout.log")
            && !name.ends_with(".stderr.log")
            && name != "stdout.log"
            && name != "stderr.log"
        {
            continue;
        }
        match entry.metadata() {
            Ok(metadata) if metadata.is_file() && !is_linked(&metadata) => {
                summary.files += 1;
                summary.bytes = summary.bytes.saturating_add(metadata.len());
            }
            _ => summary.inaccessible += 1,
        }
    }
    Ok(summary)
}

fn is_linked(metadata: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MiB", bytes as f64 / (1024. * 1024.))
    } else {
        format!("{:.2} GiB", bytes as f64 / (1024. * 1024. * 1024.))
    }
}

/// Read the latest bounded snapshot of a regular log. Never modifies it or runs a provider.
pub fn read_preview(path: &Path) -> Result<LogPreview, String> {
    let mut file = File::open(path).map_err(|error| format!("Cannot open log: {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("Cannot inspect log: {error}"))?;
    if !metadata.is_file() {
        return Err("Log preview requires a regular file.".into());
    }
    let length = metadata.len();
    let start = length.saturating_sub(PREVIEW_LIMIT as u64);
    let mut prefix = [0; 3];
    let prefix_len = length.min(3) as usize;
    file.read_exact(&mut prefix[..prefix_len])
        .map_err(|error| format!("Cannot read log encoding: {error}"))?;
    let utf16 = prefix_len >= 2 && matches!(&prefix[..2], [0xff, 0xfe] | [0xfe, 0xff]);
    // UTF-16 offsets are measured from a two-byte BOM. Do not start inside a code unit.
    let start = if utf16 && start > 0 {
        (start + 1) & !1
    } else {
        start
    };
    file.seek(SeekFrom::Start(start))
        .map_err(|error| format!("Cannot seek log: {error}"))?;
    let mut bytes = Vec::with_capacity((length - start) as usize);
    file.take(length - start)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Cannot read log: {error}"))?;
    let text = if start > 0 && utf16 {
        let little_endian = prefix[0] == 0xff;
        // A tail can start at the low half of a surrogate pair.
        if bytes.len() >= 2 {
            let first = if little_endian {
                u16::from_le_bytes([bytes[0], bytes[1]])
            } else {
                u16::from_be_bytes([bytes[0], bytes[1]])
            };
            if (0xdc00..=0xdfff).contains(&first) {
                bytes.drain(..2);
            }
        }
        let mut encoded = prefix[..2].to_vec();
        encoded.extend_from_slice(&bytes);
        decode(&encoded)
    } else if start > 0 {
        // Skip a partial UTF-8 character at the snapshot's left boundary.
        let skip = bytes
            .iter()
            .take(3)
            .take_while(|byte| **byte & 0xc0 == 0x80)
            .count();
        decode(&bytes[skip..])
    } else {
        decode(&bytes)
    };
    Ok(LogPreview {
        text,
        truncated: start > 0,
    })
}

pub(crate) fn decode(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        let little_endian = bytes[0] == 0xff;
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(|pair| {
                if little_endian {
                    u16::from_le_bytes(pair)
                } else {
                    u16::from_be_bytes(pair)
                }
            })
            .collect();
        let mut text = String::from_utf16_lossy(&units);
        if !bytes.len().is_multiple_of(2) {
            text.push('\u{fffd}');
        }
        text
    } else {
        String::from_utf8_lossy(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes))
            .into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_provider_unicode_output_without_panicking_on_invalid_bytes() {
        for (bytes, expected) in [
            (b"\xef\xbb\xbfHello".as_slice(), "Hello"),
            (b"\xff\xfeH\0\xe9\0", "Hé"),
            (b"\xfe\xff\0H\0\xe9", "Hé"),
            (b"bad\xff", "bad\u{fffd}"),
            (b"\xff\xfeH\0x", "H\u{fffd}"),
            (b"", ""),
        ] {
            assert_eq!(decode(bytes), expected);
        }
    }

    #[test]
    fn preview_is_bounded_read_only_and_reports_missing_logs() {
        let root = std::env::temp_dir().join(format!(
            "kapsel-log-preview-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("stdout.log");
        assert!(read_preview(&path).is_err());
        for length in [0, PREVIEW_LIMIT, PREVIEW_LIMIT + 100] {
            let source = vec![b'x'; length];
            std::fs::write(&path, &source).unwrap();
            let preview = read_preview(&path).unwrap();
            assert_eq!(preview.text.len(), length.min(PREVIEW_LIMIT));
            assert_eq!(preview.truncated, length > PREVIEW_LIMIT);
            assert_eq!(std::fs::read(&path).unwrap(), source);
        }
        let text = format!("{}END", "€".repeat(PREVIEW_LIMIT / 3 + 1));
        std::fs::write(&path, &text).unwrap();
        let preview = read_preview(&path).unwrap();
        assert!(preview.truncated && preview.text.ends_with("END"));
        assert!(
            !preview.text.contains('\u{fffd}'),
            "Do not split a UTF-8 boundary"
        );
        assert!(preview.text.len() <= PREVIEW_LIMIT);
        std::fs::write(&path, vec![0x80; PREVIEW_LIMIT + 10]).unwrap();
        assert!(
            read_preview(&path).unwrap().text.contains('\u{fffd}'),
            "Invalid continuation bytes must not make a nonempty tail look empty"
        );

        for little_endian in [true, false] {
            let mut bytes = if little_endian {
                vec![0xff, 0xfe]
            } else {
                vec![0xfe, 0xff]
            };
            for unit in "🦀"
                .repeat(PREVIEW_LIMIT / 4 + 1)
                .encode_utf16()
                .chain([b'Z' as u16])
            {
                bytes.extend_from_slice(&if little_endian {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                });
            }
            std::fs::write(&path, &bytes).unwrap();
            let preview = read_preview(&path).unwrap();
            assert!(preview.truncated && preview.text.ends_with('Z'));
            assert!(
                !preview.text.contains('\u{fffd}'),
                "Do not split a UTF-16 surrogate pair"
            );
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
        // Re-read snapshots after appending a split codepoint and after replacing/truncating the file.
        std::fs::write(&path, [b'A', 0xe2]).unwrap();
        assert_eq!(read_preview(&path).unwrap().text, "A\u{fffd}");
        {
            use std::io::Write;
            File::options()
                .append(true)
                .open(&path)
                .unwrap()
                .write_all(&[0x82, 0xac])
                .unwrap();
        }
        assert_eq!(read_preview(&path).unwrap().text, "A€");
        std::fs::write(&path, "fresh").unwrap();
        let preview = read_preview(&path).unwrap();
        assert_eq!(preview.text, "fresh");
        assert!(!preview.truncated);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
