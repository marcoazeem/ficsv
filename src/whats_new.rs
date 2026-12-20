//! "What's new", in the app instead of on a GitHub page.
//!
//! The notes are WHATSNEW.md at the top of the repo. The release workflow publishes it
//! as each release's text, and it is built into the app, so:
//!   - the update window shows the notes of every release newer than this one (they
//!     come with the update check: no extra request);
//!   - the first launch after an update shows the built-in notes once;
//!   - Help ▸ What's New shows them again.
//!
//! Notes are shown as text (headings, bullets, **bold**, *italic*, `code`, https links)
//! and never run or load anything.

use crate::ui_kit;
use egui::text::{LayoutJob, TextFormat};
use egui::{FontId, RichText, Ui};

/// The notes that ship inside this build.
const BUNDLED: &str = include_str!("../WHATSNEW.md");

/// A line the release workflow puts after the notes in a release's text. What follows
/// it (where to download, how to open an unsigned build) is for the web page only.
pub const END_OF_NOTES: &str = "<!-- end of what's new -->";

#[derive(Clone, Debug, PartialEq)]
pub struct Notes {
    /// The release these are from; empty when it doesn't need saying.
    pub version: String,
    pub markdown: String,
}

/// This version's notes, or nothing if none were written.
pub fn bundled() -> Vec<Notes> {
    combine(vec![Notes { version: String::new(), markdown: BUNDLED.to_string() }])
}

/// A release's text down to the notes: without the download instructions the workflow
/// adds, and without what GitHub adds by itself ("**Full Changelog**: …"). A release
/// with no written notes comes out empty.
pub fn clean(body: &str) -> String {
    let body = body.replace("\r\n", "\n");
    let mut kept = Vec::new();
    for line in body.lines() {
        let t = line.trim();
        // Releases from before the marker went straight into "## Downloads".
        let downloads = t.starts_with('#') && t.trim_start_matches('#').trim().eq_ignore_ascii_case("downloads");
        if t == END_OF_NOTES || downloads {
            break;
        }
        if !t.starts_with("**Full Changelog**") {
            kept.push(line);
        }
    }
    kept.join("\n").trim().to_string()
}

/// Each release's notes once, in the order given: WHATSNEW.md can stay the same across
/// several releases, and repeating it would look like a bug.
pub fn combine(notes: Vec<Notes>) -> Vec<Notes> {
    let mut seen = std::collections::HashSet::new();
    notes
        .into_iter()
        .filter_map(|n| {
            let markdown = clean(&n.markdown);
            (!markdown.is_empty() && seen.insert(markdown.clone())).then_some(Notes { version: n.version, markdown })
        })
        .collect()
}

/// Should this launch show what's new? `returning`: FI CSV has run on this machine
/// before (someone new gets the welcome screen instead). `last` is the version that
/// ran last time, empty if that was before versions were recorded.
pub fn due(returning: bool, last: &str, current: &str) -> bool {
    // Going back to an older version announces nothing.
    returning && last != current && (last.is_empty() || crate::updater::is_newer(current, last))
}

// ---------------------------------------------------------------------------
// The bit of Markdown release notes use
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
enum Block {
    Heading { text: String, level: usize },
    Bullet { text: String, indent: usize },
    Paragraph(String),
}

fn blocks(markdown: &str) -> Vec<Block> {
    fn flush(para: &mut Vec<&str>, out: &mut Vec<Block>) {
        if !para.is_empty() {
            out.push(Block::Paragraph(para.join(" ")));
            para.clear();
        }
    }
    let mut out = Vec::new();
    let mut para: Vec<&str> = Vec::new();
    for line in markdown.lines() {
        let t = line.trim();
        if t.is_empty() {
            flush(&mut para, &mut out);
        } else if t.starts_with('#') {
            flush(&mut para, &mut out);
            let level = t.chars().take_while(|c| *c == '#').count();
            out.push(Block::Heading { text: t[level..].trim().to_string(), level });
        } else if let Some(text) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            flush(&mut para, &mut out);
            let indent = (line.chars().take_while(|c| *c == ' ').count() / 2).min(3);
            out.push(Block::Bullet { text: text.trim().to_string(), indent });
        } else if let (true, true, Some(Block::Bullet { text, .. })) = (para.is_empty(), line.starts_with("  "), out.last_mut()) {
            // A bullet's wrapped continuation line.
            text.push(' ');
            text.push_str(t);
        } else {
            para.push(t);
        }
    }
    flush(&mut para, &mut out);
    out
}

