//! Command registry: every action has a name (shown in menus and the command
//! palette), a category (menu) and an optional keyboard shortcut.

use egui::{Key, KeyboardShortcut, Modifiers};

macro_rules! commands {
    ($( $id:ident => ($name:expr, $cat:expr, $sc:expr) ),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        pub enum Cmd { $($id),* }
        pub const ALL: &[Cmd] = &[$(Cmd::$id),*];
        impl Cmd {
            pub fn name(self) -> &'static str { match self { $(Cmd::$id => $name),* } }
            pub fn category(self) -> &'static str { match self { $(Cmd::$id => $cat),* } }
            pub fn shortcut(self) -> Option<KeyboardShortcut> { match self { $(Cmd::$id => $sc),* } }
        }
    };
}

const CMD: Modifiers = Modifiers::COMMAND;
const CMD_SHIFT: Modifiers = Modifiers { shift: true, ..Modifiers::COMMAND };
const CMD_ALT: Modifiers = Modifiers { alt: true, ..Modifiers::COMMAND };
const ALT: Modifiers = Modifiers::ALT;
const ALT_SHIFT: Modifiers = Modifiers { alt: true, shift: true, ..Modifiers::NONE };
const SHIFT: Modifiers = Modifiers::SHIFT;
const NONE: Modifiers = Modifiers::NONE;

const fn ks(m: Modifiers, k: Key) -> Option<KeyboardShortcut> {
    Some(KeyboardShortcut::new(m, k))
}

