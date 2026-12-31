//! Stable releases of Musica from the project's own GitHub repository.
use crate::i18n::{tr, trf};
use sha2::Digest;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(any(target_os = "linux", test))]
mod debian;
#[cfg(target_os = "macos")]
mod macos;

const REPO: &str = "spcanales/Musica";
/// The version this program is.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Flatpak,
    AppImage,
    Deb,
    Rpm,
    Windows,
    MacOs,
    /// A build outside a recognized package.
    Other,
}

/// The running AppImage's own file, if this is one — checked two ways, because either alone has
/// a real gap. `APPIMAGE` is set by the AppImage runtime itself and names the file exactly, but
/// some app launchers (a desktop menu entry run through systemd or a similar activation path, not
/// a direct double-click) start the program with a trimmed environment that drops it. Failing
/// that, every AppImage still runs its payload from a FUSE mount at `/tmp/.mount_<name><random>`
/// (type 2, what this project builds), which survives a stripped environment since it is a fact
/// about the filesystem path the program is running from, not a variable someone can lose — it
/// just can't say where the original `.AppImage` file itself is, so detection still works (the
/// right package gets offered) but `install()` can't replace it in place and falls back to asking
/// the person to run the new one themselves.
fn appimage_path() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from)
}

fn running_from_appimage_mount() -> bool {
    std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().contains("/.mount_"))
        .unwrap_or(false)
}

/// Whether a package manager itself reports this program installed, by name — tried when the
/// path this copy runs from doesn't say so (some distributions place packaged binaries somewhere
/// other than `/usr/bin`, and a few merge `/usr/bin` into a path that does not literally start
/// with it), since the package manager's own record is the authoritative source either way.
fn package_installed(manager: &str, args: &[&str]) -> bool {
    crate::sys::cmd(manager)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn deb_name(arch: &str) -> Option<&'static str> {
    match arch {
        "aarch64" => Some("Musica-linux-arm64.deb"),
        "x86_64" => Some("Musica-linux-amd64.deb"),
        _ => None,
    }
}

impl Kind {
    /// How this copy of Musica was installed.
    pub fn detect() -> Kind {
        if cfg!(windows) {
            return Kind::Windows;
        }
        if cfg!(target_os = "macos") {
            return Kind::MacOs;
        }
        if std::env::var_os("FLATPAK_ID").is_some()
            || std::path::Path::new("/.flatpak-info").exists()
        {
            return Kind::Flatpak;
        }
        if appimage_path().is_some() || running_from_appimage_mount() {
            return Kind::AppImage;
        }
        let exe = std::env::current_exe().ok();
        let in_usr_bin = exe
            .as_deref()
            .map(|p| p.starts_with("/usr/bin"))
            .unwrap_or(false);
        let has = |tool: &str| crate::sys::cmd(tool).arg("--version").output().is_ok();
        if in_usr_bin && std::path::Path::new("/usr/bin/dpkg").exists() {
            return Kind::Deb;
        }
        if in_usr_bin && has("rpm") {
            return Kind::Rpm;
        }
        // Not (recognizably) in /usr/bin: ask the package manager directly, which knows this
        // program by name regardless of where it actually placed the file.
        if package_installed("dpkg", &["-s", "musica"]) {
            return Kind::Deb;
        }
        if package_installed("rpm", &["-q", "senthym"]) {
            return Kind::Rpm;
        }
        Kind::Other
    }

    /// The file name of this kind's package in a release (Linux packages exist for x86_64 and ARM64).
    pub fn asset_name(&self) -> Option<&'static str> {
        let arm = cfg!(target_arch = "aarch64");
        match self {
            Kind::Flatpak => Some(if arm {
                "Senthym-linux-aarch64.flatpak"
            } else {
                "Senthym-linux-x86_64.flatpak"
            }),
            Kind::AppImage => Some(if arm {
                "Senthym-linux-aarch64.AppImage"
            } else {
                "Senthym-linux-x86_64.AppImage"
            }),
            Kind::Deb => deb_name(std::env::consts::ARCH),
            Kind::Rpm => Some(if arm {
                "Senthym-linux-aarch64.rpm"
            } else {
                "Senthym-linux-x86_64.rpm"
            }),
            Kind::Windows => Some("Senthym-windows.exe"),
            Kind::MacOs => arm.then_some("Musica-arm64.zip"),
            // However this copy got here, the AppImage runs anywhere with nothing to install, so
            // it is still offered — a concrete package to download, never just a web page.
            Kind::Other => cfg!(target_os = "linux").then(|| {
                if arm {
                    "Senthym-linux-aarch64.AppImage"
                } else {
                    "Senthym-linux-x86_64.AppImage"
                }
            }),
        }
    }
}

