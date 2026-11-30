use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/kapsel.ico");
    println!("cargo:rerun-if-env-changed=RC");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var_os("CARGO_FEATURE_DESKTOP").is_none()
    {
        return;
    }
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let rc = out.join("kapsel.rc");
    let icon = root
        .join("assets/kapsel.ico")
        .to_string_lossy()
        .replace('\\', "/");
    // GPUI loads icon resource 1 for the native window class.
    fs::write(&rc, format!("1 ICON \"{icon}\"\n")).expect("Cannot write icon resource definition");
    let gnu = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    let resource = out.join(if gnu {
        "kapsel-icon.o"
    } else {
        "kapsel-icon.res"
    });
    let compiler =
        env::var_os("RC").unwrap_or_else(|| if gnu { "windres" } else { "rc.exe" }.into());
    let mut command = Command::new(compiler);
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
    assert!(status.success(), "Windows icon resource compilation failed");
    println!("cargo:rustc-link-arg-bin=kapsel={}", resource.display());
    println!("cargo:rustc-link-arg-examples={}", resource.display());
}