commands! {
    // ---- File ----
    NewFile => ("New File", "File", ks(CMD, Key::N)),
    NewWindow => ("New Window", "File", ks(CMD_SHIFT, Key::N)),
    OpenFile => ("Open File…", "File", ks(CMD, Key::O)),
    OpenFolder => ("Open Folder…", "File", ks(CMD_ALT, Key::O)),
    CloseFolder => ("Close Folder", "File", None),
    GoToFile => ("Go to File…", "File", ks(CMD, Key::P)),
    SaveFile => ("Save File", "File", ks(CMD, Key::S)),
    SaveAs => ("Save File As…", "File", ks(CMD_ALT, Key::S)),
    SaveAll => ("Save All Files", "File", ks(CMD_SHIFT, Key::S)),
    SaveVisibleAs => ("Save Visible Data As…", "File", None),
    SaveParams => ("Set Parameters for File Save", "File", None),
    Reload => ("Reload File", "File", None),
    ReloadParams => ("Reload File with Different Parameters", "File", None),
    ToggleReadOnly => ("Toggle Read-Only", "File", None),
    ImportJsonXml => ("Import From JSON or XML…", "File", None),
    ExportJsonXml => ("Export To JSON or XML…", "File", None),
    ExportPdf => ("Export to PDF…", "File", None),
    Print => ("Print…", "File", ks(CMD_ALT, Key::P)),
    DuplicateFile => ("Duplicate File…", "File", None),
    RenameFile => ("Rename File…", "File", None),
    MoveFile => ("Move File…", "File", None),
    DeleteFile => ("Delete File", "File", None),
    ShowInFileSystem => ("Show File in File System", "File", None),
    OpenInTextEditor => ("Open File in Text Editor", "File", None),
    OpenTerminal => ("Open Terminal to File's Directory", "File", None),
    CopyFileName => ("Copy File Name to Clipboard", "File", None),
    CopyFilePath => ("Copy File Path to Clipboard", "File", None),
    CopyFolderPath => ("Copy Folder Path to Clipboard", "File", None),
    TabLeft => ("Switch to Tab on the Left", "File", ks(CMD_ALT, Key::ArrowLeft)),
    TabRight => ("Switch to Tab on the Right", "File", ks(CMD_ALT, Key::ArrowRight)),
    CloseFile => ("Close File", "File", ks(CMD, Key::W)),
    CloseAll => ("Close All Files", "File", None),
    CloseOthers => ("Close All Files Except Current", "File", None),
    Exit => ("Exit", "File", None),

    // ---- Edit ----
    Undo => ("Undo", "Edit", ks(CMD, Key::Z)),
    Redo => ("Redo", "Edit", ks(CMD, Key::Y)),
    Copy => ("Copy Cell(s)", "Edit", None),
    CopyWithHeader => ("Copy Cell(s) with Header", "Edit", None),
    Cut => ("Cut Cell(s)", "Edit", None),
    Paste => ("Paste Cell(s)", "Edit", None),
    Clear => ("Clear Cell Contents", "Edit", None),
    EditCell => ("Edit Selected Cell", "Edit", None),
    Find => ("Find…", "Edit", ks(CMD, Key::F)),
    FindNext => ("Find Next Match", "Edit", ks(NONE, Key::F3)),
    FindPrev => ("Find Previous Match", "Edit", ks(SHIFT, Key::F3)),
    FindAll => ("Find All Matches (count)", "Edit", None),
    // ⌘H hides the app on macOS, where Find & Replace is ⌥⌘F by convention.
    Replace => ("Replace…", "Edit", if cfg!(target_os = "macos") { ks(CMD_ALT, Key::F) } else { ks(CMD, Key::H) }),
    ReplaceNext => ("Replace Next Match", "Edit", None),
    ReplaceAll => ("Replace All Matches", "Edit", None),

    // ---- Select / navigate ----
    SelectAll => ("Select All", "Select", None),
    SelectRows => ("Select Entire Row(s)", "Select", ks(CMD_SHIFT, Key::R)),
    SelectCols => ("Select Entire Column(s)", "Select", ks(CMD_SHIFT, Key::C)),
    SelectTo => ("Select From Main Cell To…", "Select", None),
    SelectDupRows => ("Select Duplicate Row(s)", "Select", None),
    SelectDupRowsSelCols => ("Select Duplicate Rows (Based on Selected Columns Only)", "Select", None),
    SelectDupCols => ("Select Duplicate Column(s)", "Select", None),
    GoToCell => ("Go to Cell…", "Select", ks(CMD, Key::G)),
    GoTop => ("Go to Top", "Select", ks(CMD, Key::Home)),
    GoBottom => ("Go to Bottom", "Select", ks(CMD, Key::End)),
    GoFarLeft => ("Go to Far Left", "Select", ks(CMD_ALT, Key::Home)),
    GoFarRight => ("Go to Far Right", "Select", ks(CMD_ALT, Key::End)),

    // ---- Insert ----
    InsertRowsBefore => ("Insert Row(s) Before", "Insert", ks(ALT, Key::R)),
    InsertRowsAfter => ("Insert Row(s) After", "Insert", ks(CMD, Key::Enter)),
    InsertRowsMulti => ("Insert Row(s) Before Multiple Times…", "Insert", None),
    InsertColsBefore => ("Insert Column(s) Before", "Insert", ks(ALT, Key::C)),
    InsertColsAfter => ("Insert Column(s) After", "Insert", ks(CMD_SHIFT, Key::Enter)),
    InsertColsMulti => ("Insert Column(s) Before Multiple Times…", "Insert", None),
    InsertCellsDown => ("Insert Cells, Move Rest of Column Down", "Insert", None),
    InsertCellsRight => ("Insert Cells, Move Rest of Row Right", "Insert", ks(ALT, Key::Enter)),
    AddIdColumn => ("Add or Update ID Column", "Insert", None),

    // ---- Remove ----
    RemoveRows => ("Remove Row(s)", "Remove", ks(CMD_SHIFT, Key::K)),
    RemoveCols => ("Remove Column(s)", "Remove", ks(CMD_SHIFT, Key::L)),
    RemoveCellsUp => ("Remove Selected Cells, Move Rest of Column Up", "Remove", None),
    RemoveCellsLeft => ("Remove Selected Cells, Move Rest of Row Left", "Remove", ks(ALT, Key::Backspace)),
    RemoveDupRows => ("Remove Duplicate Row(s)", "Remove", None),
    RemoveDupRowsSelCols => ("Remove Duplicate Rows (Based on Selected Columns Only)", "Remove", None),
    RemoveDupCols => ("Remove Duplicate Column(s)", "Remove", None),
    RemoveDupColsSelRows => ("Remove Duplicate Columns (Based on Selected Rows Only)", "Remove", None),
    RemoveEmptyRows => ("Remove Empty Row(s)", "Remove", None),
    RemoveEmptyRowsSelCols => ("Remove Empty Rows (Based on Selected Columns Only)", "Remove", None),
    RemoveEmptyCols => ("Remove Empty Column(s)", "Remove", None),
    RemoveEmptyColsSelRows => ("Remove Empty Columns (Based on Selected Rows Only)", "Remove", None),
    RemoveExtraneous => ("Remove Extraneous Rows and Columns", "Remove", None),
    RemoveFilteredHidden => ("Remove All Filtered Out and Hidden Data", "Remove", None),

    // ---- Duplicate / move ----
    DuplicateRows => ("Duplicate Row(s)", "Move", ks(CMD_ALT, Key::R)),
    DuplicateRowsMulti => ("Duplicate Row(s) Multiple Times…", "Move", None),
    DuplicateCols => ("Duplicate Column(s)", "Move", ks(CMD_ALT, Key::C)),
    DuplicateColsMulti => ("Duplicate Column(s) Multiple Times…", "Move", None),
    DupDown => ("Duplicate Selected Cell Contents Down", "Move", ks(CMD_ALT, Key::ArrowDown)),
    DupUp => ("Duplicate Selected Cell Contents Up", "Move", ks(CMD_ALT, Key::ArrowUp)),
    MoveCellUp => ("Move Cell Contents Up", "Move", ks(ALT, Key::ArrowUp)),
    MoveCellDown => ("Move Cell Contents Down", "Move", ks(ALT, Key::ArrowDown)),
    MoveCellLeft => ("Move Cell Contents Left", "Move", ks(ALT, Key::ArrowLeft)),
    MoveCellRight => ("Move Cell Contents Right", "Move", ks(ALT, Key::ArrowRight)),
    MoveRowsUp => ("Move Row(s) Up", "Move", ks(ALT_SHIFT, Key::ArrowUp)),
    MoveRowsDown => ("Move Row(s) Down", "Move", ks(ALT_SHIFT, Key::ArrowDown)),
    MoveColsLeft => ("Move Column(s) Left", "Move", ks(ALT_SHIFT, Key::ArrowLeft)),
    MoveColsRight => ("Move Column(s) Right", "Move", ks(ALT_SHIFT, Key::ArrowRight)),
    MoveRowsAbove => ("Move Row(s) Just Above Row…", "Move", None),
    MoveColsLeftOf => ("Move Column(s) to the Left of Column…", "Move", None),

    // ---- Sort ----
    SortColAsc => ("Sort Selected Column - Ascending", "Sort", None),
    SortColDesc => ("Sort Selected Column - Descending", "Sort", None),
    SortRowAsc => ("Sort Selected Row - Ascending", "Sort", None),
    SortRowDesc => ("Sort Selected Row - Descending", "Sort", None),
    SortCellsVAsc => ("Sort Selected Cells Vertically - Ascending", "Sort", None),
    SortCellsVDesc => ("Sort Selected Cells Vertically - Descending", "Sort", None),
    SortCellsHAsc => ("Sort Selected Cells Horizontally - Ascending", "Sort", None),
    SortCellsHDesc => ("Sort Selected Cells Horizontally - Descending", "Sort", None),

    // ---- Filter / hide ----
    AddFilter => ("Add Filter…", "Filter", ks(CMD_SHIFT, Key::F)),
    FilterSelCol => ("Filter Selected Column…", "Filter", None),
    FilterSelContents => ("Filter Selected Column(s) with Selected Cell Contents", "Filter", None),
    FilterValues => ("Select Values in Selected Column to Filter", "Filter", None),
    ViewFilters => ("View/Edit Filter(s)", "Filter", None),
    RefreshFilters => ("Refresh Filters", "Filter", None),
    RemoveFilters => ("Remove All Filters", "Filter", None),
    HideRows => ("Hide Selected Row(s)", "Filter", None),
    HideCols => ("Hide Selected Column(s)", "Filter", None),
    HideAllButRows => ("Hide All But Selected Row(s)", "Filter", None),
    HideAllButCols => ("Hide All But Selected Column(s)", "Filter", None),
    HideEmptyRows => ("Hide Empty Row(s)", "Filter", None),
    HideEmptyCols => ("Hide Empty Column(s)", "Filter", None),
    ShowAllRows => ("Show All Hidden Row(s)", "Filter", None),
    ShowAllCols => ("Show All Hidden Column(s)", "Filter", None),

    // ---- Transform ----
    Transform => ("Transform…", "Transform", None),
    TransposeTable => ("Transpose Table", "Transform", ks(CMD_ALT, Key::T)),

    // ---- Headers ----
    ToggleHeader => ("Toggle Header Row", "Headers", None),
    SetHeaderRow => ("Set Header Rows to Selected Row", "Headers", None),
    RemoveHeader => ("Remove Header Rows", "Headers", None),

    // ---- Analysis ----
    OpenAnalysis => ("Open File Analysis Window", "Analysis", None),
    StatsAll => ("Statistics - All Columns", "Analysis", None),
    StatsSelCols => ("Statistics - Selected Columns", "Analysis", None),
    StatsSelCells => ("Statistics - Selected Cells", "Analysis", None),
    StatsSelCellsByCols => ("Statistics - Selected Cells by Columns", "Analysis", None),
    ColAnalysisAll => ("Column Analysis - All Columns", "Analysis", None),
    ColAnalysisSel => ("Column Analysis - Selected Columns", "Analysis", None),
    UniqueValues => ("Unique Values - Selected Column", "Analysis", None),
    Pivot => ("Pivot Table - Selected Columns", "Analysis", None),
    ColumnLookup => ("Column Lookup…", "Analysis", None),

    // ---- View ----
    CommandPalette => ("Command Launcher", "View", ks(CMD_SHIFT, Key::P)),
    Preferences => ("Edit Preferences", "View", ks(CMD, Key::Comma)),
    ToggleSidebar => ("Toggle Sidebar", "View", ks(CMD_SHIFT, Key::B)),
    ToggleMetadata => ("Toggle File Metadata Bar", "View", ks(CMD_SHIFT, Key::D)),
    ToggleEditorPane => ("Toggle Editor Pane", "View", ks(CMD_SHIFT, Key::E)),
    ToggleRowLabels => ("Toggle Row Labels", "View", None),
    ToggleColLabels => ("Toggle Column Labels", "View", None),
    SetColWidth => ("Set Selected Column Width(s)…", "View", None),
    AutofitCols => ("Auto-Fit Selected Column Width(s)", "View", None),
    ZoomIn => ("Increase Text Size", "View", ks(CMD, Key::Equals)),
    ZoomOut => ("Decrease Text Size", "View", ks(CMD, Key::Minus)),
    ThemeLight => ("Theme: Light", "View", None),
    ThemeDark => ("Theme: Dark", "View", None),
    ThemeDracula => ("Theme: Dracula", "View", None),
    ThemeSolDark => ("Theme: Solarized Dark", "View", None),
    ThemeSolLight => ("Theme: Solarized Light", "View", None),

    // ---- Web ----
    FollowLinks => ("Follow Selected Hyperlink(s)", "Web", ks(CMD, Key::R)),
    WebSearch => ("Web Search for Selected Terms", "Web", None),
    MapSearch => ("Web Search for Selected Places in Map", "Web", None),
    EmailAddresses => ("Email Selected Email Addresses", "Web", None),

    // ---- Help ----
    WhatsNew => ("What's New in FI CSV", "Help", None),
    CheckUpdates => ("Check for Updates…", "Help", None),
    About => ("About FI CSV", "Help", None),
}