/// A newer release and the package for this copy.
#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub asset: Option<Asset>,
}

#[derive(Clone, Debug)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// Lowercase hex SHA-256 of the file, as GitHub states it.
    pub sha256: Option<String>,
}

/// Compare stable releases by semantic version, including an installed preview of that release.
fn version(text: &str) -> Option<semver::Version> {
    let text = text.trim().trim_start_matches(['v', 'V']);
    if text.bytes().filter(|c| *c == b'.').count() == 1
        && text.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    {
        return semver::Version::parse(&format!("{text}.0")).ok();
    }
    semver::Version::parse(text).ok()
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (version(candidate), version(current)) {
        (Some(next), Some(now)) => next.pre.is_empty() && next.cmp_precedence(&now).is_gt(),
        _ => false,
    }
}

fn agent() -> ureq::Agent {
    use std::time::Duration;
    ureq::AgentBuilder::new()
        .https_only(true)
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(30))
        .timeout(Duration::from_secs(300))
        .user_agent(&format!("Musica/{CURRENT}"))
        .build()
}

pub fn check(kind: &Kind) -> Result<Option<Release>, String> {
    check_from(kind, CURRENT)
}

pub fn check_from(kind: &Kind, installed: &str) -> Result<Option<Release>, String> {
    let response = agent()
        .get(&format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .set("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(15))
        .call()
        .map_err(|e| trf("Couldn't reach GitHub ({})", &[&e]))?;
    let json = serde_json::from_reader(response.into_reader().take(2 * 1024 * 1024))
        .map_err(|e| e.to_string())?;
    parse_release(&json, kind, installed)
}

fn parse_release(
    v: &serde_json::Value,
    kind: &Kind,
    installed: &str,
) -> Result<Option<Release>, String> {
    if v["draft"] == true || v["prerelease"] == true {
        return Ok(None);
    }
    let tag = v["tag_name"]
        .as_str()
        .ok_or(tr("GitHub's answer had no version"))?;
    let number = tag.strip_prefix(['v', 'V']).unwrap_or(tag);
    let ver = semver::Version::parse(number).map_err(|_| tr("GitHub's answer had no version"))?;
    if !ver.build.is_empty() || !is_newer(number, installed) {
        return Ok(None);
    }
    let url = |name: &str| format!("https://github.com/{REPO}/releases/download/{tag}/{name}");
    let find = |name: &str| {
        v["assets"].as_array()?.iter().find(|a| {
            a["name"] == name && a["state"] == "uploaded" && a["browser_download_url"] == url(name)
        })
    };
    let asset = if let Some((name, a)) = kind
        .asset_name()
        .and_then(|name| find(name).map(|a| (name, a)))
    {
        let size = a["size"]
            .as_u64()
            .filter(|n| (1..=512 * 1024 * 1024).contains(n))
            .ok_or(tr("The update package size is invalid."))?;
        let sha256 = match a["digest"].as_str() {
            Some(digest) => Some(normalize_hash(
                digest.strip_prefix("sha256:").unwrap_or(""),
            )?),
            None if find(&format!("{name}.sha256")).is_some() => None,
            None => return Err(tr("The update has no valid checksum.").into()),
        };
        Some(Asset {
            name: name.into(),
            url: url(name),
            size,
            sha256,
        })
    } else {
        None
    };
    Ok(Some(Release {
        version: number.to_string(),
        asset,
    }))
}

fn normalize_hash(hash: &str) -> Result<String, String> {
    if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(hash.to_ascii_lowercase())
    } else {
        Err(tr("The update has no valid checksum.").into())
    }
}

fn parse_checksum(text: &str, name: &str) -> Result<String, String> {
    let mut fields = text.split_whitespace();
    let hash = fields.next().unwrap_or_default();
    if fields.next() != Some(name) || fields.next().is_some() {
        return Err(tr("The update has no valid checksum.").into());
    }
    normalize_hash(hash)
}

/// The sidecar is used only for older GitHub responses without an asset digest.
fn expected_hash(asset: &Asset) -> Result<String, String> {
    if let Some(hash) = &asset.sha256 {
        return normalize_hash(hash);
    }
    let mut text = String::new();
    agent()
        .get(&format!("{}.sha256", asset.url))
        .call()
        .map_err(|e| trf("Couldn't download the update ({})", &[&e]))?
        .into_reader()
        .take(1024)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    parse_checksum(&text, &asset.name)
}

fn write_verified(
    mut reader: impl Read,
    asset: &Asset,
    hash: &str,
    got: &AtomicU64,
    dir: &Path,
) -> Result<PathBuf, String> {
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    let mut sha = sha2::Sha256::new();
    let mut buf = vec![0u8; 128 * 1024];
    let mut total = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| trf("The download stopped ({})", &[&e]))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > asset.size {
            return Err(
                tr("The download is bigger than it should be, so it was thrown away").into(),
            );
        }
        tmp.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        sha.update(&buf[..n]);
        got.store(total, Ordering::Relaxed);
    }
    if total != asset.size {
        return Err(tr("The download is incomplete, please try again").into());
    }
    if format!("{:x}", sha.finalize()) != hash {
        return Err(tr("The download doesn't match its checksum, so it was not kept").into());
    }
    let file = dir.join(&asset.name);
    tmp.persist(&file).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    if asset.name.ends_with(".AppImage") {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    Ok(file)
}

