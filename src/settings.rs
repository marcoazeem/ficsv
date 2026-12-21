//! User settings (persisted as JSON) and colour themes.

use std::collections::BTreeMap;
use std::path::PathBuf;

use egui::Visuals;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Theme {
    Light,
    Dark,
    Dracula,
    SolarizedDark,
    SolarizedLight,
}

impl Theme {
    pub const ALL: [Theme; 5] = [Theme::Light, Theme::Dark, Theme::Dracula, Theme::SolarizedDark, Theme::SolarizedLight];
    pub fn label(self) -> &'static str {
        match self {
            Theme::Light => "Light",
            Theme::Dark => "Dark",
            Theme::Dracula => "Dracula",
            Theme::SolarizedDark => "Solarized Dark",
            Theme::SolarizedLight => "Solarized Light",
        }
    }

    pub fn visuals(self) -> Visuals {
        crate::ui_kit::visuals(self)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ExternalChange {
    Refresh,
    Ask,
    Ignore,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub font_size: f32,
    pub row_height: f32,
    pub shade_rows: bool,
    pub shade_cols: bool,
    pub highlight_cursor_cross: bool,
    /// Fluid motion: sliding panels, gliding cursor, dialog and toast transitions.
    pub animations: bool,
    pub show_row_labels: bool,
    pub show_col_labels: bool,
    pub col_letters: bool,
    pub first_row_index: i64,
    pub first_col_index: i64,
    pub default_header: bool,
    pub auto_detect_delimiter: bool,
    pub max_autofit_width: f32,
    pub external_change: ExternalChange,
    pub retain_filters_on_refresh: bool,
    pub save_after_each_edit: bool,
    pub read_only_threshold_mb: u64,
    pub search_engine: String,
    pub map_engine: String,
    pub text_editor: String,
    /// extension (lowercase, no dot) -> delimiter character
    pub ext_delimiters: BTreeMap<String, String>,
    pub recent: Vec<String>,
    pub show_sidebar: bool,
    pub show_metadata: bool,
    pub show_editor_pane: bool,
    pub show_toolbar: bool,
    pub check_updates: bool,
    /// The version that ran last, so the first run of a newer one can say what's new.
    /// Empty until a version that records it has run.
    pub last_version: String,
    pub folders: Vec<String>,
    /// Path to the Faruma font for Dhivehi (blank = auto-detect).
    pub dhivehi_font: String,
    /// These settings as they were when last read from or written to disk. Saving
    /// writes only what has changed since, so windows open side by side (each is its
    /// own copy of the app) don't undo each other's changes.
    #[serde(skip)]
    synced: Option<Fields>,
}

type Fields = serde_json::Map<String, serde_json::Value>;

/// How many recent files are remembered.
const MAX_RECENT: usize = 15;

fn strings(fields: &Fields, key: &str) -> Vec<String> {
    fields.get(key).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            font_size: 13.0,
            row_height: 22.0,
            shade_rows: true,
            shade_cols: false,
            highlight_cursor_cross: false,
            animations: true,
            show_row_labels: true,
            show_col_labels: true,
            col_letters: true,
            first_row_index: 1,
            first_col_index: 1,
            default_header: true,
            auto_detect_delimiter: true,
            max_autofit_width: 600.0,
            external_change: ExternalChange::Refresh,
            retain_filters_on_refresh: true,
            save_after_each_edit: false,
            read_only_threshold_mb: 0,
            search_engine: "https://duckduckgo.com/?q=".into(),
            map_engine: "https://duckduckgo.com/?iaxm=maps&q=".into(),
            text_editor: String::new(),
            ext_delimiters: BTreeMap::new(),
            recent: Vec::new(),
            show_sidebar: false,
            show_metadata: false,
            show_editor_pane: false,
            show_toolbar: true,
            check_updates: true,
            last_version: String::new(),
            folders: Vec::new(),
            dhivehi_font: String::new(),
            synced: None,
        }
    }
}

/// Tests get a throwaway folder, so driving the app headlessly can never read or
/// overwrite the real settings. Each test has its own (a test runs on its own thread):
/// saving takes in what is on disk, which must not be another test's.
#[cfg(test)]
pub fn config_dir() -> Option<PathBuf> {
    let thread: String = format!("{:?}", std::thread::current().id()).chars().filter(char::is_ascii_digit).collect();
    Some(std::env::temp_dir().join(format!("ficsv-test-{}", std::process::id())).join(thread).join("config"))
}

#[cfg(not(test))]
pub fn config_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.map(|b| b.join("ficsv"))
}

/// Has FI CSV saved its settings on this machine before, that is, has it run here?
pub fn exists() -> bool {
    config_dir().is_some_and(|d| d.join("settings.json").exists())
}