/// Whether `c` may fire from its keyboard shortcut right now: not a grid command while
/// typing in a text field, and nothing but the launcher while a dialog is open.
pub fn allowed(c: Cmd, text_focus: bool, modal: bool) -> bool {
    if modal {
        return c == Cmd::CommandPalette;
    }
    !(text_focus && is_grid_only(c))
}

/// Commands that edit the grid and must not fire while typing in a text field.
pub fn is_grid_only(c: Cmd) -> bool {
    matches!(c.category(), "Insert" | "Remove" | "Move" | "Sort" | "Select" | "Transform")
        || matches!(c, Cmd::Undo | Cmd::Redo | Cmd::FollowLinks)
}

pub fn shortcut_text(ctx: &egui::Context, c: Cmd) -> String {
    c.shortcut().map(|s| ctx.format_shortcut(&s)).unwrap_or_default()
}

pub const MENUS: &[&str] = &[
    "File", "Edit", "Select", "Insert", "Remove", "Move", "Sort", "Filter", "Transform", "Headers", "Analysis", "View", "Web", "Help",
];

/// One row of a menu. The same layout drives the in-window menu bar (Windows, Linux)
/// and the system menu bar (macOS), so the two can't drift apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry {
    /// A command under its own name.
    Item(Cmd),
    /// A command under a shorter label, for rows whose submenu or check mark already
    /// says the rest ("Theme ▸ Light", "✓ Sidebar").
    Named(Cmd, &'static str),
    Sep,
    Sub(&'static str, &'static [Entry]),
    /// "Open Recent" and its files (filled in at run time).
    Recent,
    /// The transform catalogue (filled in at run time).
    Transforms,
}