pub fn download(rel: &Release, got: &AtomicU64, dir: &Path) -> Result<PathBuf, String> {
    let asset = rel.asset.as_ref().ok_or(tr(
        "This release has no package for how Musica is installed here",
    ))?;
    let hash = expected_hash(asset)?;
    let response = agent()
        .get(&asset.url)
        .call()
        .map_err(|e| trf("Couldn't download the update ({})", &[&e]))?;
    write_verified(response.into_reader(), asset, &hash, got, dir)
}

// Keep partially downloaded files and unpacked bundles private and out of Spotlight.
fn staging(parent: &Path) -> std::io::Result<tempfile::TempDir> {
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    builder
        .prefix(".musica-update-")
        .suffix(".noindex")
        .tempdir_in(parent)
}

pub fn apply(kind: &Kind, rel: &Release, got: &AtomicU64) -> Result<Outcome, String> {
    if !is_newer(&rel.version, CURRENT)
        || rel.asset.as_ref().map(|a| a.name.as_str()) != kind.asset_name()
    {
        return Err(tr("This update is not compatible with your installation.").into());
    }
    // The _apt account cannot traverse a private home directory.
    let dir = match kind {
        #[cfg(target_os = "linux")]
        Kind::Deb => staging(Path::new("/var/tmp")),
        _ => staging(&crate::store::cache_dir()),
    }
    .map_err(|e| e.to_string())?;
    let path = download(rel, got, dir.path())?;
    #[cfg(target_os = "linux")]
    if matches!(kind, Kind::Deb) {
        debian::allow_apt_read(&dir, &path).map_err(|e| e.to_string())?;
    }
    let data = crate::store::data_dir();
    let lib = data.join("library.json");
    if lib.is_file() {
        let mut backup = tempfile::NamedTempFile::new_in(&data).map_err(|e| e.to_string())?;
        std::io::copy(
            &mut std::fs::File::open(lib).map_err(|e| e.to_string())?,
            &mut backup,
        )
        .map_err(|e| e.to_string())?;
        backup
            .persist(data.join("library.json.before-update"))
            .map_err(|e| e.to_string())?;
    }
    let outcome = install(kind, &path, &rel.version)?;
    // A desktop package installer may still be reading the file.
    if outcome.relaunch.is_none() {
        let _ = dir.keep();
    }
    Ok(outcome)
}

