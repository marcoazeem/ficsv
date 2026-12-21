//! More than one window. Each window is its own copy of the app (its own process),
//! so closing one can't take the others down, and the macOS workaround that exits
//! before the window is torn down (see `App::logic`) keeps working. The windows share
//! the settings file; `Settings::save` keeps them from undoing each other's changes.

use std::ffi::OsString;
use std::path::PathBuf;

/// Where a window opens: `[x, y, width, height]` in points.
pub type Frame = [f32; 4];

const FRAME_ARG: &str = "--window-frame=";

/// How far a new window sits down and to the right of the one it was opened from: a
/// title bar's height, so both title bars stay in reach.
const STEP: f32 = 28.0;

/// What the command line asks for: files to open and, for a window opened from
/// another one, where to put it.
#[derive(Debug, Default, PartialEq)]
pub struct Launch {
    pub frame: Option<Frame>,
    pub files: Vec<PathBuf>,
}

pub fn parse_args(args: impl IntoIterator<Item = OsString>) -> Launch {
    let mut out = Launch::default();
    for a in args {
        match a.to_str().and_then(|s| s.strip_prefix(FRAME_ARG)) {
            Some(v) => out.frame = parse_frame(v).or(out.frame),
            None => out.files.push(PathBuf::from(a)),
        }
    }
    out
}

fn parse_frame(s: &str) -> Option<Frame> {
    let v: Vec<f32> = s.split(',').map(|n| n.trim().parse().ok()).collect::<Option<_>>()?;
    let f: Frame = v.try_into().ok()?;
    (f.iter().all(|n| n.is_finite()) && f[2] >= 1.0 && f[3] >= 1.0).then_some(f)
}

fn frame_arg(f: Frame) -> String {
    format!("{FRAME_ARG}{},{},{},{}", f[0].round(), f[1].round(), f[2].round(), f[3].round())
}

/// The frame for a window opened from the one `from` describes: the same size, a step
/// down and to the right. `None` leaves the placing to the system.
pub fn next_to(from: &egui::ViewportInfo) -> Option<Frame> {
    // A full-screen, maximised or minimised window is no guide.
    if [from.fullscreen, from.maximized, from.minimized].contains(&Some(true)) {
        return None;
    }
    // Placed by the corner of its frame, sized by its content (as `ViewportBuilder` takes them).
    let (corner, size) = (from.outer_rect?.min, from.inner_rect?.size());
    Some([corner.x + STEP, corner.y + STEP, size.x, size.y])
}

#[cfg(test)]
thread_local! {
    /// The windows a test has asked for, in place of opening them.
    pub static OPENED: std::cell::RefCell<Vec<Option<Frame>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Open another window.
#[cfg(test)]
pub fn open(frame: Option<Frame>) -> Result<(), String> {
    OPENED.with(|o| o.borrow_mut().push(frame)); // tests must never start the real app
    Ok(())
}

/// Open another window.
#[cfg(not(test))]
pub fn open(frame: Option<Frame>) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let args: Vec<String> = frame.map(frame_arg).into_iter().collect();
    let mut cmd = match crate::updater::install_target() {
        // The installed Mac app: through the system, which brings the new window to
        // the front the way it does for any app.
        Ok(bundle) if cfg!(target_os = "macos") => {
            let mut c = Command::new("/usr/bin/open");
            c.arg("-n").arg(bundle);
            if !args.is_empty() {
                c.arg("--args").args(&args);
            }
            c
        }
        _ => {
            let mut c = Command::new(exe);
            c.args(&args);
            c
        }
    };
    let mut child = cmd.stdin(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    // Wait for it on the side, so it doesn't linger as a zombie once it has ended.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn a_frame_survives_the_command_line() {
        let frame = [120.0, 64.0, 1280.0, 800.0];
        let launch = parse_args(os(&[&frame_arg(frame)]));
        assert_eq!(launch, Launch { frame: Some(frame), files: vec![] });
    }

    #[test]
    fn files_are_kept_apart_from_the_frame() {
        let launch = parse_args(os(&["a.csv", "--window-frame=-40,10,900,600", "b b.tsv"]));
        assert_eq!(launch.frame, Some([-40.0, 10.0, 900.0, 600.0]), "a window left of the main screen has a negative x");
        assert_eq!(launch.files, vec![PathBuf::from("a.csv"), PathBuf::from("b b.tsv")]);
    }

    #[test]
    fn a_broken_frame_is_dropped() {
        for bad in ["--window-frame=", "--window-frame=1,2,3", "--window-frame=1,2,0,600", "--window-frame=a,b,c,d", "--window-frame=1,2,inf,600"] {
            assert_eq!(parse_args(os(&[bad])), Launch::default(), "{bad}");
        }
    }

    #[test]
    fn a_new_window_steps_away_from_the_old_one() {
        let rect = |x, y, w, h| Some(egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h)));
        let mut from = egui::ViewportInfo { inner_rect: rect(100.0, 128.0, 1280.0, 800.0), outer_rect: rect(100.0, 100.0, 1280.0, 828.0), ..Default::default() };
        let [x, y, w, h] = next_to(&from).expect("a placed window gives a frame");
        assert_eq!([x, y], [100.0 + STEP, 100.0 + STEP], "a step from the corner of the old window's frame");
        assert_eq!([w, h], [1280.0, 800.0], "with content the size of the old window's");
        from.maximized = Some(true);
        assert_eq!(next_to(&from), None, "a maximised window leaves the placing to the system");
    }
}
