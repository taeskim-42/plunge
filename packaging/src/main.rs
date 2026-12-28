use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const TARGETS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-apple-darwin"];
const OLDEST_MACOS: &str = "14.0";
const IDENTIFIER: &str = "studio.darak.plunge";
const FORMULA: &str = include_str!("../plunge.rb.in");
const NOTICE_NAMES: [&str; 6] = [
    "LICENSE",
    "LICENCE",
    "COPYING",
    "NOTICE",
    "COPYRIGHT",
    "UNLICENSE",
];

const ARCHIVE: &str = "plunge-macos-universal.tar.gz";

type Done<T> = Result<T, String>;

fn run(command: &mut Command) -> Done<String> {
    let shown = format!("{command:?}").chars().take(160).collect::<String>();
    let out = command
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("{shown}: {e}"))?;
    match out.status.success() {
        true => Ok(String::from_utf8_lossy(&out.stdout).trim().to_string()),
        false => Err(format!("{shown} failed")),
    }
}

fn env(name: &str) -> Done<String> {
    std::env::var(name).map_err(|_| format!("{name} is not set"))
}

fn tool(name: &str) -> Done<PathBuf> {
    std::env::split_paths(&env("PATH")?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|file| file.is_file())
        .ok_or(format!("{name} is not in PATH"))
}

const KEPT: [&str; 7] = [
    "HOME",
    "PATH",
    "TMPDIR",
    "CARGO_HOME",
    "RUSTUP_HOME",
    "RUSTUP_TOOLCHAIN",
    "CARGO_BUILD_JOBS",
];

fn plain(name: &str) -> Done<Command> {
    let mut command = Command::new(tool(name)?);
    command
        .env_clear()
        .envs(KEPT.iter().filter_map(|k| Some((k, std::env::var_os(k)?))))
        .env("RUSTC_WRAPPER", "")
        .env("RUSTC_WORKSPACE_WRAPPER", "");
    Ok(command)
}

fn cargo_home() -> Done<String> {
    env("CARGO_HOME").or_else(|_| env("HOME").map(|h| format!("{h}/.cargo")))
}

fn metadata(root: &Path) -> Done<Value> {
    let text = run(plain("cargo")?.current_dir(root).args([
        "metadata",
        "--format-version=1",
        "--locked",
    ]))?;
    serde_json::from_str(&text).map_err(|e| format!("cargo metadata: {e}"))
}

fn linked(root: &Path, target: &str) -> Done<BTreeSet<String>> {
    let tree = run(plain("cargo")?
        .current_dir(root)
        .args(["tree", "--locked", "--edges=normal", "--prefix=none"])
        .args(["--format={p}", "--target", target]))?;
    Ok(tree
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once(" v")?;
            Some(format!("{name} {}", rest.split_whitespace().next()?))
        })
        .collect())
}

const BUILT: [&str; 3] = [
    "!! target/",
    "!! packaging/target/",
    "!! bench/agents/target/",
];

fn same_as_tag(root: &Path, version: &str) -> Done<()> {
    let tag = format!("v{version}");
    let git = |args: &[&str]| run(Command::new("/usr/bin/git").current_dir(root).args(args));
    git(&["diff", "--quiet", &tag, "--"])
        .map_err(|_| format!("a file differs from the tag {tag}, or the tag is missing"))?;
    let listed = git(&[
        "status",
        "--porcelain",
        "--untracked-files=all",
        "--ignored",
    ])?;
    let built = |line: &&str| BUILT.iter().any(|dir| line.trim_start().starts_with(dir));
    let extra: Vec<&str> = listed.lines().filter(|l| !built(l)).collect();
    let extra = extra.join("\n");
    match extra.is_empty() {
        true => Ok(()),
        false => Err(format!("files that are not in the tag {tag}:\n{extra}")),
    }
}

