use std::{fs::File, io::Read, path::Path};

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

/// Read only a regular log file. Never modifies logs or runs a provider.
pub fn read_preview(path: &Path) -> Result<LogPreview, String> {
    let file = File::open(path).map_err(|error| format!("Cannot open log: {error}"))?;
    if !file
        .metadata()
        .map_err(|error| format!("Cannot inspect log: {error}"))?
        .is_file()
    {
        return Err("Log preview requires a regular file.".into());
    }
    let mut bytes = Vec::new();
    file.take((PREVIEW_LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Cannot read log: {error}"))?;
    let truncated = bytes.len() > PREVIEW_LIMIT;
    bytes.truncate(PREVIEW_LIMIT);
    Ok(LogPreview {
        text: decode(&bytes),
        truncated,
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
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
