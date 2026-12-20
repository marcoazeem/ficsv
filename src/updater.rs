//! Self-update from GitHub Releases.
//!
//! * `check` asks the GitHub API for the recent releases and compares versions. A newer
//!   one comes with what's new since the running version (see whats_new.rs).
//! * `install` downloads this platform's zip, swaps the app in place and returns the
//!   path to relaunch. macOS replaces the whole `FI CSV.app` bundle; Windows and Linux
//!   replace the running executable (via `self_replace`). It reports how far it is
//!   through a `Progress`, which is also how the download is cancelled.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};

use crate::whats_new::Notes;

pub const REPO: &str = "marcoazeem/ficsv";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    /// What's new in every release since the running version, newest first. Empty
    /// when none of them has written notes; `notes_url` is the fallback then.
    pub notes: Vec<Notes>,
    pub notes_url: String,
    pub asset_url: String,
    pub asset_size: u64,
}

/// Where a running update has got to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Downloading,
    /// Swapping the app on disk. Can't be cancelled any more.
    Installing,
    Cancelled,
}

/// Shared between the thread doing an update and the window showing it.
#[derive(Default)]
pub struct Progress {
    bytes: AtomicU64,
    stage: AtomicU8,
}

/// What `install` fails with after `Progress::cancel`.
pub const CANCELLED: &str = "the update was cancelled";

impl Progress {
    const DOWNLOADING: u8 = 0;
    const INSTALLING: u8 = 1;
    const CANCELLED: u8 = 2;

    pub fn new() -> Self {
        Self::default()
    }

    /// Bytes downloaded so far.
    pub fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::Relaxed)
    }

    pub fn stage(&self) -> Stage {
        match self.stage.load(Ordering::Acquire) {
            Self::INSTALLING => Stage::Installing,
            Self::CANCELLED => Stage::Cancelled,
            _ => Stage::Downloading,
        }
    }

    /// Ask the update to stop. `false` if it is too late: the app is being replaced.
    pub fn cancel(&self) -> bool {
        self.stage.compare_exchange(Self::DOWNLOADING, Self::CANCELLED, Ordering::AcqRel, Ordering::Acquire).is_ok() || self.stage() == Stage::Cancelled
    }

    /// Count bytes as downloaded (for tests of what shows the progress).
    #[cfg(test)]
    pub(crate) fn add_bytes(&self, n: u64) {
        self.bytes.fetch_add(n, Ordering::Relaxed);
    }

    /// Move on from downloading to installing. `false` if the update was cancelled.
    pub(crate) fn begin_install(&self) -> bool {
        self.stage.compare_exchange(Self::DOWNLOADING, Self::INSTALLING, Ordering::AcqRel, Ordering::Acquire).is_ok()
    }
}

/// Version of this build. `FICSV_UPDATE_TEST_VERSION` overrides it (for testing updates).
pub fn current_version() -> String {
    std::env::var("FICSV_UPDATE_TEST_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string())
}

/// Parse "v1.2.3" / "1.2.3" into comparable numbers.
pub fn parse_version(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect()
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    parse_version(candidate) > parse_version(current)
}

/// Release asset built for this machine (names match .github/workflows/build.yml).
pub fn asset_name() -> Option<&'static str> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("ficsv-macos-arm64.zip")
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some("ficsv-macos-x64.zip")
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("ficsv-windows-x64.zip")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("ficsv-linux-x64.zip")
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some("ficsv-linux-arm64.zip")
    } else {
        None
    }
}

/// The update for this platform in one release of GitHub's list.
fn release_from(v: &serde_json::Value, asset: &str) -> Result<Release, String> {
    let tag = v["tag_name"].as_str().ok_or("release has no tag")?;
    let notes_url = v["html_url"].as_str().unwrap_or_default().to_string();
    let a = v["assets"]
        .as_array()
        .and_then(|list| list.iter().find(|a| a["name"].as_str() == Some(asset)))
        .ok_or_else(|| format!("release {tag} has no {asset}"))?;
    Ok(Release {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        notes: Vec::new(),
        notes_url,
        asset_url: a["browser_download_url"].as_str().ok_or("asset has no download URL")?.to_string(),
        asset_size: a["size"].as_u64().unwrap_or(0),
    })
}