/// The rows of a top-level menu, grouped so no menu grows taller than a small window.
pub fn menu(name: &str) -> &'static [Entry] {
    use Cmd::*;
    use Entry::*;
    match name {
        "File" => &[
            Item(NewFile),
            Item(NewWindow),
            Item(OpenFile),
            Item(OpenFolder),
            Recent,
            Item(GoToFile),
            Sep,
            Item(SaveFile),
            Item(SaveAs),
            Item(SaveAll),
            Sub("Save Options", &[Item(SaveVisibleAs), Item(SaveParams)]),
            Sep,
            Sub("Reload", &[Item(Reload), Named(ReloadParams, "Reload with Different Parameters")]),
            Sub("Import & Export", &[Item(ImportJsonXml), Item(ExportJsonXml), Item(ExportPdf)]),
            Item(Print),
            Sep,
            Sub("Manage File", &[Item(DuplicateFile), Item(RenameFile), Item(MoveFile), Named(ToggleReadOnly, "Read-Only"), Sep, Item(DeleteFile)]),
            Sub(
                "Open Externally",
                &[Named(ShowInFileSystem, "Show in File System"), Named(OpenInTextEditor, "Open in Text Editor"), Named(OpenTerminal, "Open Terminal Here")],
            ),
            Sub("Copy to Clipboard", &[Named(CopyFileName, "File Name"), Named(CopyFilePath, "File Path"), Named(CopyFolderPath, "Folder Path")]),
            Sep,
            Sub("Switch Tab", &[Named(TabLeft, "To the Left"), Named(TabRight, "To the Right")]),
            Item(CloseFile),
            Sub("Close More", &[Item(CloseAll), Item(CloseOthers), Sep, Item(CloseFolder)]),
            Sep,
            Item(Exit),
        ],
        "Edit" => &[
            Item(Undo),
            Item(Redo),
            Sep,
            Item(Copy),
            Item(CopyWithHeader),
            Item(Cut),
            Item(Paste),
            Item(Clear),
            Item(EditCell),
            Sep,
            Item(Find),
            Item(FindNext),
            Item(FindPrev),
            Item(FindAll),
            Sep,
            Item(Replace),
            Item(ReplaceNext),
            Item(ReplaceAll),
        ],
        "Select" => &[
            Item(SelectAll),
            Item(SelectRows),
            Item(SelectCols),
            Item(SelectTo),
            Sep,
            Item(SelectDupRows),
            Item(SelectDupRowsSelCols),
            Item(SelectDupCols),
            Sep,
            Item(GoToCell),
            Item(GoTop),
            Item(GoBottom),
            Item(GoFarLeft),
            Item(GoFarRight),
        ],
        "Insert" => &[
            Item(InsertRowsBefore),
            Item(InsertRowsAfter),
            Item(InsertRowsMulti),
            Sep,
            Item(InsertColsBefore),
            Item(InsertColsAfter),
            Item(InsertColsMulti),
            Sep,
            Item(InsertCellsDown),
            Item(InsertCellsRight),
            Sep,
            Item(AddIdColumn),
        ],
        "Remove" => &[
            Item(RemoveRows),
            Item(RemoveCols),
            Sep,
            Item(RemoveCellsUp),
            Item(RemoveCellsLeft),
            Sep,
            Item(RemoveDupRows),
            Item(RemoveDupRowsSelCols),
            Item(RemoveDupCols),
            Item(RemoveDupColsSelRows),
            Sep,
            Item(RemoveEmptyRows),
            Item(RemoveEmptyRowsSelCols),
            Item(RemoveEmptyCols),
            Item(RemoveEmptyColsSelRows),
            Sep,
            Item(RemoveExtraneous),
            Item(RemoveFilteredHidden),
        ],
        "Move" => &[
            Item(DuplicateRows),
            Item(DuplicateRowsMulti),
            Item(DuplicateCols),
            Item(DuplicateColsMulti),
            Item(DupDown),
            Item(DupUp),
            Sep,
            Item(MoveCellUp),
            Item(MoveCellDown),
            Item(MoveCellLeft),
            Item(MoveCellRight),
            Sep,
            Item(MoveRowsUp),
            Item(MoveRowsDown),
            Item(MoveColsLeft),
            Item(MoveColsRight),
            Sep,
            Item(MoveRowsAbove),
            Item(MoveColsLeftOf),
        ],
        "Sort" => &[
            Item(SortColAsc),
            Item(SortColDesc),
            Sep,
            Item(SortRowAsc),
            Item(SortRowDesc),
            Sep,
            Item(SortCellsVAsc),
            Item(SortCellsVDesc),
            Sep,
            Item(SortCellsHAsc),
            Item(SortCellsHDesc),
        ],
        "Filter" => &[
            Item(AddFilter),
            Item(FilterSelCol),
            Item(FilterSelContents),
            Item(FilterValues),
            Sep,
            Item(ViewFilters),
            Item(RefreshFilters),
            Item(RemoveFilters),
            Sep,
            Item(HideRows),
            Item(HideCols),
            Item(HideAllButRows),
            Item(HideAllButCols),
            Item(HideEmptyRows),
            Item(HideEmptyCols),
            Sep,
            Item(ShowAllRows),
            Item(ShowAllCols),
        ],
        "Transform" => &[Transforms, Sep, Item(TransposeTable)],
        "Headers" => &[Named(ToggleHeader, "Header Row"), Item(SetHeaderRow), Item(RemoveHeader)],
        "Analysis" => &[
            Item(OpenAnalysis),
            Sep,
            Item(StatsAll),
            Item(StatsSelCols),
            Item(StatsSelCells),
            Item(StatsSelCellsByCols),
            Sep,
            Item(ColAnalysisAll),
            Item(ColAnalysisSel),
            Sep,
            Item(UniqueValues),
            Item(Pivot),
            Item(ColumnLookup),
        ],
        "View" => &[
            Item(CommandPalette),
            Item(Preferences),
            Sep,
            Named(ToggleSidebar, "Sidebar"),
            Named(ToggleMetadata, "File Metadata Bar"),
            Named(ToggleEditorPane, "Editor Pane"),
            Named(ToggleRowLabels, "Row Labels"),
            Named(ToggleColLabels, "Column Labels"),
            Sep,
            Item(SetColWidth),
            Item(AutofitCols),
            Sep,
            Item(ZoomIn),
            Item(ZoomOut),
            Sep,
            Sub(
                "Theme",
                &[
                    Named(ThemeLight, "Light"),
                    Named(ThemeDark, "Dark"),
                    Named(ThemeDracula, "Dracula"),
                    Named(ThemeSolDark, "Solarized Dark"),
                    Named(ThemeSolLight, "Solarized Light"),
                ],
            ),
        ],
        "Web" => &[Item(FollowLinks), Item(WebSearch), Item(MapSearch), Item(EmailAddresses)],
        "Help" => &[Item(WhatsNew), Item(CheckUpdates), Item(About)],
        _ => &[],
    }
}

