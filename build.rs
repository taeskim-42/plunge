use std::path::Path;
use std::process::Command;

const OLDEST_MACOS: &str = "14.0";
const EARS: &str = "src/hear.swift";
const SAYS_WHY: &str = "macos/usage.plist";

fn xcrun(what: &[&str]) -> Option<String> {
    let out = Command::new("xcrun")
        .args(["--sdk", "macosx"])
        .args(what)
        .output()
        .ok()?;
    let said = String::from_utf8(out.stdout).ok()?;
    (out.status.success() && !said.trim().is_empty()).then(|| said.trim().to_string())
}

fn build_the_ears(out: &str) -> Result<String, String> {
    let sdk = xcrun(&["--show-sdk-path"]).ok_or("no macOS SDK")?;
    let swiftc = xcrun(&["--find", "swiftc"]).ok_or("no swiftc")?;
    let cpu = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        _ => "x86_64",
    };
    let built = Command::new(swiftc)
        .args(["-parse-as-library", "-O", "-swift-version", "5"])
        .args(["-emit-library", "-static", "-module-name", "PlungeEars"])
        .args(["-target", &format!("{cpu}-apple-macos{OLDEST_MACOS}")])
        .args(["-sdk", &sdk, "-o", &format!("{out}/libplunge_ears.a"), EARS])
        .output()
        .map_err(|e| e.to_string())?;
    match built.status.success() {
        true => Ok(sdk),
        false => Err(String::from_utf8_lossy(&built.stderr).into_owned()),
    }
}

fn main() {
    println!("cargo:rustc-check-cfg=cfg(has_ears)");
    for file in ["build.rs", EARS, SAYS_WHY] {
        println!("cargo:rerun-if-changed={file}");
    }
    println!("cargo:rerun-if-env-changed=PLUNGE_MUST_HAVE_EARS");
    let here = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let why = Path::new(&here).join(SAYS_WHY);
    println!(
        "cargo:rustc-link-arg-bins=-Wl,-sectcreate,__TEXT,__info_plist,{}",
        why.display()
    );
    let out = std::env::var("OUT_DIR").unwrap_or_default();
    match build_the_ears(&out) {
        Ok(sdk) => {
            println!("cargo:rustc-cfg=has_ears");
            println!("cargo:rustc-link-search=native={out}");
            println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
            println!("cargo:rustc-link-lib=static=plunge_ears");
            println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
        }
        Err(why) if std::env::var_os("PLUNGE_MUST_HAVE_EARS").is_some() => {
            panic!("plunge cannot be built with ears: {why}")
        }
        Err(why) => {
            let first = why.lines().next().unwrap_or_default();
            println!(
                "cargo:warning=this plunge will not hear; for that it needs swiftc and the SDK of macOS 26 or newer: {first}"
            )
        }
    }
}