fn build(root: &Path, target: &str) -> Done<PathBuf> {
    let flags = [(cargo_home()?, "cargo"), (root.display().to_string(), ".")]
        .map(|(from, to)| format!("--remap-path-prefix={from}={to}"))
        .join("\u{1f}");
    let target_dir = root.join("target/for-the-package");
    run(plain("cargo")?
        .current_dir(root)
        .args(["build", "--release", "--locked", "--target", target])
        .arg("--target-dir")
        .arg(&target_dir)
        .env("CARGO_ENCODED_RUSTFLAGS", flags)
        .env("PLUNGE_MUST_HAVE_EARS", "1")
        .env("MACOSX_DEPLOYMENT_TARGET", OLDEST_MACOS))?;
    Ok(target_dir.join(target).join("release/plunge"))
}

fn notice_files(dir: &Path, depth: usize) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    entries
        .into_iter()
        .flat_map(|path| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_uppercase())
                .unwrap_or_default();
            match path.is_dir() {
                true if depth > 0 => notice_files(&path, depth - 1),
                false
                    if !name.ends_with(".RS")
                        && NOTICE_NAMES.iter().any(|n| name.starts_with(n)) =>
                {
                    vec![path]
                }
                _ => Vec::new(),
            }
        })
        .collect()
}

fn licence_text(package: &Value) -> Done<String> {
    let text = |k: &str| package[k].as_str().unwrap_or_default();
    let project = text("repository").trim_end_matches('/').rsplit('/').next();
    let kept = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("licenses")
        .join(format!("{}.txt", project.unwrap_or_default()));
    let own = Path::new(text("manifest_path"))
        .parent()
        .map(|dir| notice_files(dir, 4))
        .unwrap_or_default();
    let files = match own.is_empty() {
        true => vec![kept.clone()],
        false => own,
    };
    files
        .iter()
        .map(|f| std::fs::read(f).map(|b| String::from_utf8_lossy(&b).trim().to_string()))
        .collect::<Result<Vec<_>, _>>()
        .map(|texts| format!("{}\n\n{}", text("license"), texts.join("\n\n")))
        .map_err(|_| {
            format!(
                "no licence text for {}; add {}",
                text("name"),
                kept.display()
            )
        })
}

fn notices(packages: &BTreeMap<String, &Value>, linked: &BTreeSet<String>) -> Done<String> {
    let rule = "=".repeat(78);
    let sections = linked
        .iter()
        .map(|title| {
            let package = packages.get(title).ok_or(format!("{title} is unknown"))?;
            Ok(format!(
                "{rule}\n{title}\n{rule}\n\n{}\n",
                licence_text(package)?
            ))
        })
        .collect::<Done<Vec<_>>>()?;
    Ok(format!(
        "plunge is MIT OR Apache-2.0. The binary also contains these packages.\n\n{}",
        sections.join("\n")
    ))
}

fn names_this_mac(binary: &Path) -> Done<()> {
    let home = env("HOME")?;
    let bytes = std::fs::read(binary).map_err(|e| e.to_string())?;
    let found = |what: &str| bytes.windows(what.len()).any(|w| w == what.as_bytes());
    match found(&home) {
        true => Err(format!("the binary still contains the folder name {home}")),
        false => Ok(()),
    }
}

fn is_protected(binary: &Path) -> Done<()> {
    let shown = |what: &[&str]| {
        let out = Command::new("/usr/bin/codesign")
            .args(what)
            .arg(binary)
            .output()
            .map_err(|e| e.to_string())?;
        let said = [out.stdout, out.stderr].concat();
        Ok::<String, String>(String::from_utf8_lossy(&said).into_owned())
    };
    let keys = shown(&["-d", "--entitlements", "-", "--xml"])?;
    let flags = shown(&["-dv"])?;
    let wanted = [
        (
            &keys,
            "com.apple.security.hardened-process.platform-restrictions",
        ),
        (&flags, "runtime"),
    ];
    match wanted.iter().find(|(said, what)| !said.contains(what)) {
        Some((_, what)) => Err(format!("the signed program lacks {what}")),
        None => Ok(()),
    }
}

