use std::{fs, io, path::PathBuf, process::Command};

fn main() -> nice_plug_xtask::Result<()> {
    nice_plug_xtask::main()?;
    set_macos_bundle_version()
}

// shortcut: nice-plug-xtask 0.1.1 writes a fixed 1.0.0 into Info.plist; drop this once it uses the crate version.
fn set_macos_bundle_version() -> nice_plug_xtask::Result<()> {
    if !cfg!(target_os = "macos") {
        return Ok(());
    }
    let target = std::env::var("CARGO_TARGET_DIR").unwrap_or_else(|_| "target".into());
    let Ok(bundles) = fs::read_dir(PathBuf::from(target).join("bundled")) else {
        return Ok(());
    };
    for bundle in bundles.flatten().map(|e| e.path()) {
        let plist = bundle.join("Contents/Info.plist");
        let Ok(text) = fs::read_to_string(&plist) else { continue };
        let fixed = text.replace(
            "<string>1.0.0</string>",
            concat!("<string>", env!("CARGO_PKG_VERSION"), "</string>"),
        );
        if fixed == text {
            continue;
        }
        fs::write(&plist, fixed)?;
        // The plist is sealed by the signature, so the bundle has to be signed again.
        if !Command::new("codesign").args(["-f", "-s", "-"]).arg(&bundle).status()?.success() {
            Err(io::Error::other(format!("codesign failed for {}", bundle.display())))?;
        }
    }
    Ok(())
}
