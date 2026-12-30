use std::{env, fs, path::PathBuf, process::Command};

const PRODUCT_NAME: &str = "Kapsel";

fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=assets/kapsel.ico");
    println!("cargo:rerun-if-changed=LICENSE");
    println!("cargo:rerun-if-env-changed=RC");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var_os("CARGO_FEATURE_DESKTOP").is_none()
    {
        return;
    }
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon = root
        .join("assets/kapsel.ico")
        .to_string_lossy()
        .replace('\\', "/");
    // GPUI loads icon resource 1 for the native window class.
    let icon = format!("1 ICON \"{icon}\"\n");
    let number = ["MAJOR", "MINOR", "PATCH"].map(|component| {
        env::var(format!("CARGO_PKG_VERSION_{component}"))
            .unwrap()
            .parse::<u16>()
            .expect("Windows version components must fit in 16 bits")
    });
    let numeric_version = format!("{},{},{},0", number[0], number[1], number[2]);
    let file_version = format!("{}.{}.{}.0", number[0], number[1], number[2]);
    let product_version = rc_string(&env::var("CARGO_PKG_VERSION").unwrap());
    // Task Manager can use FileDescription as the process label. Keep the longer
    // description and project URL in Comments, separate from the product name.
    let comments = rc_string(&format!(
        "{}. {} License. {}",
        env::var("CARGO_PKG_DESCRIPTION").unwrap(),
        env::var("CARGO_PKG_LICENSE").unwrap(),
        env::var("CARGO_PKG_REPOSITORY").unwrap()
    ));
    let author = rc_string(&env::var("CARGO_PKG_AUTHORS").unwrap());
    let license = fs::read_to_string(root.join("LICENSE")).expect("Cannot read copyright notice");
    let copyright = rc_string(
        license
            .lines()
            .find(|line| line.starts_with("Copyright "))
            .expect("LICENSE must contain the copyright notice"),
    );
    let flags = u32::from(env::var("PROFILE").as_deref() == Ok("debug"))
        | if env::var("CARGO_PKG_VERSION_PRE").is_ok_and(|pre| !pre.is_empty()) {
            2
        } else {
            0
        };
    let application = format!(
        r#"#pragma code_page(65001)
{icon}
1 VERSIONINFO
 FILEVERSION {numeric_version}
 PRODUCTVERSION {numeric_version}
 FILEFLAGSMASK 0x3fL
 FILEFLAGS {flags}
 FILEOS 0x40004L
 FILETYPE 0x1L
 FILESUBTYPE 0
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904b0"
  BEGIN
   VALUE "Comments", "{comments}\0"
   VALUE "CompanyName", "{author}\0"
   VALUE "FileDescription", "{PRODUCT_NAME}\0"
   VALUE "FileVersion", "{file_version}\0"
   VALUE "InternalName", "{PRODUCT_NAME}\0"
   VALUE "LegalCopyright", "{copyright}\0"
   VALUE "OriginalFilename", "kapsel.exe\0"
   VALUE "ProductName", "{PRODUCT_NAME}\0"
   VALUE "ProductVersion", "{product_version}\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x0409, 1200
 END
END
"#
    );
    let gnu = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    // GPUI already embeds the desktop manifest. MinGW GCC also searches its
    // startup paths for default-manifest.o. Supply an empty AMD64 COFF header
    // in a dedicated prefix for just the two GPUI links.
    let prefix = (env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-gnu")).then(|| {
        let dir = out.join("gpui-startup");
        fs::create_dir_all(&dir).expect("Cannot create MinGW startup directory");
        let mut header = [0u8; 20];
        header[..2].copy_from_slice(&0x8664u16.to_le_bytes());
        fs::write(dir.join("default-manifest.o"), header)
            .expect("Cannot write MinGW startup object");
        dir
    });
    let compiler =
        env::var_os("RC").unwrap_or_else(|| if gnu { "windres" } else { "rc.exe" }.into());
    // The simulator gets the same icon, but must not identify itself as the product executable.
    for (name, content, target) in [
        (
            "kapsel",
            application.as_str(),
            "cargo:rustc-link-arg-bin=kapsel",
        ),
        ("package-ui", icon.as_str(), "cargo:rustc-link-arg-examples"),
    ] {
        let rc = out.join(format!("{name}.rc"));
        fs::write(&rc, content).expect("Cannot write Windows resource definition");
        let resource = out.join(format!("{name}.{}", if gnu { "o" } else { "res" }));
        let mut command = Command::new(&compiler);
        if gnu {
            command
                .arg("--input")
                .arg(&rc)
                .arg("--output")
                .arg(&resource)
                .arg("--output-format=coff");
        } else {
            command.arg("/nologo").arg("/fo").arg(&resource).arg(&rc);
        }
        let status = command.status().expect(
            "Cannot start Windows resource compiler; put windres (GNU) or rc.exe (Windows SDK) on PATH, or set RC",
        );
        assert!(status.success(), "Windows resource compilation failed");
        if let Some(dir) = &prefix {
            println!("{target}=-B{}/", dir.display());
        }
        println!("{target}={}", resource.display());
    }
}

fn rc_string(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
}
