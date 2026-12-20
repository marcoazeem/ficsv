//! The system menu bar on macOS: File, Edit and the rest sit at the top of the screen,
//! beside the Apple menu, as in other Mac apps. Built from the same layout as the
//! in-window menus (`commands::menu`), plus what a Mac app is expected to have: an
//! application menu (About, Settings…, Services, Hide, Quit), a Window menu, and a Help
//! menu with the system's menu search.
//!
//! Choices come back as `Pick`s, which the app runs on its next frame.
//!
//! Shortcuts shown in the menu are real key equivalents, and macOS gives ⌘ combinations
//! to the menu bar before the window sees them. It swallows the key even when the item
//! is greyed out. So whenever a shortcut must not fire (typing in a text field, a dialog
//! open), `sync` takes the key equivalent off the item, and the key reaches the text
//! field instead. Shortcuts without ⌘ (⌥R, say) reach the window first and are handled
//! there, as on other systems; either way a key press runs its command exactly once.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenuItem};
use objc2_foundation::NSString;

use crate::commands::{self, Cmd, Entry};

/// What was chosen in the menu bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    Cmd(Cmd),
    Transform(usize),
    /// The n-th recent file.
    Recent(usize),
    ClearRecent,
}

/// Commands that live in the application menu on a Mac, not in File, View or Help.
pub const APP_MENU: [Cmd; 4] = [Cmd::About, Cmd::CheckUpdates, Cmd::Preferences, Cmd::Exit];

/// A menu's title in the menu bar. macOS adds rows of its own ("Start Dictation…",
/// "Emoji & Symbols") to a menu called exactly "Edit", and to one set up after launch
/// it adds each several times over, more as time goes on. An invisible zero-width space
/// keeps the menu ours.
fn title(name: &str) -> String {
    if name == "Edit" { "Edit\u{200B}".to_string() } else { name.to_string() }
}

fn id_of(pick: &Pick) -> String {
    match pick {
        Pick::Cmd(c) => format!("cmd:{}", commands::ALL.iter().position(|x| x == c).unwrap_or(usize::MAX)),
        Pick::Transform(i) => format!("transform:{i}"),
        Pick::Recent(i) => format!("recent:{i}"),
        Pick::ClearRecent => "recent:clear".into(),
    }
}

pub fn parse_id(id: &str) -> Option<Pick> {
    let (kind, rest) = id.split_once(':')?;
    match (kind, rest) {
        ("recent", "clear") => Some(Pick::ClearRecent),
        ("cmd", n) => commands::ALL.get(n.parse::<usize>().ok()?).copied().map(Pick::Cmd),
        ("transform", n) => n.parse().ok().map(Pick::Transform),
        ("recent", n) => n.parse().ok().map(Pick::Recent),
        _ => None,
    }
}

/// An egui key as a physical key code, for the keys shortcuts use.
fn code(key: egui::Key) -> Option<Code> {
    use egui::Key as K;
    Some(match key {
        K::A => Code::KeyA,
        K::B => Code::KeyB,
        K::C => Code::KeyC,
        K::D => Code::KeyD,
        K::E => Code::KeyE,
        K::F => Code::KeyF,
        K::G => Code::KeyG,
        K::H => Code::KeyH,
        K::I => Code::KeyI,
        K::J => Code::KeyJ,
        K::K => Code::KeyK,
        K::L => Code::KeyL,
        K::M => Code::KeyM,
        K::N => Code::KeyN,
        K::O => Code::KeyO,
        K::P => Code::KeyP,
        K::Q => Code::KeyQ,
        K::R => Code::KeyR,
        K::S => Code::KeyS,
        K::T => Code::KeyT,
        K::U => Code::KeyU,
        K::V => Code::KeyV,
        K::W => Code::KeyW,
        K::X => Code::KeyX,
        K::Y => Code::KeyY,
        K::Z => Code::KeyZ,
        K::Num0 => Code::Digit0,
        K::Num1 => Code::Digit1,
        K::Num2 => Code::Digit2,
        K::Num3 => Code::Digit3,
        K::Num4 => Code::Digit4,
        K::Num5 => Code::Digit5,
        K::Num6 => Code::Digit6,
        K::Num7 => Code::Digit7,
        K::Num8 => Code::Digit8,
        K::Num9 => Code::Digit9,
        K::Comma => Code::Comma,
        K::Period => Code::Period,
        K::Minus => Code::Minus,
        K::Equals => Code::Equal,
        K::Enter => Code::Enter,
        K::Backspace => Code::Backspace,
        K::Delete => Code::Delete,
        K::Tab => Code::Tab,
        K::Home => Code::Home,
        K::End => Code::End,
        K::PageUp => Code::PageUp,
        K::PageDown => Code::PageDown,
        K::ArrowLeft => Code::ArrowLeft,
        K::ArrowRight => Code::ArrowRight,
        K::ArrowUp => Code::ArrowUp,
        K::ArrowDown => Code::ArrowDown,
        K::F1 => Code::F1,
        K::F2 => Code::F2,
        K::F3 => Code::F3,
        K::F4 => Code::F4,
        K::F5 => Code::F5,
        K::F6 => Code::F6,
        K::F7 => Code::F7,
        K::F8 => Code::F8,
        K::F9 => Code::F9,
        K::F10 => Code::F10,
        K::F11 => Code::F11,
        K::F12 => Code::F12,
        _ => return None,
    })
}

