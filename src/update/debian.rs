use super::tr;
use std::path::Path;
use std::process::Command;

fn verify(file: &Path, version: &str, arch: &str) -> Result<(), String> {
    let expected = match arch {
        "aarch64" => "arm64",
        "x86_64" => "amd64",
        _ => return Err(tr("This update is not compatible with your installation.").into()),
    };
    for (key, value) in [
        ("Package", "musica"),
        ("Architecture", expected),
        ("Version", version),
    ] {
        let field = Command::new("/usr/bin/dpkg-deb")
            .arg("--field")
            .arg(file)
            .arg(key)
            .output()
            .map_err(|e| e.to_string())?;
        if !field.status.success() || String::from_utf8_lossy(&field.stdout).trim() != value {
            return Err(tr("This update is not compatible with your installation.").into());
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub(super) fn install(file: &Path, version: &str) -> Result<(), String> {
    let file = file.canonicalize().map_err(|e| e.to_string())?;
    verify(&file, version, std::env::consts::ARCH)?;
    let status = Command::new("/usr/bin/pkexec")
        .args(["/usr/bin/apt-get", "install", "--no-remove", "-y"])
        .arg(&file)
        .stdin(std::process::Stdio::null())
        .status()
        .map_err(|_| tr("Install pkexec to authorize updates on Debian."))?;
    match status.code() {
        Some(0) => {}
        Some(126 | 127) => return Err(tr("The update was not authorized.").into()),
        _ => return Err(tr("Debian could not install the update. Please try again.").into()),
    }
    let exe = Command::new("/usr/bin/musica")
        .arg("--version")
        .output()
        .map_err(|e| e.to_string())?;
    if !exe.status.success()
        || String::from_utf8_lossy(&exe.stdout).trim() != format!("Musica {version}")
    {
        return Err(tr("Debian could not install the update. Please try again.").into());
    }
    Ok(())
}

#[test]
fn rejects_an_unrecognized_architecture_or_package() {
    assert!(verify(Path::new("unknown.deb"), "1.6.0", "powerpc").is_err());
    assert!(verify(Path::new("missing.deb"), "1.6.0", "aarch64").is_err());
}
