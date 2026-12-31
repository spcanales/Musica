//! Prepare a complete bundle beside the existing one and exchange them atomically on macOS.
use super::{tr, trf};
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const EXE: &str = "Contents/MacOS/Musica";

fn incompatible() -> String {
    tr("This update is not compatible with your installation.").into()
}

fn property(bundle: &Path, key: &str) -> Result<String, String> {
    let output = Command::new("/usr/bin/plutil")
        .args(["-extract", key, "raw"])
        .arg(bundle.join("Contents/Info.plist"))
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(incompatible());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn validate(bundle: &Path, version: &str) -> Result<(), String> {
    if property(bundle, "CFBundleIdentifier")? != "local.musica.player"
        || property(bundle, "CFBundleShortVersionString")? != version
        || property(bundle, "CFBundleExecutable")? != "Musica"
    {
        return Err(incompatible());
    }
    for required in [
        "Contents/Info.plist",
        EXE,
        "Contents/Helpers/yt-dlp",
        "Contents/Resources/stream_worker.py",
    ] {
        let path = bundle.join(required);
        if !path.is_file() || path.canonicalize().ok().as_ref() != Some(&path) {
            return Err(incompatible());
        }
    }
    if !Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(bundle)
        .output()
        .is_ok_and(|r| r.status.success())
    {
        return Err(tr("The signature of the new app is invalid.").into());
    }
    let out = Command::new(bundle.join(EXE))
        .arg("--version")
        .output()
        .map_err(|_| incompatible())?;
    if !out.status.success()
        || String::from_utf8_lossy(&out.stdout).trim() != format!("Musica {version}")
    {
        return Err(incompatible());
    }
    Ok(())
}

fn swap(old: &Path, new: &Path) -> std::io::Result<()> {
    let old = CString::new(old.as_os_str().as_bytes())?;
    let new = CString::new(new.as_os_str().as_bytes())?;
    // SAFETY: both C strings live through the call. RENAME_SWAP cannot leave either path missing.
    if unsafe { libc::renamex_np(old.as_ptr(), new.as_ptr(), libc::RENAME_SWAP) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

pub(super) fn replace(exe: &Path, zip: &Path, version: &str) -> Result<PathBuf, String> {
    let current = exe
        .ancestors()
        .nth(3)
        .filter(|p| p.extension().is_some_and(|e| e == "app") && p.join(EXE) == exe)
        .ok_or_else(incompatible)?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if property(&current, "CFBundleIdentifier")? != "local.musica.player" {
        return Err(incompatible());
    }
    let parent = current.parent().ok_or_else(incompatible)?;
    let stage = super::staging(parent)
        .map_err(|_| tr("Move Musica to your Applications folder and try again."))?;
    if !Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(zip)
        .arg(stage.path())
        .output()
        .is_ok_and(|r| r.status.success())
    {
        return Err(tr("The update could not be unpacked.").into());
    }
    let new = stage.path().join("Musica.app");
    validate(&new, version)?;
    swap(&current, &new).map_err(|e| trf("Could not replace Musica ({}).", &[&e]))?;
    if let Err(err) = validate(&current, version) {
        if swap(&current, &new).is_err() {
            // Keep the original if even the system could not exchange the two back.
            let original = stage.keep().join("Musica.app");
            return Err(trf(
                "Restore the original app from {}",
                &[&original.display()],
            ));
        }
        return Err(err);
    }
    Ok(current)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exchange_can_be_rolled_back() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (tmp.path().join("A.app"), tmp.path().join("B.app"));
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();
        std::fs::write(a.join("version"), "old").unwrap();
        std::fs::write(b.join("version"), "new").unwrap();
        swap(&a, &b).unwrap();
        assert_eq!(std::fs::read_to_string(a.join("version")).unwrap(), "new");
        swap(&a, &b).unwrap();
        assert_eq!(std::fs::read_to_string(a.join("version")).unwrap(), "old");
    }
}

/// Exercise the real installer with an already verified release, never the live application.
#[test]
#[ignore = "requires a verified Musica ARM64 release ZIP and its version"]
fn replace_isolated_bundle() {
    let zip = PathBuf::from(std::env::var_os("MUSICA_TEST_RELEASE_ZIP").unwrap());
    let version = std::env::var("MUSICA_TEST_RELEASE_VERSION").unwrap();
    let temp = tempfile::Builder::new()
        .suffix(".noindex")
        .tempdir()
        .unwrap();
    let tmp = temp.path().canonicalize().unwrap();
    let app = tmp.join("Musica con espacios.app");
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::write(
        app.join("Contents/Info.plist"),
        include_bytes!("../../macos/Info.plist"),
    )
    .unwrap();
    let exe = app.join(EXE);
    std::fs::write(&exe, b"original").unwrap();
    assert!(replace(&exe, &zip, "0.0.0").is_err());
    assert_eq!(std::fs::read(&exe).unwrap(), b"original");
    assert_eq!(replace(&exe, &zip, &version).unwrap(), app);
    validate(&app, &version).unwrap();
    assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 1);
}