/// The key equivalent for a command: its shortcut, and ⌘Q for Quit.
fn accelerator(c: Cmd) -> Option<Accelerator> {
    if c == Cmd::Exit {
        return Some(Accelerator::new(Modifiers::META, Code::KeyQ));
    }
    let s = c.shortcut()?;
    let m = s.modifiers;
    let mut mods = Modifiers::empty();
    if m.command || m.mac_cmd {
        mods |= Modifiers::META;
    }
    if m.ctrl {
        mods |= Modifiers::CONTROL;
    }
    if m.alt {
        mods |= Modifiers::ALT;
    }
    if m.shift {
        mods |= Modifiers::SHIFT;
    }
    Some(Accelerator::new(mods, code(s.logical_key)?))
}

/// A menu's rows without the commands that moved to the application menu, and without
/// the separators that leaves dangling.
fn without_app_commands(entries: &[Entry]) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for e in entries {
        match *e {
            Entry::Item(c) | Entry::Named(c, _) if APP_MENU.contains(&c) => {}
            Entry::Sep if out.is_empty() || out.last() == Some(&Entry::Sep) => {}
            e => out.push(e),
        }
    }
    while out.last() == Some(&Entry::Sep) {
        out.pop();
    }
    out
}

enum Item {
    Plain(MenuItem),
    Check(CheckMenuItem),
}

impl Item {
    fn as_dyn(&self) -> &dyn IsMenuItem {
        match self {
            Item::Plain(i) => i,
            Item::Check(i) => i,
        }
    }

    fn set_enabled(&self, on: bool) {
        match self {
            Item::Plain(i) => i.set_enabled(on),
            Item::Check(i) => i.set_enabled(on),
        }
    }

    /// Show the check mark the app wants. (A check item flips itself when clicked; the
    /// app's state is the truth.)
    fn set_checked(&self, on: bool) {
        if let Item::Check(i) = self
            && i.is_checked() != on
        {
            i.set_checked(on);
        }
    }
}

/// An item's key equivalent, which can be taken off and put back. Done through AppKit:
/// the menu library can set a key equivalent but not clear one.
struct Keys {
    item: Retained<NSMenuItem>,
    key: Retained<NSString>,
    mask: NSEventModifierFlags,
    live: bool,
}

impl Keys {
    /// The item at `path` (titles, from the menu bar down), which must have a key
    /// equivalent.
    fn find(path: &[String]) -> Option<Keys> {
        let mtm = MainThreadMarker::new()?;
        let mut menu = NSApplication::sharedApplication(mtm).mainMenu()?;
        let (last, parents) = path.split_last()?;
        for title in parents {
            menu = menu.itemWithTitle(&NSString::from_str(title))?.submenu()?;
        }
        let item = menu.itemWithTitle(&NSString::from_str(last))?;
        let key = item.keyEquivalent();
        if key.length() == 0 {
            return None;
        }
        Some(Keys { mask: item.keyEquivalentModifierMask(), key, item, live: true })
    }

    fn set(&mut self, live: bool) {
        if self.live == live {
            return;
        }
        if live {
            self.item.setKeyEquivalent(&self.key);
            self.item.setKeyEquivalentModifierMask(self.mask);
        } else {
            self.item.setKeyEquivalent(&NSString::new());
        }
        self.live = live;
    }
}