#[derive(Clone, Debug, PartialEq)]
enum Span {
    Text { text: String, bold: bool, italic: bool },
    Code(String),
    Link { text: String, url: String },
}

/// Only web links open (in the browser); any other kind of link is shown as its text.
fn opens(url: &str) -> bool {
    url.starts_with("https://") && url.len() > "https://".len()
}

/// One line's `**bold**`, `*italic*`, `` `code` ``, `[links](https://…)` and bare
/// https addresses. A mark with no partner is ordinary text.
fn spans(line: &str) -> Vec<Span> {
    fn flush(buf: &mut String, bold: bool, italic: bool, out: &mut Vec<Span>) {
        if !buf.is_empty() {
            out.push(Span::Text { text: std::mem::take(buf), bold, italic });
        }
    }
    let mut out = Vec::new();
    let mut buf = String::new();
    let (mut bold, mut italic) = (false, false);
    let mut i = 0;
    while i < line.len() {
        let rest = &line[i..];
        let c = rest.chars().next().unwrap_or(' ');
        let before_space = buf.chars().last().is_none_or(char::is_whitespace);
        if c == '\\' && rest[1..].starts_with(['*', '`', '[', '\\', '_']) {
            buf.push_str(&rest[1..2]);
            i += 2;
        } else if c == '`'
            && let Some(end) = rest[1..].find('`')
        {
            flush(&mut buf, bold, italic, &mut out);
            out.push(Span::Code(rest[1..1 + end].to_string()));
            i += end + 2;
        } else if rest.starts_with("**") && (bold || rest[2..].contains("**")) {
            flush(&mut buf, bold, italic, &mut out);
            bold = !bold;
            i += 2;
        } else if c == '*' && !rest.starts_with("**") && (italic || (rest[1..].contains('*') && !rest[1..].starts_with(char::is_whitespace))) {
            flush(&mut buf, bold, italic, &mut out);
            italic = !italic;
            i += 1;
        } else if c == '['
            && let Some(close) = rest.find("](")
            && let Some(end) = rest[close..].find(')')
            && !rest[1..close].contains('[')
        {
            flush(&mut buf, bold, italic, &mut out);
            let (text, url) = (rest[1..close].to_string(), rest[close + 2..close + end].trim().to_string());
            out.push(if opens(&url) { Span::Link { text, url } } else { Span::Text { text, bold, italic } });
            i += close + end + 1;
        } else if rest.starts_with("https://") && before_space {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            // "…, see https://example.com." ends the sentence, not the address.
            let url = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')']);
            if opens(url) {
                flush(&mut buf, bold, italic, &mut out);
                out.push(Span::Link { text: url.to_string(), url: url.to_string() });
                i += url.len();
            } else {
                buf.push(c);
                i += c.len_utf8();
            }
        } else {
            buf.push(c);
            i += c.len_utf8();
        }
    }
    flush(&mut buf, bold, italic, &mut out);
    out
}

// ---------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------

/// Draw `notes`. With several releases, each part says which one it is from.
pub fn show(ui: &mut Ui, notes: &[Notes]) {
    let weak = ui.visuals().weak_text_color();
    if notes.is_empty() {
        ui.label(RichText::new("This version has no notes.").color(weak));
        return;
    }
    let labelled = notes.iter().filter(|n| !n.version.is_empty()).count() > 1;
    for (i, n) in notes.iter().enumerate() {
        if i > 0 {
            ui.add_space(12.0);
        }
        if labelled && !n.version.is_empty() {
            ui.label(RichText::new(format!("VERSION {}", n.version)).font(ui_kit::semibold(11.0)).color(weak));
        }
        markdown(ui, &n.markdown);
    }
}

fn markdown(ui: &mut Ui, markdown: &str) {
    let body = egui::TextStyle::Body.resolve(ui.style()).size;
    let accent = ui.visuals().selection.stroke.color;
    ui.spacing_mut().item_spacing.y = 6.0;
    for (i, block) in blocks(markdown).into_iter().enumerate() {
        match block {
            Block::Heading { text, level } => {
                if i > 0 {
                    ui.add_space(6.0);
                }
                let size = match level {
                    0 | 1 => body + 4.0,
                    2 => body + 2.0,
                    _ => body + 0.5,
                };
                line(ui, &text, size, true);
            }
            Block::Bullet { text, indent } => {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add_space(2.0 + indent as f32 * 16.0);
                    ui.label(RichText::new("•").size(body).color(accent));
                    ui.vertical(|ui| line(ui, &text, body, false));
                });
            }
            Block::Paragraph(text) => line(ui, &text, body, false),
        }
    }
}