fn project() -> Done<&'static Path> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("no project folder".into())
}

fn own_package(meta: &Value) -> Done<(&str, &str)> {
    meta["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["id"] == meta["resolve"]["root"])
        .and_then(|p| Some((p["name"].as_str()?, p["version"].as_str()?)))
        .ok_or("no version".into())
}

fn sha256(archive: &Path) -> Done<String> {
    let sum = run(Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .arg(archive))?;
    let sha = sum.split_whitespace().next().ok_or("no checksum")?;
    Ok(sha.to_string())
}

fn same_as_archive(formula: &str, version: &str, sha: &str) -> Done<()> {
    let address = format!("/releases/download/v{version}/{ARCHIVE}\"");
    let named = |what: &str| formula.lines().filter(|l| l.contains(what)).count() == 1;
    match (named(&address), named(&format!("sha256 \"{sha}\""))) {
        (true, true) => Ok(()),
        (false, _) => Err(format!("the formula does not install version {version}")),
        _ => Err(format!("the sha256 in the formula is not {sha}")),
    }
}

fn same_in_notes(notes: &str, sha: &str) -> Done<()> {
    match (notes.contains("@SHA256@"), notes.matches(sha).count()) {
        (false, 1) => Ok(()),
        (true, _) => Err("the release notes still say @SHA256@".into()),
        (_, n) => Err(format!(
            "the release notes name the sha256 {sha} {n} times, not once"
        )),
    }
}

fn check(formula: &str, archive: &str, notes: Option<&str>) -> Done<String> {
    let meta = metadata(project()?)?;
    let (_, version) = own_package(&meta)?;
    let text = std::fs::read_to_string(formula).map_err(|e| format!("{formula}: {e}"))?;
    let sha = sha256(Path::new(archive))?;
    same_as_archive(&text, version, &sha)?;
    let Some(notes) = notes else {
        return Ok(format!(
            "the formula installs plunge {version}, {sha}; the release notes were not looked at"
        ));
    };
    let notes = std::fs::read_to_string(notes).map_err(|e| format!("{notes}: {e}"))?;
    same_in_notes(&notes, &sha)?;
    Ok(format!(
        "the formula installs plunge {version} and the release notes name the same file, {sha}"
    ))
}

fn package() -> Done<String> {
    let root = project()?;
    let out = root.join("target/package");
    let _ = std::fs::remove_dir_all(&out);
    let meta = metadata(root)?;
    let packages: BTreeMap<String, &Value> = meta["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            Some((
                format!("{} {}", p["name"].as_str()?, p["version"].as_str()?),
                p,
            ))
        })
        .collect();
    let (name, version) = own_package(&meta)?;
    let own = &format!("{name} {version}");
    same_as_tag(root, version)?;
    let mut linked = TARGETS
        .iter()
        .map(|t| linked(root, t))
        .collect::<Done<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect::<BTreeSet<_>>();
    linked.remove(own);
    let notices = notices(&packages, &linked)?;
    println!("building with {}", tool("cargo")?.display());
    let _ = std::fs::remove_dir_all(root.join("target/for-the-package"));
    let builds = TARGETS
        .iter()
        .map(|t| build(root, t))
        .collect::<Done<Vec<_>>>()?;

    let licenses = out.join("licenses");
    std::fs::create_dir_all(&licenses).map_err(|e| e.to_string())?;
    let binary = out.join("plunge");
    run(Command::new("/usr/bin/lipo")
        .args(["-create", "-output"])
        .arg(&binary)
        .args(&builds))?;
    names_this_mac(&binary)?;
    let signer = env("PLUNGE_SIGN_ID").unwrap_or_else(|_| "-".into());
    let timestamp = match signer.as_str() {
        "-" => "--timestamp=none",
        _ => "--timestamp",
    };
    run(Command::new("/usr/bin/codesign")
        .args(["--force", "--options", "runtime", timestamp])
        .args(["--identifier", IDENTIFIER, "--sign", &signer])
        .arg("--entitlements")
        .arg(root.join("packaging/plunge.entitlements"))
        .arg(&binary))?;
    is_protected(&binary)?;
    let says = run(Command::new(&binary).arg("--version"))?;
    if says != format!("plunge {version}") {
        return Err(format!(
            "the signed program says {says:?}, not plunge {version}"
        ));
    }

    std::fs::write(licenses.join("THIRD-PARTY.txt"), notices).map_err(|e| e.to_string())?;
    let sysroot = run(plain("rustc")?
        .current_dir(root)
        .args(["--print", "sysroot"]))?;
    let copies = [
        (root.join("LICENSE-MIT"), "LICENSE-MIT"),
        (root.join("LICENSE-APACHE"), "LICENSE-APACHE"),
        (
            Path::new(&sysroot).join("share/doc/rust/COPYRIGHT-library.html"),
            "rust-standard-library.html",
        ),
    ];
    for (from, to) in copies {
        std::fs::copy(&from, licenses.join(to)).map_err(|e| format!("{}: {e}", from.display()))?;
    }

    run(Command::new("/usr/bin/tar")
        .current_dir(&out)
        .env("COPYFILE_DISABLE", "1")
        .args(["--uid", "0", "--gid", "0", "--uname", "root"])
        .args(["--gname", "wheel", "--no-xattrs", "-czf", ARCHIVE])
        .args(["plunge", "licenses"]))?;
    let sum = run(Command::new("/usr/bin/shasum")
        .current_dir(&out)
        .args(["-a", "256", ARCHIVE]))?;
    let sha = sum.split_whitespace().next().ok_or("no checksum")?;
    std::fs::write(out.join(format!("{ARCHIVE}.sha256")), format!("{sum}\n"))
        .map_err(|e| e.to_string())?;
    let formula = FORMULA
        .replace("@VERSION@", version)
        .replace("@SHA256@", sha);
    std::fs::write(out.join("plunge.rb"), formula).map_err(|e| e.to_string())?;
    Ok(format!("{}\n{sum}", out.display()))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match words.as_slice() {
        [] => package(),
        ["check", formula, archive] => check(formula, archive, None),
        ["check", formula, archive, notes] => check(formula, archive, Some(notes)),
        _ => Err("usage: package, or package check FORMULA ARCHIVE [RELEASE_NOTES]".into()),
    };
    match done {
        Ok(done) => println!("{done}"),
        Err(e) => {
            eprintln!("package: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_formula_for_another_version_or_file_is_refused() {
        let fresh = FORMULA
            .replace("@VERSION@", "1.2.3")
            .replace("@SHA256@", "abc123");
        assert_eq!(same_as_archive(&fresh, "1.2.3", "abc123"), Ok(()));
        for (version, sha) in [("1.2.4", "abc123"), ("1.2.3", "abc124"), ("1.2", "abc123")] {
            assert!(
                same_as_archive(&fresh, version, sha).is_err(),
                "{version} {sha}"
            );
        }
        assert!(same_as_archive(FORMULA, "1.2.3", "abc123").is_err());
    }

    #[test]
    fn release_notes_name_the_file_once_and_keep_no_placeholder() {
        assert_eq!(same_in_notes("Its sha256 is `abc123`.", "abc123"), Ok(()));
        for notes in [
            "Its sha256 is `@SHA256@`.",
            "Its sha256 is `abc124`.",
            "`abc123`, and again `abc123`",
            "`abc123` but `@SHA256@`",
        ] {
            assert!(same_in_notes(notes, "abc123").is_err(), "{notes}");
        }
    }

    #[test]
    fn the_formula_says_how_to_notice_an_older_copy() {
        assert!(FORMULA.contains("plunge --version"));
    }

    #[test]
    fn only_the_tagged_files_are_packaged() {
        let dir = std::env::temp_dir().join(format!("package-tag-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        let git = |args: &[&str]| {
            run(Command::new("/usr/bin/git")
                .current_dir(&dir)
                .args([
                    "-c",
                    "user.name=test",
                    "-c",
                    "user.email=test@example.com",
                    "-c",
                    "commit.gpgsign=false",
                    "-c",
                    "tag.gpgsign=false",
                ])
                .args(args))
            .unwrap()
        };
        let icon = dir.join("assets/icon.png");
        std::fs::write(&icon, "icon").unwrap();
        std::fs::write(dir.join(".gitignore"), "target/\n").unwrap();
        git(&["init", "-q"]);
        git(&["add", "-A"]);
        git(&["commit", "-qm", "one"]);
        assert!(same_as_tag(&dir, "1.0.0").is_err());
        git(&["tag", "v1.0.0"]);
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::write(dir.join("target/plunge"), "built").unwrap();
        assert_eq!(same_as_tag(&dir, "1.0.0"), Ok(()));
        std::fs::create_dir_all(dir.join(".cargo")).unwrap();
        std::fs::write(dir.join(".cargo/config.toml"), "[build]\n").unwrap();
        std::fs::write(dir.join(".git/info/exclude"), ".cargo/\n").unwrap();
        let ignored = same_as_tag(&dir, "1.0.0").unwrap_err();
        assert!(ignored.contains(".cargo"), "{ignored}");
        std::fs::remove_dir_all(dir.join(".cargo")).unwrap();
        std::fs::write(&icon, "another icon").unwrap();
        assert!(same_as_tag(&dir, "1.0.0").is_err());
        std::fs::write(&icon, "icon").unwrap();
        std::fs::write(dir.join("build.rs"), "fn main() {}").unwrap();
        let extra = same_as_tag(&dir, "1.0.0").unwrap_err();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(extra.contains("build.rs"), "{extra}");
    }

    fn file(name: &str, text: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("package-{}-{name}", std::process::id()));
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn a_program_without_apples_protections_is_refused() {
        let plain = file("plain", "");
        std::fs::copy("/usr/bin/true", &plain).unwrap();
        let entitlements = project().unwrap().join("packaging/plunge.entitlements");
        let sign = |more: &[&str]| {
            run(Command::new("/usr/bin/codesign")
                .args(["--force", "--sign", "-"])
                .args(more)
                .arg(&plain))
            .unwrap()
        };
        sign(&["--options", "runtime"]);
        assert!(is_protected(&plain).is_err());
        let path = entitlements.display().to_string();
        sign(&["--entitlements", &path]);
        assert!(is_protected(&plain).is_err());
        sign(&["--options", "runtime", "--entitlements", &path]);
        assert_eq!(is_protected(&plain), Ok(()));
        std::fs::remove_file(&plain).unwrap();
    }

    #[test]
    fn a_binary_that_names_the_home_folder_is_refused() {
        let home = env("HOME").unwrap();
        let clean = file("clean", "cargo/registry/src/ureq/lib.rs");
        let named = file("named", &format!("x{home}/.cargo/registry/src/ureq/lib.rs"));
        assert!(names_this_mac(&clean).is_ok());
        assert!(names_this_mac(&named).is_err());
        [clean, named]
            .iter()
            .for_each(|p| std::fs::remove_file(p).unwrap());
    }

    #[test]
    fn a_library_without_a_licence_text_stops_the_build() {
        let library = |repository: &str| json!({"name": "x", "license": "MIT", "manifest_path": "/nowhere/Cargo.toml", "repository": repository});
        let known = licence_text(&library("https://github.com/madsmtm/objc2")).unwrap();
        assert!(known.contains("Permission is hereby granted"), "{known}");
        let missing = licence_text(&library("https://example.com/unknown")).unwrap_err();
        assert!(missing.contains("unknown.txt"), "{missing}");
    }
}