/// Every command reachable from `entries`, submenus included.
#[cfg(test)]
pub fn menu_commands(entries: &[Entry], out: &mut Vec<Cmd>) {
    for e in entries {
        match *e {
            Entry::Item(c) | Entry::Named(c, _) => out.push(c),
            Entry::Sub(_, inner) => menu_commands(inner, out),
            Entry::Sep | Entry::Recent | Entry::Transforms => {}
        }
    }
}

/// Score how well one query word matches `text` (both lowercase). Tiers, best first:
/// text starts with it > it starts a word > plain substring > letters in order (fuzzy).
fn token_score(tok: &[char], text: &[char]) -> Option<i32> {
    let n = tok.len();
    let word_start = |i: usize| i == 0 || !text[i - 1].is_alphanumeric();
    let mut best: Option<i32> = None;
    if n <= text.len() {
        for i in 0..=text.len() - n {
            if text[i..i + n] == *tok {
                let s = if i == 0 { 1000 } else if word_start(i) { 800 } else { 500 };
                best = best.max(Some(s));
                if s == 1000 {
                    break;
                }
            }
        }
    }
    if best.is_some() {
        return best;
    }
    // Fuzzy fallback: letters in order, rewarding runs and word starts. Capped below the
    // substring tiers so a scattered match never outranks a real one.
    let (mut score, mut ti, mut prev) = (0, 0, false);
    for &qc in tok {
        let mut found = false;
        while ti < text.len() {
            let hit = text[ti] == qc;
            ti += 1;
            if hit {
                score += if prev { 5 } else { 1 } + if word_start(ti - 1) { 8 } else { 0 };
                found = true;
                prev = true;
                break;
            }
            prev = false;
        }
        if !found {
            return None;
        }
    }
    Some(score.min(450))
}