/// One block's text, wrapped to the width on offer.
fn line(ui: &mut Ui, text: &str, size: f32, heading: bool) {
    let spans = spans(text);
    let v = ui.visuals().clone();
    let color = if heading { v.strong_text_color() } else { v.text_color() };
    let font = |bold: bool| if bold || heading { ui_kit::semibold(size) } else { FontId::proportional(size) };
    let code = |c: &str| (format!("\u{2009}{c}\u{2009}"), FontId::monospace(size - 1.0));
    if !spans.iter().any(|s| matches!(s, Span::Link { .. })) {
        // One piece of text: it wraps, and is selected, as a whole.
        let mut job = LayoutJob::default();
        for s in &spans {
            match s {
                Span::Text { text, bold, italic } => job.append(text, 0.0, TextFormat { italics: *italic, ..TextFormat::simple(font(*bold), color) }),
                Span::Code(c) => {
                    let (text, font) = code(c);
                    job.append(&text, 0.0, TextFormat { background: v.code_bg_color, ..TextFormat::simple(font, color) });
                }
                Span::Link { .. } => {}
            }
        }
        ui.label(job);
        return;
    }
    // A link has to be a widget of its own, so the line is laid out piece by piece.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let height = ui.fonts_mut(|f| f.row_height(&FontId::proportional(size)));
        ui.set_row_height(height);
        for s in &spans {
            match s {
                Span::Text { text, bold, italic } => {
                    let mut t = RichText::new(text).font(font(*bold)).color(color);
                    if *italic {
                        t = t.italics();
                    }
                    ui.label(t);
                }
                Span::Code(c) => {
                    let (text, font) = code(c);
                    ui.label(RichText::new(text).font(font).color(color).background_color(v.code_bg_color));
                }
                Span::Link { text, url } => {
                    // The colour is given: the app's own text colour would win otherwise.
                    ui.hyperlink_to(RichText::new(text).font(font(false)).color(v.hyperlink_color), url);
                }
            }
        }
    });
}