/// What installing did: what to tell the person, and what to start once Musica has closed.
pub struct Outcome {
    pub text: String,
    /// The program (and arguments) to open once this one has shut down; `None` when the person has to
    /// finish the install themselves.
    pub relaunch: Option<(PathBuf, Vec<String>)>,
}

fn done(text: &str, program: PathBuf, args: &[&str]) -> Outcome {
    Outcome {
        text: text.to_string(),
        relaunch: Some((program, args.iter().map(|a| a.to_string()).collect())),
    }
}

fn manual(text: &str) -> Outcome {
    Outcome {
        text: text.to_string(),
        relaunch: None,
    }
}

/// Run a command that may ask for the person's password (polkit); true when it succeeded.
fn ok(mut c: std::process::Command) -> bool {
    c.stdin(std::process::Stdio::null())
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Install the downloaded package in place, the way each kind allows. The person's library, sign-in and
/// settings live in their own data folder, apart from the program, so the new version simply reads them.
/// A copy of the library is kept next to it first, in case anything goes wrong.
fn install(kind: &Kind, file: &Path, _version: &str) -> Result<Outcome, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let opened = |text: &str| {
        crate::sys::open_path(file);
        manual(text)
    };
    Ok(match kind {
        Kind::AppImage => {
            // Only the real `APPIMAGE` path can be replaced in place; detection also accepts
            // running from the mount alone (see `running_from_appimage_mount`), which correctly
            // offers the package but never gives a path to overwrite — the honest fallback is
            // the same one already used when nothing more specific is known at all.
            let Some(current) = appimage_path() else {
                return Ok(opened(crate::i18n::tr(
                    "Downloaded. Run the new AppImage to update.",
                )));
            };
            let staged = current.with_extension("update");
            std::fs::copy(file, &staged)
                .map_err(|e| crate::i18n::trf("Couldn't replace the AppImage ({})", &[&e]))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755));
            }
            std::fs::rename(&staged, &current)
                .map_err(|e| crate::i18n::trf("Couldn't replace the AppImage ({})", &[&e]))?;
            done(
                crate::i18n::tr("Updated. Opening the new version…"),
                current,
                &[],
            )
        }
        Kind::Windows => {
            // A running .exe can be renamed but not overwritten: move it aside, put the new one in its place.
            let old = exe.with_extension("exe.old");
            let _ = std::fs::remove_file(&old);
            let swapped = std::fs::rename(&exe, &old).is_ok() && std::fs::copy(file, &exe).is_ok();
            if swapped {
                done(
                    crate::i18n::tr("Updated. Opening the new version…"),
                    exe,
                    &[],
                )
            } else {
                if old.exists() && !exe.exists() {
                    let _ = std::fs::rename(&old, &exe);
                }
                opened(crate::i18n::tr(
                    "Downloaded. Close Musica and run the new file to update.",
                ))
            }
        }
        #[cfg(target_os = "macos")]
        Kind::MacOs => {
            let bundle = macos::replace(&exe, file, _version)?;
            done(
                tr("Updated. Opening the new version…"),
                PathBuf::from("/usr/bin/open"),
                &["-n", &bundle.to_string_lossy()],
            )
        }
        #[cfg(target_os = "linux")]
        Kind::Deb => {
            debian::install(file, _version)?;
            done(
                tr("Updated. Opening the new version…"),
                PathBuf::from("/usr/bin/musica"),
                &[],
            )
        }
        #[allow(unreachable_patterns)]
        Kind::MacOs | Kind::Deb => {
            return Err(tr("This update is not compatible with your installation.").into())
        }
        Kind::Rpm => {
            let mut c = crate::sys::cmd("pkexec");
            c.args(["rpm", "-U", "--replacepkgs"]).arg(file);
            if ok(c) {
                done(
                    crate::i18n::tr("Updated. Opening the new version…"),
                    exe,
                    &[],
                )
            } else {
                opened(crate::i18n::tr("Downloaded. Finish the install in the window that opened, then open Musica again."))
            }
        }
        Kind::Flatpak => {
            // From inside the sandbox the host's flatpak is reached through flatpak-spawn, when allowed.
            let mut c = crate::sys::cmd("flatpak-spawn");
            c.args([
                "--host",
                "flatpak",
                "install",
                "--user",
                "-y",
                "--noninteractive",
                "--reinstall",
            ])
            .arg(file);
            if ok(c) {
                done(
                    crate::i18n::tr("Updated. Opening the new version…"),
                    PathBuf::from("flatpak-spawn"),
                    &["--host", "flatpak", "run", "io.github.fabox_os.Senthym"],
                )
            } else {
                opened(crate::i18n::tr("Downloaded. Finish the install in the window that opened, then open Musica again."))
            }
        }
        // However this copy got here, the AppImage downloaded above needs nothing installed:
        // just run it (it is already marked executable).
        Kind::Other => opened(crate::i18n::tr(
            "Downloaded. Run the new AppImage to update.",
        )),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("1.1", "1.0.0"));
        assert!(is_newer("v1.0.1", "1.0"));
        assert!(is_newer("2.0", "1.9.9"));
        assert!(is_newer("1.10", "1.9"));
        assert!(!is_newer("1.0", "1.0.0"));
        assert!(!is_newer("1.0.0", "1.0"));
        assert!(!is_newer("0.9", "1.0.0"));
        assert!(!is_newer("nightly", "1.0.0"));
    }

    #[test]
    fn asset_name_always_offers_something_on_linux() {
        // Whatever this copy turns out to be, a Linux build always has at least the AppImage to
        // fall back to — the gap that used to send a person to a plain web page instead
        // (issue: "checking for updates it opens the releases page").
        if cfg!(target_os = "linux") {
            for k in [
                Kind::Flatpak,
                Kind::AppImage,
                Kind::Deb,
                Kind::Rpm,
                Kind::Other,
            ] {
                assert!(
                    k.asset_name().is_some(),
                    "{k:?} should still offer a package on Linux"
                );
            }
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn package_installed_checks_the_real_package_manager() {
        // Not mocked: asks this machine's actual dpkg about a package that is certainly
        // installed (bash) and one that certainly is not, so the mechanism itself is proven,
        // not just its call shape.
        if std::path::Path::new("/usr/bin/dpkg").exists() {
            assert!(package_installed("dpkg", &["-s", "bash"]));
            assert!(!package_installed(
                "dpkg",
                &["-s", "senthym-definitely-not-a-real-package"]
            ));
        }
    }
    fn github_fixture() -> serde_json::Value {
        let name = Kind::Deb.asset_name().unwrap();
        serde_json::json!({
          "tag_name": "v1.5.2", "draft": false, "prerelease":false,
          "assets": [{
              "name": name, "state":"uploaded", "size": 4,
              "browser_download_url": format!("https://github.com/{REPO}/releases/download/v1.5.2/{name}"),
              "digest": format!("sha256:{:x}",sha2::Sha256::digest(b"data"))
          }]
        })
    }

    #[test]
    fn only_stable_newer_releases_are_offered() {
        let mut v = github_fixture();
        let check = |v: &serde_json::Value| parse_release(v, &Kind::Deb, "1.5.1").unwrap();
        assert!(check(&v).unwrap().asset.is_some());
        assert!(parse_release(&v, &Kind::Deb, "1.5.2").unwrap().is_none());
        assert!(parse_release(&v, &Kind::Deb, "1.5.2-dev.1")
            .unwrap()
            .is_some());
        assert!(parse_release(&v, &Kind::Deb, "1.5.2+local")
            .unwrap()
            .is_none());
        for key in ["draft", "prerelease"] {
            v[key] = true.into();
            assert!(check(&v).is_none());
            v[key] = false.into();
        }
        v["tag_name"] = "v1.6.0-rc.1".into();
        assert!(check(&v).is_none());
        v["tag_name"] = "nightly".into();
        assert!(parse_release(&v, &Kind::Deb, "1.5.1").is_err());
    }

    #[test]
    fn select_only_matching_packages_from_the_exact_repository_and_tag() {
        assert_eq!(deb_name("aarch64"), Some("Musica-linux-arm64.deb"));
        assert_eq!(deb_name("x86_64"), Some("Musica-linux-amd64.deb"));
        assert_eq!(deb_name("arm"), None);
        let mut v = github_fixture();
        let check = |v: &serde_json::Value| {
            parse_release(v, &Kind::Deb, "1.5.1")
                .unwrap()
                .unwrap()
                .asset
        };
        v["assets"][0]["state"] = "new".into();
        assert!(check(&v).is_none());
        v["assets"][0]["state"] = "uploaded".into();
        v["assets"][0]["browser_download_url"] =
            "https://github.com/spcanales/Musica/releases/download/v1.5.0/other.deb".into();
        assert!(check(&v).is_none());
        v["assets"][0]["browser_download_url"] = "https://example.com/update.deb".into();
        assert!(check(&v).is_none());
        #[cfg(target_arch = "aarch64")]
        {
            v["assets"][0]["name"] = "Musica-arm64.zip".into();
            v["assets"][0]["browser_download_url"] =
                "https://github.com/spcanales/Musica/releases/download/v1.5.2/Musica-arm64.zip"
                    .into();
            let mac = parse_release(&v, &Kind::MacOs, "1.5.1").unwrap().unwrap();
            assert_eq!(mac.asset.unwrap().name, "Musica-arm64.zip");
            assert!(check(&v).is_none());
        }
    }

    #[test]
    fn checksum_is_required_and_the_sidecar_must_name_the_right_file() {
        let mut v = github_fixture();
        let check = |v: &serde_json::Value| parse_release(v, &Kind::Deb, "1.5.0");
        v["assets"][0]["digest"] = "sha256:00".into();
        assert!(check(&v).is_err());
        v["assets"][0]["digest"] = serde_json::Value::Null;
        assert!(check(&v).is_err());
        let name = Kind::Deb.asset_name().unwrap();
        let url = format!("https://github.com/{REPO}/releases/download/v1.5.2/{name}.sha256");
        v["assets"].as_array_mut().unwrap().push(serde_json::json!({
            "name":format!("{name}.sha256"), "state":"uploaded", "browser_download_url":url
        }));
        assert!(check(&v).unwrap().unwrap().asset.unwrap().sha256.is_none());
        let hash = "a".repeat(64);
        assert_eq!(
            parse_checksum(&format!("{hash}  {name}\n"), name).unwrap(),
            hash
        );
        assert!(parse_checksum(&format!("{hash}  other.deb"), name).is_err());
    }

    #[test]
    fn incomplete_oversized_and_modified_downloads_never_replace_a_file() {
        let tmp = tempfile::tempdir().unwrap();
        let a = parse_release(&github_fixture(), &Kind::Deb, "1.5.0")
            .unwrap()
            .unwrap()
            .asset
            .unwrap();
        let path = tmp.path().join(&a.name);
        std::fs::write(&path, b"old").unwrap();
        let got = AtomicU64::new(0);
        let hash = expected_hash(&a).unwrap();
        for bytes in ["dat", "data!", "oops"] {
            assert!(write_verified(bytes.as_bytes(), &a, &hash, &got, tmp.path()).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), b"old");
            assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
        }
        assert_eq!(
            write_verified(&b"data"[..], &a, &hash, &got, tmp.path()).unwrap(),
            path
        );
        assert_eq!(std::fs::read(path).unwrap(), b"data");
        assert_eq!(got.load(Ordering::Relaxed), 4);
    }

    #[test]
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    fn previous_disabled_stub_does_not_override_the_new_preference() {
        use crate::store::Settings;
        assert!(Settings::default().check_updates);
        let mut prefs: Settings = serde_json::from_str(r#"{"check_updates":false}"#).unwrap();
        assert!(prefs.check_updates);
        prefs.check_updates = false;
        let saved = serde_json::to_string(&prefs).unwrap();
        assert!(
            !serde_json::from_str::<Settings>(&saved)
                .unwrap()
                .check_updates
        );
    }
}