/// Fuzzy match for the launcher. Every whitespace-separated query word must match
/// somewhere in `text`; higher = better, `None` = no match.
pub fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let mut score = 0;
    for word in q.split_whitespace() {
        let w: Vec<char> = word.chars().collect();
        score += token_score(&w, &t)? + 10 * w.len() as i32;
    }
    // The whole query appearing as typed (e.g. "select all") beats the words scattered.
    if q.contains(' ') && text.to_lowercase().contains(&q) {
        score += 400;
    }
    Some(score * 10 - t.len() as i32)
}

/// Launcher score for a command: matches in its name count more than matches that
/// need the category ("Filter", "File" …) to succeed.
pub fn command_score(query: &str, name: &str, category: &str) -> Option<i32> {
    let in_name = fuzzy_score(query, name).map(|s| s + 3000);
    let with_cat = fuzzy_score(query, &format!("{category} {name}"));
    in_name.max(with_cat)
}

#[cfg(test)]
mod menu_tests {
    use super::*;

    /// Nothing may fall out of the menus when they are regrouped: every command sits in
    /// exactly one place, in the menu named by its category. ("Transform…" is reached
    /// through the transform list instead.)
    #[test]
    fn every_command_is_in_its_menu_exactly_once() {
        let mut seen: Vec<Cmd> = Vec::new();
        for &name in MENUS {
            let mut here = Vec::new();
            menu_commands(menu(name), &mut here);
            assert!(!here.is_empty() || name == "Transform", "menu {name} is empty");
            for c in &here {
                assert_eq!(c.category(), name, "{c:?} is filed under {name}");
            }
            seen.extend(here);
        }
        for &c in ALL {
            let n = seen.iter().filter(|&&s| s == c).count();
            let want = if c == Cmd::Transform { 0 } else { 1 };
            assert_eq!(n, want, "{c:?} appears {n} times in the menus");
        }
        assert!(menu("Transform").contains(&Entry::Transforms));
        assert!(menu("File").contains(&Entry::Recent));
    }