/// The notes in a list that scrolls once it is taller than `max_height`, fading out
/// at an edge that has more beyond it.
pub fn scroll(ui: &mut Ui, id: &str, notes: &[Notes], max_height: f32) {
    const FADE: f32 = 22.0;
    let v = ui.visuals().clone();
    let well = ui_kit::glass::well(v.dark_mode);
    egui::Frame::new().fill(well).corner_radius(10).inner_margin(egui::Margin::symmetric(14, 4)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let out = egui::ScrollArea::vertical().id_salt(id).max_height(max_height).auto_shrink([false, true]).show(ui, |ui| {
            ui.add_space(8.0);
            show(ui, notes);
            ui.add_space(8.0);
        });
        // The well's colour as it looks on the window, for the fades to match.
        let fill = ui_kit::mix(v.window_fill.to_opaque(), well.to_opaque(), well.a() as f32 / 255.0);
        let (list, above) = (out.inner_rect, out.state.offset.y);
        let below = out.content_size.y - list.height() - above;
        if above > 1.0 {
            ui_kit::glass::fade(ui.painter(), egui::Rect::from_min_max(list.min, egui::pos2(list.right(), list.top() + FADE.min(above))), fill, true);
        }
        if below > 1.0 {
            ui_kit::glass::fade(ui.painter(), egui::Rect::from_min_max(egui::pos2(list.left(), list.bottom() - FADE.min(below)), list.max), fill, false);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(version: &str, markdown: &str) -> Notes {
        Notes { version: version.into(), markdown: markdown.into() }
    }

    #[test]
    fn this_version_has_notes_that_read_as_notes() {
        let notes = bundled();
        assert_eq!(notes.len(), 1, "WHATSNEW.md is not empty");
        let blocks = blocks(&notes[0].markdown);
        assert!(matches!(blocks.first(), Some(Block::Heading { .. })), "starts with a heading");
        assert!(blocks.iter().any(|b| matches!(b, Block::Bullet { .. })));
    }

    #[test]
    fn a_release_text_is_cut_down_to_its_notes() {
        let body = format!("## Menus\r\n- **File** opens.\r\n\r\n{END_OF_NOTES}\r\n\r\n## Downloads\r\n- macOS: `ficsv-macos-arm64.zip`\r\n\r\n**Full Changelog**: https://github.com/x/y/compare/v1...v2");
        assert_eq!(clean(&body), "## Menus\n- **File** opens.");
        // Releases from before notes were written: nothing but downloads.
        assert_eq!(clean("## Downloads\n- **macOS**: `a.zip`\n\n**Full Changelog**: https://example.com"), "");
        assert_eq!(clean("\n\n**Full Changelog**: https://example.com\n"), "");
        // What the workflow publishes is the notes file, the marker, then the rest. The
        // file has Windows line endings when git checks it out there.
        let notes = BUNDLED.replace("\r\n", "\n");
        for file in [notes.clone(), notes.replace('\n', "\r\n")] {
            assert_eq!(clean(&format!("{file}\n{END_OF_NOTES}\n\n## Downloads\n…")), notes.trim());
        }
    }

    /// The marker is written by the release workflow and read here: they must agree.
    #[test]
    fn the_release_workflow_marks_the_end_of_the_notes() {
        let workflow = include_str!("../.github/workflows/build.yml");
        assert!(workflow.contains(END_OF_NOTES), "build.yml puts {END_OF_NOTES:?} after WHATSNEW.md");
        assert!(workflow.contains("WHATSNEW.md"));
    }

    #[test]
    fn the_same_notes_are_shown_once() {
        let got = combine(vec![n("0.3.2", "- Faster."), n("0.3.1", "- Faster.\n"), n("0.3.0", "## Downloads\n- a.zip"), n("0.2.9", "- Older.")]);
        assert_eq!(got, vec![n("0.3.2", "- Faster."), n("0.2.9", "- Older.")]);
    }

    #[test]
    fn whats_new_is_due_once_after_an_update() {
        assert!(due(true, "0.2.3", "0.3.0"), "updated");
        assert!(due(true, "", "0.3.0"), "updated from a version that didn't record itself");
        assert!(!due(true, "0.3.0", "0.3.0"), "same version as last time");
        assert!(!due(true, "0.3.1", "0.3.0"), "went back to an older version");
        assert!(!due(false, "", "0.3.0"), "someone new");
    }

    #[test]
    fn notes_split_into_headings_bullets_and_paragraphs() {
        let md = "## Menus\n- One\n  that goes on\n  - Nested\n* Two\n\nA paragraph\nover two lines.\n\n### Small";
        assert_eq!(
            blocks(md),
            vec![
                Block::Heading { text: "Menus".into(), level: 2 },
                Block::Bullet { text: "One that goes on".into(), indent: 0 },
                Block::Bullet { text: "Nested".into(), indent: 1 },
                Block::Bullet { text: "Two".into(), indent: 0 },
                Block::Paragraph("A paragraph over two lines.".into()),
                Block::Heading { text: "Small".into(), level: 3 },
            ]
        );
    }

    #[test]
    fn a_line_splits_into_styled_pieces() {
        let text = |t: &str, bold, italic| Span::Text { text: t.into(), bold, italic };
        assert_eq!(spans("**Bold.** Then *soft* and `code`."), vec![text("Bold.", true, false), text(" Then ", false, false), text("soft", false, true), text(" and ", false, false), Span::Code("code".into()), text(".", false, false)]);
        assert_eq!(
            spans("See [the site](https://example.com/a) or https://example.com/b."),
            vec![
                text("See ", false, false),
                Span::Link { text: "the site".into(), url: "https://example.com/a".into() },
                text(" or ", false, false),
                Span::Link { text: "https://example.com/b".into(), url: "https://example.com/b".into() },
                text(".", false, false),
            ]
        );
        // Marks with no partner, and marks that aren't marks, stay as they are.
        assert_eq!(spans("2 * 3 = 6, a_b_c, **open"), vec![text("2 * 3 = 6, a_b_c, **open", false, false)]);
        assert_eq!(spans("\\*not soft\\*"), vec![text("*not soft*", false, false)]);
        assert_eq!(spans("Dhivehi ދިވެހި **ބޯ**"), vec![text("Dhivehi ދިވެހި ", false, false), text("ބޯ", true, false)]);
    }

    #[test]
    fn only_web_links_open() {
        let text = |t: &str| Span::Text { text: t.into(), bold: false, italic: false };
        assert_eq!(spans("[run](file:///bin/sh)"), vec![text("run")]);
        assert_eq!(spans("[x](javascript:alert(1))").first(), Some(&text("x")));
        assert_eq!(spans("[plain](http://example.com)"), vec![text("plain")]);
    }
}
