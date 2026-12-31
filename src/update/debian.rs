use super::tr;
use std::path::Path;
use std::process::Command;

// Only the verified public .deb is shared. Keep the temporary directory unlistable
// and unwritable for other users. Never change permissions on the user's cache.
#[cfg(target_os = "linux")]
pub(super) fn allow_apt_read(dir: &tempfile::TempDir, file: &Path) -> std::io::Result<()> {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;

    if file.parent() != Some(dir.path()) || !file.symlink_metadata()?.is_file() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    fs::set_permissions(file, Permissions::from_mode(0o444))?;
    fs::set_permissions(dir.path(), Permissions::from_mode(0o711))
}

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

fn install_command(file: &Path) -> Command {
    // A GUI process has no usable terminal for pkexec's fallback password prompt.
    // Let the desktop agent handle authorization, or fail without blocking the player.
    let mut cmd = Command::new("/usr/bin/pkexec");
    cmd.args([
        "--disable-internal-agent",
        "/usr/bin/apt-get",
        "install",
        "--no-remove",
        "-y",
    ])
    .arg(file)
    .stdin(std::process::Stdio::null());
    cmd
}

fn check_install_status(code: Option<i32>) -> Result<(), String> {
    match code {
        Some(0) => Ok(()),
        Some(126) => Err(tr("Update cancelled.").into()),
        Some(127) => Err(tr("Could not authorize the update. Check that your desktop's Polkit agent is running and try again.").into()),
        _ => Err(tr("Debian could not install the update. Please try again.").into()),
    }
}

#[cfg(target_os = "linux")]
pub(super) fn install(file: &Path, version: &str) -> Result<(), String> {
    let file = file.canonicalize().map_err(|e| e.to_string())?;
    verify(&file, version, std::env::consts::ARCH)?;
    let status = install_command(&file)
        .status()
        .map_err(|_| tr("Install pkexec to authorize updates on Debian."))?;
    check_install_status(status.code())?;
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

#[test]
fn requires_desktop_authorization_and_preserves_the_package_path() {
    let file = Path::new("/tmp/Musica cache/package.deb");
    let cmd = install_command(file);
    assert_eq!(cmd.get_program(), "/usr/bin/pkexec");
    assert_eq!(
        cmd.get_args().collect::<Vec<_>>(),
        [
            "--disable-internal-agent",
            "/usr/bin/apt-get",
            "install",
            "--no-remove",
            "-y",
            "/tmp/Musica cache/package.deb"
        ]
    );
}

#[test]
fn cancellation_missing_authorization_and_apt_failure_are_distinct() {
    assert!(check_install_status(Some(0)).is_ok());
    let cancel = check_install_status(Some(126)).unwrap_err();
    let denied = check_install_status(Some(127)).unwrap_err();
    let failed = check_install_status(Some(100)).unwrap_err();
    assert_ne!(cancel, denied);
    assert_ne!(denied, failed);
    assert_ne!(cancel, failed);
    assert!(check_install_status(None).is_err());
}

#[cfg(target_os = "linux")]
#[test]
fn apt_can_read_only_the_finished_package_in_the_temporary_directory() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let package = dir.path().join("Musica.deb");
    let other = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(&package, b"package").unwrap();
    let link = dir.path().join("link.deb");
    std::os::unix::fs::symlink(other.path(), &link).unwrap();
    assert!(allow_apt_read(&dir, &link).is_err());
    assert!(allow_apt_read(&dir, other.path()).is_err());
    allow_apt_read(&dir, &package).unwrap();
    let mode = |p: &Path| p.metadata().unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(dir.path()), 0o711);
    assert_eq!(mode(&package), 0o444);
    assert_eq!(mode(other.path()) & 0o077, 0);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires the .deb built by packaging/debian/ci.sh"]
fn validate_built_package() {
    let package = std::path::PathBuf::from(std::env::var_os("MUSICA_TEST_DEB").unwrap());
    let arch = std::env::consts::ARCH;
    let other = if arch == "aarch64" {
        "x86_64"
    } else {
        "aarch64"
    };
    let version = super::CURRENT.replacen('-', "~", 1);
    assert_eq!(package.file_name().unwrap(), super::deb_name(arch).unwrap());
    verify(&package, &version, arch).unwrap();
    assert!(verify(&package, &version, other).is_err());
    assert!(verify(&package, "not-the-requested-version", arch).is_err());
}