/// A command's row in the menu bar.
struct Row {
    item: Item,
    /// Its key equivalent, for commands with a shortcut that can be switched off.
    keys: Option<Keys>,
}

/// What `sync` is told about a command.
#[derive(Clone, Copy, PartialEq)]
pub struct ItemState {
    /// Can it be chosen from the menu?
    pub enabled: bool,
    /// May its keyboard shortcut fire?
    pub keys: bool,
    /// `Some` for commands that show a check mark.
    pub checked: Option<bool>,
}

pub struct NativeMenu {
    /// Owns the menu bar; dropping it would take the menus down.
    menu: Menu,
    rows: HashMap<Cmd, Row>,
    applied: HashMap<Cmd, ItemState>,
    /// The Transform menu's rows.
    transforms: Vec<MenuItem>,
    recent: Submenu,
    recent_items: Vec<MenuItem>,
    /// The files the Open Recent submenu lists now.
    recent_shown: Option<Vec<String>>,
    /// Can the rows that aren't commands (transforms, recent files) be chosen?
    extras_enabled: bool,
    rx: Receiver<String>,
}

struct Builder<'a> {
    rows: HashMap<Cmd, Row>,
    /// Where each row with a switchable key equivalent is: titles from the menu bar down.
    keyed: Vec<(Cmd, Vec<String>)>,
    /// The titles of the menus being filled, outermost first.
    path: Vec<String>,
    transform_items: Vec<MenuItem>,
    recent: Option<Submenu>,
    transforms: Transforms<'a>,
    is_check: &'a dyn Fn(Cmd) -> bool,
}