/// From GitHub's list of recent releases: the newest published one, if it is newer
/// than `current`, with the notes of every release since `current`.
pub fn parse_releases(json: &str, asset: &str, current: &str) -> Result<Option<Release>, String> {
    let list: Vec<serde_json::Value> = serde_json::from_str(json).map_err(|e| format!("bad response from GitHub: {e}"))?;
    let tag = |r: &serde_json::Value| r["tag_name"].as_str().map(str::to_string);
    // Published releases newer than this one, newest first.
    let mut newer: Vec<(&serde_json::Value, String)> = list
        .iter()
        .filter(|r| r["draft"].as_bool() != Some(true) && r["prerelease"].as_bool() != Some(true))
        .filter_map(|r| tag(r).filter(|t| is_newer(t, current)).map(|t| (r, t)))
        .collect();
    newer.sort_by(|a, b| parse_version(&b.1).cmp(&parse_version(&a.1)));
    let Some((latest, _)) = newer.first() else { return Ok(None) };
    let mut rel = release_from(latest, asset)?;
    rel.notes = crate::whats_new::combine(
        newer.iter().map(|(r, t)| Notes { version: t.trim_start_matches(['v', 'V']).to_string(), markdown: r["body"].as_str().unwrap_or_default().to_string() }).collect(),
    );
    Ok(Some(rel))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(10)).timeout_read(std::time::Duration::from_secs(60)).build()
}

/// Ask GitHub whether there is a newer release. `Ok(None)` = already up to date.
pub fn check() -> Result<Option<Release>, String> {
    check_against(&current_version())
}

/// Like `check`, comparing against an explicit installed version.
pub fn check_against(current: &str) -> Result<Option<Release>, String> {
    let asset = asset_name().ok_or("automatic updates aren't available on this platform")?;
    // The recent releases rather than just the latest, in the same single request, so
    // the update window can show everything that's new since this version.
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=20");
    let body = agent()
        .get(&url)
        .set("User-Agent", "fi-csv-updater")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("couldn't reach GitHub: {e}"))?
        .into_string()
        .map_err(|e| e.to_string())?;
    parse_releases(&body, asset, current)
}

/// The installed app to replace: the `.app` bundle on macOS, the executable elsewhere.
pub fn install_target() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
    if cfg!(target_os = "macos") {
        // …/FI CSV.app/Contents/MacOS/ficsv
        let bundle = exe.ancestors().nth(3).map(Path::to_path_buf).ok_or("unexpected app location")?;
        if bundle.extension().and_then(|e| e.to_str()) != Some("app") {
            return Err("updates only work when running the installed app (not a development build)".into());
        }
        Ok(bundle)
    } else {
        Ok(exe)
    }
}

/// Download to `dest`, reporting bytes received through `progress` and stopping when
/// it is cancelled.
fn download(url: &str, dest: &Path, progress: &Progress) -> Result<(), String> {
    let resp = agent().get(url).set("User-Agent", "fi-csv-updater").call().map_err(|e| format!("download failed: {e}"))?;
    let mut reader = resp.into_reader();
    let mut file = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 1 << 16];
    loop {
        if progress.stage() == Stage::Cancelled {
            return Err(CANCELLED.into());
        }
        let n = reader.read(&mut buf).map_err(|e| format!("download failed: {e}"))?;
        if n == 0 {
            break;
        }
        std::io::Write::write_all(&mut file, &buf[..n]).map_err(|e| e.to_string())?;
        progress.bytes.fetch_add(n as u64, Ordering::Relaxed);
    }
    Ok(())
}

/// Download and install `rel`. Returns the path to relaunch.
pub fn install(rel: &Release, progress: &Progress) -> Result<PathBuf, String> {
    install_to(rel, install_target()?, progress)
}