    /// The bug behind "File won't open": a menu taller than the window. Keep every
    /// menu, and every submenu, short enough for a small window without scrolling.
    #[test]
    fn menus_stay_short() {
        fn check(name: &str, entries: &[Entry]) {
            let rows = entries.iter().filter(|e| !matches!(e, Entry::Sep)).count();
            assert!(rows <= 20, "{name} has {rows} rows");
            for e in entries {
                if let Entry::Sub(label, inner) = e {
                    check(label, inner);
                }
            }
        }
        for &name in MENUS {
            check(name, menu(name));
        }
    }

    #[test]
    fn separators_are_tidy() {
        fn check(name: &str, entries: &[Entry]) {
            assert!(!matches!(entries.first(), Some(Entry::Sep)) && !matches!(entries.last(), Some(Entry::Sep)), "{name} starts or ends with a separator");
            for w in entries.windows(2) {
                assert!(!(w[0] == Entry::Sep && w[1] == Entry::Sep), "{name} has a double separator");
            }
            for e in entries {
                if let Entry::Sub(label, inner) = e {
                    check(label, inner);
                }
            }
        }
        for &name in MENUS {
            check(name, menu(name));
        }
    }
}

#[cfg(test)]
mod launcher_tests {
    use super::*;

    fn rank(query: &str) -> Vec<&'static str> {
        let mut v: Vec<(i32, &'static str)> =
            ALL.iter().filter_map(|&c| command_score(query, c.name(), c.category()).map(|s| (s, c.name()))).collect();
        v.sort_by(|a, b| b.0.cmp(&a.0));
        v.into_iter().map(|(_, n)| n).collect()
    }

    #[test]
    fn exact_words_beat_scattered_letters() {
        let r = rank("filter");
        let pos = |n: &str| r.iter().position(|x| *x == n).unwrap_or(usize::MAX);
        assert!(pos("Add Filter…") < 3, "{:?}", &r[..5]);
        assert!(pos("Toggle Read-Only") > pos("Hide Empty Row(s)"), "{:?}", &r[..12]);
        let r = rank("unique");
        assert_eq!(r[0], "Unique Values - Selected Column");
        let r = rank("transpose");
        assert!(r[0].starts_with("Transpose"), "{:?}", &r[..3]);
    }

    #[test]
    fn fuzzy_still_works() {
        assert!(fuzzy_score("adflt", "Add Filter...").is_some());
        assert!(fuzzy_score("xyz", "Add Filter...").is_none());
        assert!(fuzzy_score("sort desc", "Sort Selected Column - Descending").is_some());
        assert_eq!(fuzzy_score("", "anything"), Some(0));
    }
}

