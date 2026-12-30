// On macOS, compile the Swift part (macos/NowPlaying.swift) and link it in.
// On Windows, put the Senthym icon and name inside the .exe. Nothing happens on other systems.
fn main() {
    // The target, not the machine building: each processor of the universal app gets its own copy.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        swift();
    }
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Senthym");
        res.set("FileDescription", "Senthym");
        res.set("FileVersion", "1.2");
        res.set("ProductVersion", "1.2");
        res.set_version_info(winresource::VersionInfo::FILEVERSION, 0x0001_0002_0000_0000);
        res.set_version_info(winresource::VersionInfo::PRODUCTVERSION, 0x0001_0002_0000_0000);
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the icon: {e}");
        }
    }
}

fn swift() {
    use std::process::Command;
    let source = "macos/NowPlaying.swift";
    println!("cargo:rerun-if-changed={source}");
    let out = std::env::var("OUT_DIR").unwrap();
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        _ => "x86_64",
    };
    let xcrun = |args: &[&str]| {
        let o = Command::new("xcrun").args(args).output().expect("xcrun (Xcode command line tools) is needed to build for macOS");
        assert!(o.status.success(), "xcrun {args:?} failed");
        String::from_utf8(o.stdout).unwrap().trim().to_string()
    };
    let sdk = xcrun(&["--sdk", "macosx", "--show-sdk-path"]);
    let swiftc = xcrun(&["--find", "swiftc"]);
    let ok = Command::new(&swiftc)
        .args(["-emit-library", "-static", "-parse-as-library", "-O", "-module-name", "SenthymNowPlaying"])
        .args(["-target", &format!("{arch}-apple-macosx11.0"), "-sdk", &sdk])
        .args(["-o", &format!("{out}/libsenthym_nowplaying.a"), source])
        .status()
        .expect("could not run swiftc")
        .success();
    assert!(ok, "swiftc failed on {source}");
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-lib=static=senthym_nowplaying");
    // The Swift runtime comes with macOS; the toolchain holds the parts for older systems.
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
    if let Some(usr) = std::path::Path::new(&swiftc).parent().and_then(|bin| bin.parent()) {
        println!("cargo:rustc-link-search=native={}/lib/swift/macosx", usr.display());
    }
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    for framework in ["AppKit", "Foundation", "MediaPlayer"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}