/// The Transform menu's submenus: each with its transforms' indices and labels.
pub type Transforms<'a> = &'a [(&'a str, Vec<(usize, String)>)];

/// Text as the menu shows it: a lone `&` would be taken as marking a mnemonic letter.
fn text(s: &str) -> String {
    s.replace('&', "&&")
}

fn err(e: muda::Error) -> String {
    format!("menu bar: {e}")
}

impl Builder<'_> {
    /// Add the row for `c` to the end of `menu`.
    fn command(&mut self, menu: &Submenu, c: Cmd, label: &str) -> Result<(), String> {
        let id = id_of(&Pick::Cmd(c));
        let accel = accelerator(c);
        let item = if (self.is_check)(c) {
            Item::Check(CheckMenuItem::with_id(id, text(label), true, false, accel))
        } else {
            Item::Plain(MenuItem::with_id(id, text(label), true, accel))
        };
        menu.append(item.as_dyn()).map_err(err)?;
        // Quit keeps ⌘Q whatever happens.
        if accel.is_some() && c != Cmd::Exit {
            let mut path = self.path.clone();
            path.push(label.to_string());
            self.keyed.push((c, path));
        }
        self.rows.insert(c, Row { item, keys: None });
        Ok(())
    }

    fn fill(&mut self, menu: &Submenu, entries: &[Entry]) -> Result<(), String> {
        for e in entries {
            match *e {
                Entry::Item(c) => self.command(menu, c, c.name())?,
                Entry::Named(c, label) => self.command(menu, c, label)?,
                Entry::Sep => menu.append(&PredefinedMenuItem::separator()).map_err(err)?,
                Entry::Sub(label, inner) => {
                    let sub = Submenu::new(text(label), true);
                    self.path.push(label.to_string());
                    self.fill(&sub, inner)?;
                    self.path.pop();
                    menu.append(&sub).map_err(err)?;
                }
                Entry::Recent => {
                    let sub = Submenu::new("Open Recent", true);
                    menu.append(&sub).map_err(err)?;
                    self.recent = Some(sub);
                }
                Entry::Transforms => {
                    for (group, items) in self.transforms {
                        let sub = Submenu::new(text(group), true);
                        for (i, label) in items {
                            let item = MenuItem::with_id(id_of(&Pick::Transform(*i)), text(label), true, None);
                            sub.append(&item).map_err(err)?;
                            self.transform_items.push(item);
                        }
                        menu.append(&sub).map_err(err)?;
                    }
                }
            }
        }
        Ok(())
    }
}

impl NativeMenu {
    /// Build the menu bar and make it the application's. Call on the main thread, once
    /// the app has launched (so it replaces the default menu winit puts there).
    /// `transforms`: the Transform menu's submenus.
    /// `is_check`: whether a command shows a check mark.
    pub fn install(ctx: &egui::Context, app_name: &str, transforms: Transforms, is_check: &dyn Fn(Cmd) -> bool) -> Result<Self, String> {
        let mut b = Builder { rows: HashMap::new(), keyed: Vec::new(), path: Vec::new(), transform_items: Vec::new(), recent: None, transforms, is_check };
        let menu = Menu::new();

        // The application menu (macOS shows it under the app's name whatever we call it).
        let app = Submenu::new(app_name, true);
        b.path.push(app_name.to_string());
        b.command(&app, Cmd::About, &format!("About {app_name}"))?;
        b.command(&app, Cmd::CheckUpdates, Cmd::CheckUpdates.name())?;
        app.append(&PredefinedMenuItem::separator()).map_err(err)?;
        b.command(&app, Cmd::Preferences, "Settings…")?;
        app.append(&PredefinedMenuItem::separator()).map_err(err)?;
        app.append(&PredefinedMenuItem::services(None)).map_err(err)?;
        app.append(&PredefinedMenuItem::separator()).map_err(err)?;
        app.append(&PredefinedMenuItem::hide(Some(&format!("Hide {app_name}")))).map_err(err)?;
        app.append(&PredefinedMenuItem::hide_others(None)).map_err(err)?;
        app.append(&PredefinedMenuItem::show_all(None)).map_err(err)?;
        app.append(&PredefinedMenuItem::separator()).map_err(err)?;
        // Our own Quit rather than the system's, so unsaved files get their prompt.
        b.command(&app, Cmd::Exit, &format!("Quit {app_name}"))?;
        b.path.pop();
        menu.append(&app).map_err(err)?;

        let window = Submenu::new("Window", true);
        window.append(&PredefinedMenuItem::minimize(None)).map_err(err)?;
        window.append(&PredefinedMenuItem::zoom(None)).map_err(err)?;
        window.append(&PredefinedMenuItem::separator()).map_err(err)?;
        window.append(&PredefinedMenuItem::bring_all_to_front(None)).map_err(err)?;

        let mut help = None;
        for &name in commands::MENUS {
            let sub = Submenu::new(title(name), true);
            b.path.push(title(name));
            b.fill(&sub, &without_app_commands(commands::menu(name)))?;
            b.path.pop();
            if name == "Help" {
                menu.append(&window).map_err(err)?;
                help = Some(sub.clone());
            }
            menu.append(&sub).map_err(err)?;
        }
        let recent = b.recent.take().ok_or("menu bar: no Open Recent menu")?;

        let mtm = MainThreadMarker::new().ok_or("menu bar: not on the main thread")?;
        let before = NSApplication::sharedApplication(mtm).mainMenu();
        menu.init_for_nsapp();
        // Every shortcut in the menu must be one we can switch off, or it would swallow
        // keys meant for a text field. If one can't be, the menus stay in the window.
        for (c, path) in &b.keyed {
            match (Keys::find(path), b.rows.get_mut(c)) {
                (Some(keys), Some(row)) => row.keys = Some(keys),
                _ => {
                    NSApplication::sharedApplication(mtm).setMainMenu(before.as_deref());
                    return Err(format!("menu bar: can't reach the shortcut of “{}”", c.name()));
                }
            }
        }
        window.set_as_windows_menu_for_nsapp();
        if let Some(help) = &help {
            // Gives the Help menu the system's "Search" field, which finds any menu item.
            help.set_as_help_menu_for_nsapp();
        }

        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            let _ = tx.send(e.id.0);
            ctx.request_repaint();
        })));

        Ok(NativeMenu {
            menu,
            rows: b.rows,
            applied: HashMap::new(),
            transforms: b.transform_items,
            recent,
            recent_items: Vec::new(),
            recent_shown: None,
            extras_enabled: true,
            rx,
        })
    }

    /// Bring check marks, greyed-out items, live shortcuts and the recent files in line
    /// with the app. Cheap when nothing changed. `modal`: a dialog is open, so nothing
    /// behind it can be chosen.
    pub fn sync(&mut self, state: impl Fn(Cmd) -> ItemState, recent: &[String], modal: bool) {
        for (&c, row) in &mut self.rows {
            let want = state(c);
            if self.applied.get(&c) != Some(&want) {
                if let Some(keys) = &mut row.keys {
                    keys.set(want.keys);
                }
                row.item.set_enabled(want.enabled);
                self.applied.insert(c, want);
            }
            if let Some(on) = want.checked {
                row.item.set_checked(on);
            }
        }
        if self.recent_shown.as_deref() != Some(recent) {
            while self.recent.remove_at(0).is_some() {}
            self.recent_items.clear();
            for (i, path) in recent.iter().enumerate() {
                let (name, folder) = crate::menus::path_parts(path);
                let label = if folder.is_empty() { name } else { format!("{name}  —  {folder}") };
                let item = MenuItem::with_id(id_of(&Pick::Recent(i)), text(&label), self.extras_enabled, None);
                let _ = self.recent.append(&item);
                self.recent_items.push(item);
            }
            if !recent.is_empty() {
                let _ = self.recent.append(&PredefinedMenuItem::separator());
            }
            let clear = MenuItem::with_id(id_of(&Pick::ClearRecent), "Clear Menu", self.extras_enabled && !recent.is_empty(), None);
            let _ = self.recent.append(&clear);
            if !recent.is_empty() {
                self.recent_items.push(clear);
            }
            self.recent_shown = Some(recent.to_vec());
        }
        if self.extras_enabled == modal {
            self.extras_enabled = !modal;
            for item in self.transforms.iter().chain(&self.recent_items) {
                item.set_enabled(!modal);
            }
        }
    }

    /// What was chosen since the last call.
    pub fn picks(&mut self) -> Vec<Pick> {
        self.rx.try_iter().filter_map(|id| parse_id(&id)).collect()
    }
}