impl Settings {
    pub fn load() -> Settings {
        let mut s: Settings = config_dir()
            .and_then(|d| std::fs::read_to_string(d.join("settings.json")).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        s.synced = s.fields();
        s
    }

    fn fields(&self) -> Option<Fields> {
        match serde_json::to_value(self) {
            Ok(serde_json::Value::Object(fields)) => Some(fields),
            _ => None,
        }
    }

    pub fn save(&mut self) {
        let (Some(dir), Some(mut ours)) = (config_dir(), self.fields()) else { return };
        let file = dir.join("settings.json");
        // Another window may have saved since this one last looked.
        let theirs: Option<Fields> = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok());
        if let (Some(base), Some(theirs)) = (&self.synced, &theirs) {
            // What this window hasn't touched stays as it is on disk.
            for (key, value) in ours.iter_mut() {
                if base.get(key) == Some(&*value) {
                    if let Some(v) = theirs.get(key) {
                        *value = v.clone();
                    }
                }
            }
            // Recent files are one list for all windows: this window's own first, then
            // the files the others have opened meanwhile, without those they have
            // dropped. Clearing the list clears it.
            let (was, on_disk) = (strings(base, "recent"), strings(theirs, "recent"));
            if self.recent == was {
                self.recent = on_disk;
            } else if !self.recent.is_empty() {
                self.recent.retain(|r| on_disk.contains(r) || !was.contains(r));
                let added: Vec<String> = on_disk.into_iter().filter(|r| !was.contains(r) && !self.recent.contains(r)).collect();
                self.recent.extend(added);
                self.recent.truncate(MAX_RECENT);
            }
            ours.insert("recent".into(), self.recent.clone().into());
        }
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(s) = serde_json::to_string_pretty(&ours) {
            let _ = std::fs::write(file, s);
        }
        self.synced = self.fields();
    }

    pub fn push_recent(&mut self, path: &std::path::Path) {
        let p = path.to_string_lossy().into_owned();
        self.recent.retain(|r| r != &p);
        self.recent.insert(0, p);
        self.recent.truncate(MAX_RECENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two windows: the one that starts the settings file, and one opened after it.
    fn two_windows() -> (Settings, Settings) {
        let mut first = Settings::default();
        first.save();
        (first, Settings::load())
    }

    fn recent(s: &Settings) -> Vec<&str> {
        s.recent.iter().map(String::as_str).collect()
    }

    #[test]
    fn windows_keep_each_others_changes() {
        let (mut a, mut b) = two_windows();
        a.theme = Theme::Light;
        a.save();
        b.show_sidebar = true;
        b.save();
        let saved = Settings::load();
        assert_eq!(saved.theme, Theme::Light, "the second window didn't touch the theme, so the first one's stays");
        assert!(saved.show_sidebar);
        // The window that changes a setting last wins it.
        b.theme = Theme::Dracula;
        b.save();
        a.font_size = 15.0;
        a.save();
        let saved = Settings::load();
        assert_eq!((saved.theme, saved.font_size), (Theme::Dracula, 15.0));
    }

    #[test]
    fn recent_files_are_one_list_for_all_windows() {
        let (mut a, mut b) = two_windows();
        a.push_recent(std::path::Path::new("/data/a.csv"));
        a.save();
        b.push_recent(std::path::Path::new("/data/b.csv"));
        b.save();
        assert_eq!(recent(&b), ["/data/b.csv", "/data/a.csv"], "its own file first, then the other window's");
        assert_eq!(recent(&Settings::load()), ["/data/b.csv", "/data/a.csv"]);
        a.font_size = 15.0;
        a.save();
        assert_eq!(recent(&a), ["/data/b.csv", "/data/a.csv"], "a window that opened nothing since takes the list as it is");
    }

    #[test]
    fn a_cleared_recent_list_stays_cleared() {
        let (mut a, mut b) = two_windows();
        a.push_recent(std::path::Path::new("/data/a.csv"));
        a.save();
        b.font_size = 15.0;
        b.save();
        assert_eq!(recent(&b), ["/data/a.csv"]);
        a.recent.clear();
        a.save();
        assert!(Settings::load().recent.is_empty());
        b.push_recent(std::path::Path::new("/data/b.csv"));
        b.save();
        assert_eq!(recent(&Settings::load()), ["/data/b.csv"], "the other window doesn't bring the cleared files back");
    }

    #[test]
    fn a_settings_file_that_cant_be_read_is_replaced() {
        let (mut a, _) = two_windows();
        std::fs::write(config_dir().unwrap().join("settings.json"), "not json").unwrap();
        a.theme = Theme::Light;
        a.save();
        assert_eq!(Settings::load().theme, Theme::Light);
    }
}