/// Install `rel` over `target` (an `.app` bundle on macOS, an `.exe` elsewhere).
pub fn install_to(rel: &Release, target: PathBuf, progress: &Progress) -> Result<PathBuf, String> {
    let work = std::env::temp_dir().join(format!("fi-csv-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let zip_path = work.join("update.zip");
    let result = fetch(rel, &zip_path, progress).and_then(|()| {
        if cfg!(target_os = "macos") {
            install_macos(&zip_path, &target)
        } else {
            install_binary(&zip_path, &work)
        }
    });
    let _ = std::fs::remove_dir_all(&work);
    result.map(|_| target)
}

/// Download the release and check it arrived whole. On `Ok`, `progress` has moved on to
/// installing, and the update can no longer be cancelled.
fn fetch(rel: &Release, zip_path: &Path, progress: &Progress) -> Result<(), String> {
    download(&rel.asset_url, zip_path, progress)?;
    if rel.asset_size > 0 {
        let got = std::fs::metadata(zip_path).map(|m| m.len()).unwrap_or(0);
        if got != rel.asset_size {
            return Err(format!("download incomplete ({got} of {} bytes)", rel.asset_size));
        }
    }
    if !progress.begin_install() {
        return Err(CANCELLED.into());
    }
    Ok(())
}

fn install_macos(zip_path: &Path, bundle: &Path) -> Result<(), String> {
    let parent = bundle.parent().ok_or("app has no parent folder")?;
    // Unpack next to the installed app so the final swap is an atomic rename on one volume.
    let staging = parent.join(".fi-csv-update");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| format!("can't write to {}: {e}", parent.display()))?;
    let ok = std::process::Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(zip_path)
        .arg(&staging)
        .status()
        .map_err(|e| e.to_string())?
        .success();
    if !ok {
        let _ = std::fs::remove_dir_all(&staging);
        return Err("couldn't unpack the update".into());
    }
    let new_app = std::fs::read_dir(&staging)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
        .ok_or("update doesn't contain an app")?;
    let old = parent.join(".fi-csv-old.app");
    let _ = std::fs::remove_dir_all(&old);
    std::fs::rename(bundle, &old).map_err(|e| format!("can't replace the app: {e}"))?;
    if let Err(e) = std::fs::rename(&new_app, bundle) {
        let _ = std::fs::rename(&old, bundle); // roll back
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("can't install the update: {e}"));
    }
    let _ = std::fs::remove_dir_all(&old);
    let _ = std::fs::remove_dir_all(&staging);
    Ok(())
}

/// Name of the executable inside the Windows / Linux release zip.
const BINARY_NAME: &str = if cfg!(windows) { ".exe" } else { "ficsv" };

/// True for the zip entry holding the app binary ("FI CSV.exe" on Windows, "…/ficsv" on Linux).
fn is_binary_entry(name: &str) -> bool {
    if cfg!(windows) {
        name.to_ascii_lowercase().ends_with(BINARY_NAME)
    } else {
        name.rsplit('/').next() == Some(BINARY_NAME)
    }
}

fn install_binary(zip_path: &Path, work: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("bad update archive: {e}"))?;
    let idx = (0..archive.len())
        .find(|&i| archive.by_index(i).map(|f| f.is_file() && is_binary_entry(f.name())).unwrap_or(false))
        .ok_or("update doesn't contain the app")?;
    let new_exe = work.join(if cfg!(windows) { "new.exe" } else { "new-ficsv" });
    {
        let mut entry = archive.by_index(idx).map_err(|e| e.to_string())?;
        let mut out = std::fs::File::create(&new_exe).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new_exe, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    // A running executable can't simply be overwritten; self_replace moves it aside first.
    self_replace::self_replace(&new_exe).map_err(|e| format!("can't replace the app: {e}"))
}

/// Start the freshly installed app.
#[cfg(test)]
pub fn relaunch(_target: &Path) -> Result<(), String> {
    Ok(()) // tests must never start the real app
}