impl Drop for NativeMenu {
    fn drop(&mut self) {
        self.menu.remove_for_nsapp();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for pick in [Pick::Cmd(Cmd::NewFile), Pick::Cmd(Cmd::About), Pick::Transform(7), Pick::Recent(3), Pick::ClearRecent] {
            assert_eq!(parse_id(&id_of(&pick)), Some(pick));
        }
        for &c in commands::ALL {
            assert_eq!(parse_id(&id_of(&Pick::Cmd(c))), Some(Pick::Cmd(c)));
        }
        assert_eq!(parse_id("nonsense"), None);
        assert_eq!(parse_id("cmd:99999"), None);
        assert_eq!(parse_id("recent:x"), None);
    }

    /// Every shortcut must make it into the menu bar, or it would silently be missing
    /// from the menu while still working from the keyboard.
    #[test]
    fn every_shortcut_has_a_key_equivalent() {
        for &c in commands::ALL {
            if c.shortcut().is_some() {
                assert!(accelerator(c).is_some(), "{c:?} has a shortcut the menu bar can't show");
            }
        }
        assert!(accelerator(Cmd::Exit).is_some(), "Quit is ⌘Q");
    }

    /// Two enabled items with one key equivalent: macOS runs whichever comes first, so
    /// the other would be dead. ⌘H (Hide) and ⌘M (Minimize) belong to the system's items.
    #[test]
    fn key_equivalents_are_unique() {
        let mut seen: HashMap<Accelerator, Cmd> = HashMap::new();
        let system = [Accelerator::new(Modifiers::META, Code::KeyH), Accelerator::new(Modifiers::META, Code::KeyM), Accelerator::new(Modifiers::META | Modifiers::ALT, Code::KeyH)];
        for &c in commands::ALL {
            let Some(a) = accelerator(c) else { continue };
            assert!(!system.contains(&a), "{c:?} uses a shortcut that belongs to macOS");
            if let Some(other) = seen.insert(a, c) {
                panic!("{c:?} and {other:?} share a shortcut");
            }
        }
    }

    /// The application-menu commands are plain top-level rows, so taking them out of
    /// File, View and Help is all it takes, and nothing else goes missing.
    #[test]
    fn app_menu_commands_leave_their_menus_tidy() {
        let mut left = Vec::new();
        for &name in commands::MENUS {
            let rows = without_app_commands(commands::menu(name));
            assert!(rows.first() != Some(&Entry::Sep) && rows.last() != Some(&Entry::Sep), "{name} starts or ends with a separator");
            assert!(!rows.windows(2).any(|w| w[0] == Entry::Sep && w[1] == Entry::Sep), "{name} has a double separator");
            commands::menu_commands(&rows, &mut left);
        }
        for &c in commands::ALL {
            let n = left.iter().filter(|&&x| x == c).count();
            let want = if APP_MENU.contains(&c) || c == Cmd::Transform { 0 } else { 1 };
            assert_eq!(n, want, "{c:?} appears {n} times outside the application menu");
        }
    }
}