/// Start the freshly installed app.
#[cfg(not(test))]
pub fn relaunch(target: &Path) -> Result<(), String> {
    let r = if cfg!(target_os = "macos") {
        std::process::Command::new("/usr/bin/open").arg("-n").arg(target).spawn()
    } else {
        std::process::Command::new(target).spawn()
    };
    r.map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real network test: FICSV_UPDATE_E2E=1 cargo test updater_e2e -- --ignored --nocapture
    #[test]
    #[ignore]
    #[cfg(target_os = "macos")]
    fn updater_e2e() {
        if std::env::var("FICSV_UPDATE_E2E").is_err() {
            return;
        }
        // Pretend to be an old install and update a throwaway bundle from the live release.
        let rel = check_against("0.0.1").expect("check").expect("a newer release must exist");
        println!("latest release {} ({} bytes)", rel.version, rel.asset_size);
        let dir = std::env::temp_dir().join(format!("fi-csv-e2e-{}", std::process::id()));
        let app = dir.join("FI CSV.app");
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        std::fs::write(app.join("Contents/Info.plist"), "old").unwrap();
        let progress = Progress::new();
        let t = std::time::Instant::now();
        let target = install_to(&rel, app.clone(), &progress).expect("install");
        println!("installed in {:?}, downloaded {} bytes", t.elapsed(), progress.bytes());
        assert_eq!(progress.stage(), Stage::Installing);
        let plist = std::fs::read_to_string(target.join("Contents/Info.plist")).unwrap();
        assert!(plist.contains(&format!("<string>{}</string>", rel.version)), "new Info.plist expected");
        assert!(target.join("Contents/MacOS/ficsv").is_file());
        assert!(!dir.join(".fi-csv-old.app").exists() && !dir.join(".fi-csv-update").exists(), "temp folders cleaned up");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A web server for one request: answers with `body`, sent in small pieces with
    /// `pause` between them. Returns its URL.
    fn serve(body: Vec<u8>, pause: std::time::Duration) -> String {
        use std::io::{BufRead, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/update.zip", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else { return };
            let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                line.clear();
            }
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            for piece in body.chunks(1024) {
                if stream.write_all(piece).and_then(|()| stream.flush()).is_err() {
                    return; // the client hung up
                }
                std::thread::sleep(pause);
            }
        });
        url
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fi-csv-updater-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn download_reports_progress_and_moves_on_to_installing() {
        let body: Vec<u8> = (0..40_000u32).map(|i| i as u8).collect();
        let dir = scratch("whole");
        let zip = dir.join("update.zip");
        let rel = Release { version: "9.9.9".into(), notes: Vec::new(), notes_url: String::new(), asset_url: serve(body.clone(), Default::default()), asset_size: body.len() as u64 };
        let progress = Progress::new();
        assert_eq!(progress.stage(), Stage::Downloading);
        fetch(&rel, &zip, &progress).expect("download");
        assert_eq!(progress.bytes(), body.len() as u64);
        assert_eq!(std::fs::read(&zip).unwrap(), body);
        assert_eq!(progress.stage(), Stage::Installing);
        assert!(!progress.cancel(), "too late to cancel once installing");
        assert_eq!(progress.stage(), Stage::Installing);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_short_download_is_refused() {
        let dir = scratch("short");
        let rel = Release { version: "9.9.9".into(), notes: Vec::new(), notes_url: String::new(), asset_url: serve(vec![7; 5000], Default::default()), asset_size: 9000 };
        let progress = Progress::new();
        let e = fetch(&rel, &dir.join("update.zip"), &progress).unwrap_err();
        assert!(e.contains("incomplete"), "{e}");
        assert_eq!(progress.stage(), Stage::Downloading, "nothing is installed from a broken download");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancelling_stops_the_download_and_nothing_is_installed() {
        let dir = scratch("cancel");
        let target = dir.join("FI CSV.app");
        std::fs::create_dir_all(target.join("Contents")).unwrap();
        std::fs::write(target.join("Contents/Info.plist"), "old").unwrap();
        // 200 pieces, 10 ms apart: two seconds if left to finish.
        let rel = Release { version: "9.9.9".into(), notes: Vec::new(), notes_url: String::new(), asset_url: serve(vec![1; 200 * 1024], std::time::Duration::from_millis(10)), asset_size: 200 * 1024 };
        let progress = std::sync::Arc::new(Progress::new());
        let p2 = progress.clone();
        let t = std::time::Instant::now();
        let worker = std::thread::spawn(move || install_to(&rel, target, &p2));
        while progress.bytes() == 0 {
            assert!(t.elapsed().as_secs() < 10, "the download never started");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(progress.cancel());
        assert!(progress.cancel(), "cancelling twice is fine");
        let result = worker.join().unwrap();
        assert_eq!(result, Err(CANCELLED.to_string()));
        assert!(progress.bytes() < 200 * 1024, "stopped part-way, at {} bytes", progress.bytes());
        assert_eq!(progress.stage(), Stage::Cancelled);
        assert_eq!(std::fs::read_to_string(dir.join("FI CSV.app/Contents/Info.plist")).unwrap(), "old", "the installed app is untouched");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn versions() {
        assert!(is_newer("0.2.1", "0.2.0"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.1.9", "0.2.0"));
    }

    /// GitHub's list of releases, as the update check gets it.
    fn releases(list: &[(&str, &str, &str)]) -> String {
        let one = |(tag, kind, body): &(&str, &str, &str)| {
            serde_json::json!({
                "tag_name": tag, "draft": *kind == "draft", "prerelease": *kind == "prerelease", "body": body,
                "html_url": format!("https://github.com/x/y/releases/tag/{tag}"),
                "assets": [{"name": "ficsv-windows-x64.zip", "size": 10, "browser_download_url": format!("https://e/{tag}/w.zip")},
                           {"name": "ficsv-macos-arm64.zip", "size": 20, "browser_download_url": format!("https://e/{tag}/m.zip")}],
            })
        };
        serde_json::Value::Array(list.iter().map(one).collect()).to_string()
    }

    #[test]
    fn parses_github_releases() {
        let json = releases(&[("v0.3.0", "", ""), ("v0.2.3", "", "")]);
        let r = parse_releases(&json, "ficsv-macos-arm64.zip", "0.2.3").unwrap().expect("0.3.0 is newer");
        assert_eq!(r.version, "0.3.0");
        assert_eq!(r.asset_url, "https://e/v0.3.0/m.zip");
        assert_eq!(r.asset_size, 20);
        assert_eq!(r.notes_url, "https://github.com/x/y/releases/tag/v0.3.0");
        assert!(r.notes.is_empty(), "no written notes: the window links to the page instead");

        assert_eq!(parse_releases(&json, "ficsv-macos-arm64.zip", "0.3.0"), Ok(None), "up to date");
        assert_eq!(parse_releases("[]", "ficsv-macos-arm64.zip", "0.3.0"), Ok(None), "no releases yet");
        assert!(parse_releases(&json, "ficsv-macos-x64.zip", "0.2.3").is_err(), "a newer release with no build for this machine");
        assert_eq!(parse_releases(&json, "ficsv-macos-x64.zip", "0.3.0"), Ok(None), "which only matters when it is newer");
        assert!(parse_releases(r#"{"message":"Not Found"}"#, "ficsv-macos-arm64.zip", "0.2.3").is_err());
    }

    #[test]
    fn an_update_comes_with_everything_new_since_this_version() {
        let downloads = "## Downloads\n- macOS: `ficsv-macos-arm64.zip`\n\n**Full Changelog**: https://github.com/x/y/compare/a...b";
        let with = |notes: &str| format!("{notes}\n\n{}\n\n{downloads}", crate::whats_new::END_OF_NOTES);
        let (new, mid, old) = (with("## Menus\n- Grouped."), with("- Faster saving."), with("- Old news."));
        let json = releases(&[
            ("v0.4.0-beta", "prerelease", "- Not out yet."),
            ("v0.3.9", "draft", "- Not published."),
            ("v0.3.1", "", &mid),
            // Not in order: the newest is found by its version, not its place.
            ("v0.3.2", "", &new),
            ("v0.3.0", "", &mid),
            ("v0.2.3", "", &old),
        ]);
        let r = parse_releases(&json, "ficsv-macos-arm64.zip", "0.2.3").unwrap().unwrap();
        assert_eq!(r.version, "0.3.2", "drafts and pre-releases are not offered");
        let notes: Vec<(&str, &str)> = r.notes.iter().map(|n| (n.version.as_str(), n.markdown.as_str())).collect();
        assert_eq!(notes, vec![("0.3.2", "## Menus\n- Grouped."), ("0.3.1", "- Faster saving.")], "newest first, repeats once, nothing from this version or older");
    }

    #[test]
    fn finds_binary_in_zip() {
        if cfg!(windows) {
            assert!(is_binary_entry("FI CSV.exe"));
        } else {
            assert!(is_binary_entry("ficsv-linux-x64/ficsv"));
            assert!(is_binary_entry("ficsv"));
            assert!(!is_binary_entry("ficsv-linux-x64/ficsv.desktop"));
            assert!(!is_binary_entry("ficsv-linux-x64/"));
        }
    }
}
