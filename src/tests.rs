//! End-to-end tests of the core table engine (no UI).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use crate::doc::{Document, LoadOpts, Quoting, Snap};
use crate::jobs::{self, SavePlan};
use crate::query::Query;
use crate::table::TableRead;

fn tmp(name: &str, content: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ficsv-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, content).unwrap();
    p
}

fn open(p: &PathBuf) -> Document {
    let mut d = Document::open(p, LoadOpts::default(), &egui::Context::default()).unwrap();
    let t = Instant::now();
    while !d.ready() {
        assert!(t.elapsed() < Duration::from_secs(60), "indexing timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
    d.measure_if_needed(&|t: &str| t.chars().count() as f32 * 7.0, 300.0);
    d
}

fn save_to_string(d: &Document, target: &PathBuf) -> String {
    let plan = SavePlan {
        opts: d.save_opts.clone(),
        raw_ok: d.cols_identity() && !d.src.transcoded && d.save_opts.delimiter == d.src.delimiter && d.save_opts.encoding == d.src.encoding,
        cols_identity: d.cols_identity(),
        subset: None,
    };
    let tmp = jobs::save(&d.snap(), &plan, target, &AtomicBool::new(false)).unwrap();
    let bytes = std::fs::read(&tmp).unwrap();
    std::fs::remove_file(tmp).unwrap();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn rows(s: &Snap) -> Vec<Vec<String>> {
    (0..s.nrows()).map(|r| (0..s.ncols()).map(|c| s.cell(r, c)).collect()).collect()
}

const CSV: &str = "name,age,note\r\nalice,30,\"likes \"\"tea\"\"\"\r\nbob,25,\"multi\r\nline\"\r\ncarol,41,plain\r\n";

#[test]
fn parse_quotes_newlines_crlf() {
    let p = tmp("a.csv", CSV.as_bytes());
    let d = open(&p);
    assert_eq!(d.nrows(), 3);
    assert_eq!(d.ncols(), 3);
    assert_eq!(d.cell(0, 2), "likes \"tea\"");
    assert_eq!(d.cell(1, 2), "multi\r\nline");
    assert_eq!(d.snap().column_name(1), "age");
    assert_eq!(d.src.line_ending.label(), "CRLF");
}

#[test]
fn unedited_save_is_byte_identical() {
    let p = tmp("b.csv", CSV.as_bytes());
    let d = open(&p);
    assert_eq!(save_to_string(&d, &p), CSV);
}

#[test]
fn edit_insert_remove_undo_and_save() {
    let p = tmp("c.csv", CSV.as_bytes());
    let mut d = open(&p);
    d.set_cells(vec![(0, 1, "31".into())]);
    d.insert_rows(1, 1);
    d.set_cells(vec![(1, 0, "new, row".into())]);
    d.insert_cols(1, 1);
    d.set_cells_t(vec![(0, 1, "extra".into())]);
    let r = rows(&d.snap());
    assert_eq!(r[0], vec!["alice", "", "31", "likes \"tea\""]);
    assert_eq!(r[1], vec!["new, row", "", "", ""]);
    let out = save_to_string(&d, &p);
    assert_eq!(
        out,
        "name,extra,age,note\r\nalice,,31,\"likes \"\"tea\"\"\"\r\n\"new, row\",,,\r\nbob,,25,\"multi\r\nline\"\r\ncarol,,41,plain\r\n"
    );
    // Undo everything
    while d.undo() {}
    assert_eq!(rows(&d.snap())[0], vec!["alice", "30", "likes \"tea\""]);
    assert_eq!(d.nrows(), 3);
    assert!(d.redo());
    assert_eq!(d.cell(0, 1), "31");
}

#[test]
fn remove_move_duplicate() {
    let p = tmp("d.csv", b"h\n1\n2\n3\n4\n");
    let mut d = open(&p);
    d.remove_rows(&HashSet::from([1]));
    assert_eq!(rows(&d.snap()).concat(), vec!["1", "3", "4"]);
    d.move_rows(2..3, 0);
    assert_eq!(rows(&d.snap()).concat(), vec!["4", "1", "3"]);
    d.duplicate_rows(0..1, 2);
    assert_eq!(rows(&d.snap()).concat(), vec!["4", "4", "4", "1", "3"]);
    d.set_cells(vec![(1, 0, "x".into())]);
    assert_eq!(d.cell(0, 0), "4", "copies must be independent");
}

#[test]
fn sort_filter_dedupe() {
    let p = tmp("e.csv", b"k,v\nb,10\na,9\nc,100\na,9\n,5\n");
    let d = open(&p);
    let s = d.snap();
    let c = AtomicBool::new(false);
    let order = jobs::sort_rows(&s, 1, true, &c);
    let vals: Vec<String> = order[1..].iter().map(|&id| s.value(id, 1)).collect();
    assert_eq!(vals, vec!["5", "9", "9", "10", "100"], "numeric sort");
    let order = jobs::sort_rows(&s, 0, true, &c);
    let keys: Vec<String> = order[1..].iter().map(|&id| s.value(id, 0)).collect();
    assert_eq!(keys, vec!["a", "a", "b", "c", ""], "text sort, empties last");
    let q = Query::parse(">=10").unwrap();
    let vis = jobs::compute_visible(&s, &[(q, Some(1))], &Default::default(), &c).unwrap();
    assert_eq!(vis, vec![0, 2]);
    assert_eq!(jobs::duplicate_rows(&s, &[], &c), vec![3]);
    assert_eq!(jobs::duplicate_rows(&s, &[0], &c), vec![3]);
}

#[test]
fn encodings_and_delimiters() {
    let p = tmp("f.tsv", b"a\tb\n1\t2\n");
    assert_eq!(open(&p).src.delimiter, b'\t');
    let p = tmp("g.csv", b"a;b;c\n1;2;3\n4;5;6\n");
    assert_eq!(open(&p).src.delimiter, b';');
    // Windows-1252 é
    let p = tmp("h.csv", b"name\ncaf\xe9\n");
    let d = open(&p);
    assert_eq!(d.cell(0, 0), "café");
    let saved = std::fs::read(&p).unwrap();
    assert_eq!(saved, b"name\ncaf\xe9\n");
    let _ = save_to_string(&d, &p);
}

#[test]
fn utf16_roundtrip() {
    let text = "a,b\nü,ß\n";
    let mut bytes = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    let p = tmp("u16.csv", &bytes);
    let mut d = open(&p);
    assert_eq!(d.cell(0, 1), "ß");
    d.set_cells(vec![(0, 0, "Ü".into())]);
    let plan = SavePlan { opts: d.save_opts.clone(), raw_ok: false, cols_identity: true, subset: None };
    assert_eq!(d.save_opts.quoting, Quoting::AsNeeded);
    let tmpf = jobs::save(&d.snap(), &plan, &p, &AtomicBool::new(false)).unwrap();
    let out = std::fs::read(&tmpf).unwrap();
    std::fs::remove_file(tmpf).unwrap();
    assert_eq!(&out[..2], &[0xFF, 0xFE]);
    let decoded: Vec<u16> = out[2..].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    assert_eq!(String::from_utf16(&decoded).unwrap(), "a,b\nÜ,ß\n");
}

#[test]
#[ignore]
fn perf_big_file() {
    // cargo test --release perf_big_file -- --ignored --nocapture
    let p = std::env::temp_dir().join("ficsv-perf.csv");
    if !p.exists() {
        use std::io::Write;
        let mut w = std::io::BufWriter::new(std::fs::File::create(&p).unwrap());
        writeln!(w, "id,name,city,amount,note").unwrap();
        for i in 0..5_000_000u64 {
            writeln!(w, "{i},user{},city{},{}.{:02},\"note, with comma {}\"", i % 9973, i % 101, i % 100000, i % 100, i % 7).unwrap();
        }
    }
    let size = std::fs::metadata(&p).unwrap().len();
    let t = Instant::now();
    let d = open(&p);
    println!("indexed {} rows ({:.0} MB) in {:?}", d.nrows(), size as f64 / 1e6, t.elapsed());
    let s = d.snap();
    let c = AtomicBool::new(false);
    let t = Instant::now();
    let q = Query::parse("city42").unwrap();
    let v = jobs::compute_visible(&s, &[(q, Some(2))], &Default::default(), &c).unwrap();
    println!("filter -> {} rows in {:?}", v.len(), t.elapsed());
    let t = Instant::now();
    let o = jobs::sort_rows(&s, 3, false, &c);
    println!("numeric sort of {} rows in {:?}", o.len(), t.elapsed());
    let t = Instant::now();
    let _ = save_to_string(&d, &std::env::temp_dir().join("ficsv-perf-out.csv"));
    println!("save (raw copy) in {:?}", t.elapsed());
}

#[test]
fn autofit_fits_rtl_text() {
    // Real fonts (Faruma for Thaana, Arial for Arabic/Hebrew) and real text measurement.
    let ctx = egui::Context::default();
    crate::rtl::install_fonts(&ctx, "");
    ctx.begin_pass(egui::RawInput::default());
    let font = egui::FontId::proportional(13.0);
    let measure = |t: &str| -> f32 {
        let shown = crate::rtl::visual(t).into_owned();
        ctx.fonts_mut(|f| f.layout_no_wrap(shown, font.clone(), egui::Color32::WHITE).size().x)
    };
    let long_dv = "ދިވެހިރާއްޖޭގެ ޖުމްހޫރިއްޔާ - ރާއްޖޭގެ ވެރިރަށް މާލެ";
    let long_ar = "جمهورية مصر العربية - القاهرة عاصمة البلاد";
    let long_he = "מדינת ישראל - ירושלים היא הבירה";
    let csv = format!("dv,ar,he\nx,y,z\n{long_dv},{long_ar},{long_he}\n");
    let p = tmp("rtl-fit.csv", csv.as_bytes());
    let mut d = open(&p);
    for (c, text) in [(0, long_dv), (1, long_ar), (2, long_he)] {
        let need = measure(text);
        assert!(need > 150.0, "{text}: measured {need}px — glyphs missing?");
        d.autofit_col(c, &measure, 3000.0);
        let w = d.width_of(c);
        assert!(w >= need + 20.0, "column {c} is {w}px but text needs {need}px");
    }
    let _ = ctx.end_pass();
}

/// Drive the real grid widget headlessly with synthetic pointer events.
fn grid_frame(ctx: &egui::Context, d: &mut Document, s: &crate::settings::Settings, t: f64, events: Vec<egui::Event>) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 700.0))),
        time: Some(t),
        events,
        ..Default::default()
    };
    let _ = ctx.run_ui(input, |ui| {
        egui::CentralPanel::no_frame().show(ui, |ui| {
            crate::grid::show(ui, d, s, None);
        });
    });
}

fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
}

#[test]
fn double_click_border_autofits_rtl_column() {
    let long = "ދިވެހިރާއްޖޭގެ ޖުމްހޫރިއްޔާ ".repeat(8);
    let p = tmp("dbl.csv", format!("name,b\n{long},x\n").as_bytes());
    let mut d = open(&p);
    d.widths_measured = false; // let the grid size columns with real fonts
    let s = crate::settings::Settings::default();
    let ctx = egui::Context::default();
    crate::rtl::install_fonts(&ctx, "");
    let mut t = 0.0;
    let mut frame = |d: &mut Document, ev: Vec<egui::Event>| {
        t += 0.05;
        grid_frame(&ctx, d, &s, t, ev);
    };
    frame(&mut d, vec![]);
    frame(&mut d, vec![]);
    let before = d.width_of(0);
    // Border of column A: body starts after the row-label gutter.
    let rn_w = 16.0 + 1.0 * (s.font_size * 0.6);
    let border = egui::pos2(rn_w + before, 10.0);
    frame(&mut d, vec![egui::Event::PointerMoved(border)]);
    frame(&mut d, vec![press(border, true)]);
    frame(&mut d, vec![press(border, false)]);
    frame(&mut d, vec![press(border, true)]);
    frame(&mut d, vec![press(border, false)]);
    frame(&mut d, vec![]);
    let after = d.width_of(0);
    assert!(after > before + 50.0, "double-click should widen the column: before {before}, after {after}");

    // Real double-click: the button stays held for a few frames after the second press.
    let id = d.cols[0];
    d.widths.insert(id, 120.0);
    frame(&mut d, vec![]);
    let border = egui::pos2(rn_w + 120.0, 10.0);
    frame(&mut d, vec![egui::Event::PointerMoved(border)]);
    frame(&mut d, vec![press(border, true)]);
    frame(&mut d, vec![press(border, false)]);
    frame(&mut d, vec![press(border, true)]);
    for _ in 0..5 {
        frame(&mut d, vec![]); // still holding the button
    }
    frame(&mut d, vec![press(border, false)]);
    frame(&mut d, vec![]);
    assert!(d.width_of(0) > 400.0, "held double-click should auto-fit, got {}", d.width_of(0));

    // Trackpad tap-to-click: both taps can arrive in the same frame.
    let id = d.cols[0];
    d.widths.insert(id, 120.0);
    frame(&mut d, vec![]);
    let border = egui::pos2(rn_w + 120.0, 10.0);
    frame(&mut d, vec![egui::Event::PointerMoved(border)]);
    frame(&mut d, vec![press(border, true), press(border, false), press(border, true), press(border, false)]);
    frame(&mut d, vec![]);
    assert!(d.width_of(0) > 400.0, "double-tap in one frame should auto-fit, got {}", d.width_of(0));
}

#[test]
fn horizontal_swipe_does_not_move_rows() {
    let body: String = (0..500).map(|i| format!("{i},{}\n", "x".repeat(40))).collect();
    let p = tmp("swipe.csv", format!("a,b\n{body}").as_bytes());
    let mut d = open(&p);
    for c in 0..d.ncols() {
        let id = d.cols[c];
        d.widths.insert(id, 900.0);
    }
    let s = crate::settings::Settings::default();
    let ctx = egui::Context::default();
    let mid = egui::pos2(600.0, 300.0);
    grid_frame(&ctx, &mut d, &s, 0.0, vec![egui::Event::PointerMoved(mid)]);
    d.grid.top = 100;
    d.grid.scroll_x = 400.0;
    for k in 0..10 {
        // Mostly-horizontal trackpad swipe to the left with a little vertical jitter.
        let ev = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(30.0, 4.0), modifiers: Default::default(), phase: egui::TouchPhase::Move };
        grid_frame(&ctx, &mut d, &s, 0.1 + k as f64 * 0.016, vec![ev]);
    }
    assert_eq!(d.grid.top, 100, "rows must not drift during a horizontal swipe");
    assert!(d.grid.scroll_x < 400.0, "should have scrolled left");
}

/// Real-file check: FICSV_SAMPLE=/path/file.csv cargo test sample_file -- --ignored --nocapture
#[test]
#[ignore]
fn sample_file() {
    let Ok(path) = std::env::var("FICSV_SAMPLE") else { return };
    let mut d = open(&PathBuf::from(path));
    println!("rows {} cols {} delimiter {:?} encoding {}", d.nrows(), d.ncols(), d.src.delimiter as char, d.src.encoding.name());
    let s = crate::settings::Settings::default();
    let ctx = egui::Context::default();
    println!("font warning: {:?}", crate::rtl::install_fonts(&ctx, ""));
    // Characters no installed font can draw (would show as boxes).
    ctx.begin_pass(egui::RawInput::default());
    let snap = d.snap();
    let mut missing = std::collections::BTreeMap::new();
    for r in 0..d.nrows().min(2000) {
        for v in snap.row_values(snap.row_id(r + 1)) {
            for ch in v.chars() {
                if !ch.is_control() && !ctx.fonts_mut(|f| f.has_glyph(&egui::FontId::proportional(13.0), ch)) {
                    *missing.entry(ch).or_insert(0) += 1;
                }
            }
        }
    }
    let _ = ctx.end_pass();
    println!("chars without a glyph: {:?}", missing.iter().map(|(c, n)| format!("U+{:04X} {c:?} x{n}", *c as u32)).collect::<Vec<_>>());
    d.widths_measured = false;
    let mut t = 0.0;
    let mut frame = |d: &mut Document, ev: Vec<egui::Event>| {
        t += 0.05;
        grid_frame(&ctx, d, &s, t, ev);
    };
    frame(&mut d, vec![]);
    frame(&mut d, vec![]);
    let digits = ((d.nrows().max(1) as f64 + 1.0).log10().floor() as usize) + 1;
    let rn_w = 16.0 + digits as f32 * (s.font_size * 0.6);
    for c in 0..d.ncols() {
        let id = d.cols[c];
        d.widths.insert(id, 60.0);
    }
    for (c, two_in_one_frame) in [(1usize, false), (2, true), (3, false)] {
        frame(&mut d, vec![]);
        let left: f32 = (0..c).map(|k| d.width_of(k)).sum();
        let border = egui::pos2(rn_w + left + d.width_of(c), 10.0);
        let before = d.width_of(c);
        frame(&mut d, vec![egui::Event::PointerMoved(border)]);
        if two_in_one_frame {
            frame(&mut d, vec![press(border, true), press(border, false), press(border, true), press(border, false)]);
        } else {
            frame(&mut d, vec![press(border, true)]);
            frame(&mut d, vec![press(border, false)]);
            frame(&mut d, vec![press(border, true)]);
            frame(&mut d, vec![press(border, false)]);
        }
        frame(&mut d, vec![]);
        println!("double-click col {c} ({}): {before} -> {}", snap.column_name(c), d.width_of(c));
        assert!(d.width_of(c) > before, "column {c} did not auto-fit");
    }
}

#[test]
fn double_click_left_edge_of_rtl_column_fits_it() {
    // An RTL column's text is right-aligned, so its overflow is on the left: double-clicking its
    // left edge (the previous column's right border) must fit the RTL column too.
    let long = "ދިވެހިރާއްޖޭގެ ޖުމްހޫރިއްޔާ ".repeat(6);
    let p = tmp("rtl-left.csv", format!("id,title\n1,{long}\n2,{long}\n").as_bytes());
    let mut d = open(&p);
    let s = crate::settings::Settings::default();
    let ctx = egui::Context::default();
    crate::rtl::install_fonts(&ctx, "");
    for c in 0..d.ncols() {
        let id = d.cols[c];
        d.widths.insert(id, 100.0);
    }
    let mut t = 0.0;
    let mut frame = |d: &mut Document, ev: Vec<egui::Event>| {
        t += 0.05;
        grid_frame(&ctx, d, &s, t, ev);
    };
    frame(&mut d, vec![]);
    let rn_w = 16.0 + 1.0 * (s.font_size * 0.6);
    let border = egui::pos2(rn_w + 100.0, 10.0); // between "id" and the Dhivehi "title"
    frame(&mut d, vec![egui::Event::PointerMoved(border)]);
    frame(&mut d, vec![press(border, true)]);
    frame(&mut d, vec![press(border, false)]);
    frame(&mut d, vec![press(border, true)]);
    frame(&mut d, vec![]);
    frame(&mut d, vec![press(border, false)]);
    frame(&mut d, vec![]);
    assert!(d.width_of(1) > 400.0, "RTL column should auto-fit from its left edge, got {}", d.width_of(1));
    assert!(d.width_of(0) < 100.0, "the LTR id column fits its short content, got {}", d.width_of(0));
}

/// Runs `f` once per simulated 60 fps frame.
#[cfg(test)]
fn motion_frames(ctx: &egui::Context, t0: f64, n: usize, mut f: impl FnMut(&egui::Context)) -> f64 {
    let mut time = t0;
    for _ in 0..n {
        time += 1.0 / 60.0;
        let input = egui::RawInput { time: Some(time), predicted_dt: 1.0 / 60.0, ..Default::default() };
        let _ = ctx.run_ui(input, |ui| f(ui.ctx()));
    }
    time
}

#[test]
fn motion_glide_follows_then_settles_and_snaps_far_jumps() {
    use crate::ui_kit::motion;
    let ctx = egui::Context::default();
    let id = egui::Id::new("g");
    let mut v = 0.0;
    let t = motion_frames(&ctx, 0.0, 3, |c| v = motion::glide(c, id, 0.0, 500.0));
    assert_eq!(v, 0.0);
    let t = motion_frames(&ctx, t, 1, |c| v = motion::glide(c, id, 100.0, 500.0));
    assert!(v > 5.0 && v < 60.0, "first frame should move part of the way, got {v}");
    let t = motion_frames(&ctx, t, 30, |c| v = motion::glide(c, id, 100.0, 500.0));
    assert_eq!(v, 100.0, "settles exactly on the target within half a second");
    motion_frames(&ctx, t, 1, |c| v = motion::glide(c, id, 5000.0, 500.0));
    assert_eq!(v, 5000.0, "jumps beyond the snap distance are not animated");
}

#[test]
fn motion_appear_restarts_after_being_hidden_and_respects_animations_off() {
    use crate::ui_kit::motion;
    let ctx = egui::Context::default();
    let id = egui::Id::new("a");
    let mut v = 0.0;
    let t = motion_frames(&ctx, 0.0, 1, |c| v = motion::appear(c, id, 0.25));
    assert_eq!(v, 0.0);
    let t = motion_frames(&ctx, t, 30, |c| v = motion::appear(c, id, 0.25));
    assert_eq!(v, 1.0);
    let t = motion_frames(&ctx, t, 3, |_| {}); // hidden for a few frames
    let t = motion_frames(&ctx, t, 1, |c| v = motion::appear(c, id, 0.25));
    assert_eq!(v, 0.0, "re-showing starts the entrance again");
    ctx.all_styles_mut(|s| s.animation_time = 0.0);
    motion_frames(&ctx, t, 1, |c| v = motion::appear(c, id, 0.25));
    assert_eq!(v, 1.0);
    let mut g = 0.0;
    motion_frames(&ctx, t, 1, |c| g = motion::glide(c, egui::Id::new("off"), 1.0, 500.0));
    motion_frames(&ctx, t, 1, |c| g = motion::glide(c, egui::Id::new("off"), 90.0, 500.0));
    assert_eq!(g, 90.0);
}


// ---------------------------------------------------------------------------
// The whole app, driven headlessly: real `App::ui`, real pointer events.
// ---------------------------------------------------------------------------

/// Runs the real app without a window. Widgets are found the way a user finds them:
/// by the text painted on screen.
struct Gui {
    ctx: egui::Context,
    app: crate::app::App,
    frame: eframe::Frame,
    size: egui::Vec2,
    t: f64,
    out: Option<egui::FullOutput>,
    /// The window's close button was pressed: the next frame is told so.
    closing: bool,
    /// What the app has asked of its window, oldest first.
    window_commands: Vec<egui::ViewportCommand>,
}

impl Gui {
    fn new(size: [f32; 2], recent: &[&str], files: &[PathBuf]) -> Self {
        let ctx = egui::Context::default();
        let mut settings = crate::settings::Settings::default();
        settings.check_updates = false;
        settings.recent = recent.iter().map(|r| r.to_string()).collect();
        let app = crate::app::App::for_test(&ctx, settings, files);
        let mut gui = Gui { ctx, app, frame: eframe::Frame::_new_kittest(), size: size.into(), t: 0.0, out: None, closing: false, window_commands: Vec::new() };
        gui.settle();
        gui
    }

    fn step(&mut self, events: Vec<egui::Event>) {
        use eframe::App as _;
        self.t += 1.0 / 60.0;
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            time: Some(self.t),
            events,
            ..Default::default()
        };
        if std::mem::take(&mut self.closing) {
            input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
        }
        let (app, frame) = (&mut self.app, &mut self.frame);
        let out = self.ctx.run_ui(input, |ui| {
            app.logic(ui.ctx(), frame);
            app.ui(ui, frame);
        });
        if let Some(window) = out.viewport_output.get(&egui::ViewportId::ROOT) {
            self.window_commands.extend(window.commands.iter().cloned());
        }
        self.out = Some(out);
    }

    /// Has the app asked for its window to close (and not taken it back since)?
    fn asked_to_close(&self) -> bool {
        let last = |want: &egui::ViewportCommand| self.window_commands.iter().rposition(|c| c == want);
        match (last(&egui::ViewportCommand::Close), last(&egui::ViewportCommand::CancelClose)) {
            (Some(close), Some(cancel)) => close > cancel,
            (close, _) => close.is_some(),
        }
    }

    /// Let animations finish (a third of a second).
    fn settle(&mut self) {
        for _ in 0..24 {
            self.step(vec![]);
        }
    }

    /// Where `text` is painted, in screen coordinates, top to bottom.
    fn texts(&self, text: &str) -> Vec<egui::Rect> {
        fn walk(s: &egui::Shape, clip: egui::Rect, text: &str, out: &mut Vec<egui::Rect>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, clip, text, out)),
                egui::Shape::Text(t) if t.galley.text() == text => {
                    let r = egui::Rect::from_min_size(t.pos, t.galley.size());
                    if clip.intersects(r) {
                        out.push(r);
                    }
                }
                _ => {}
            }
        }
        let mut found = Vec::new();
        for cs in &self.out.as_ref().expect("no frame yet").shapes {
            walk(&cs.shape, cs.clip_rect, text, &mut found);
        }
        found.sort_by(|a, b| a.top().total_cmp(&b.top()));
        found
    }

    fn find(&self, text: &str) -> egui::Rect {
        *self.texts(text).first().unwrap_or_else(|| panic!("{text:?} is not on screen"))
    }

    fn shows(&self, text: &str) -> bool {
        !self.texts(text).is_empty()
    }

    fn hover(&mut self, pos: egui::Pos2) {
        self.step(vec![egui::Event::PointerMoved(pos)]);
        self.settle();
    }

    fn click(&mut self, pos: egui::Pos2) {
        self.step(vec![egui::Event::PointerMoved(pos)]);
        self.step(vec![]);
        self.step(vec![press(pos, true)]);
        self.step(vec![press(pos, false)]);
        self.settle();
    }

    fn click_text(&mut self, text: &str) {
        let r = self.find(text);
        self.click(r.center());
    }

    fn key(&mut self, key: egui::Key) {
        let ev = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        self.step(vec![ev(true)]);
        self.step(vec![ev(false)]);
        self.settle();
    }

    /// Menus and other popups now open: the rectangles of the floating layers.
    fn popups(&self) -> Vec<egui::Rect> {
        self.ctx.memory(|m| {
            let other = [egui::Id::new("toast"), egui::Id::new("update-card")];
            m.layer_ids()
                .filter(|l| l.order == egui::Order::Foreground && m.areas().is_visible(l) && !other.contains(&l.id))
                .filter_map(|l| m.area_rect(l.id))
                .collect()
        })
    }

    fn screen(&self) -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)
    }
}

const RECENT: [&str; 3] = ["/data/reports/q1-sales.csv", "/data/reports/q2-sales.csv", "/tmp/scratch.tsv"];

/// The reported bug: clicking File did nothing (from the second click on), because the
/// menu was taller than the window, was pushed up over its own title and the cursor,
/// and the click that opened it also closed it.
#[test]
fn file_menu_opens_on_every_click() {
    let mut g = Gui::new([1280.0, 800.0], &RECENT, &[]);
    for round in 0..4 {
        g.click_text("File");
        assert!(g.shows("Open Recent"), "click {round}: the File menu should be open");
        assert_eq!(g.popups().len(), 1, "click {round}: one menu open");
        g.key(egui::Key::Escape);
        assert!(g.popups().is_empty(), "Esc closes the menu");
    }
    // Clicking the title again closes it, and it opens again after that.
    g.click_text("File");
    assert!(g.shows("Open Recent"));
    g.click_text("File");
    assert!(g.popups().is_empty(), "a second click on the title closes the menu");
    g.click_text("File");
    assert!(g.shows("Open Recent"));
}

/// No menu may cover the menu bar or leave the window, at any window size, and every
/// one of them opens on every click.
#[test]
fn menus_open_below_the_bar_and_fit_the_window() {
    for size in [[1280.0, 800.0], [900.0, 520.0], [1100.0, 320.0]] {
        let mut g = Gui::new(size, &RECENT, &[]);
        for &name in crate::commands::MENUS {
            let title = g.find(name);
            for round in 0..2 {
                g.click(title.center());
                let popups = g.popups();
                assert_eq!(popups.len(), 1, "{name} at {size:?}, click {round}: should be open");
                let menu = popups[0];
                assert!(menu.top() >= title.bottom(), "{name} at {size:?}: menu {menu:?} covers its title {title:?}");
                assert!(g.screen().contains_rect(menu), "{name} at {size:?}: menu {menu:?} leaves the window");
                assert!(!menu.contains(title.center()), "{name}: the menu must not sit under the cursor");
                g.key(egui::Key::Escape);
                assert!(g.popups().is_empty());
            }
        }
    }
}

#[test]
fn hovering_another_title_switches_menus() {
    let mut g = Gui::new([1280.0, 800.0], &RECENT, &[]);
    g.click_text("File");
    assert!(g.shows("Open Recent"));
    let edit = g.find("Edit").center();
    g.hover(edit);
    assert!(g.shows("Undo") && !g.shows("Open Recent"), "hovering Edit switches to it");
    let view = g.find("View").center();
    g.hover(view);
    assert!(g.shows("Command Launcher") && !g.shows("Undo"), "hovering View switches to it");
    // Moving down into the open menu keeps it open.
    let item = g.find("Command Launcher").center();
    g.hover(item);
    assert!(g.shows("Command Launcher"));
}

#[test]
fn menu_commands_run_and_show_their_state() {
    use crate::commands::Cmd;
    let mut g = Gui::new([1280.0, 800.0], &RECENT, &[]);
    assert_eq!(g.app.checked(Cmd::ToggleSidebar), Some(false));
    g.click_text("View");
    g.click_text("Sidebar");
    assert_eq!(g.app.checked(Cmd::ToggleSidebar), Some(true), "View ▸ Sidebar turns the sidebar on");
    assert!(g.popups().is_empty(), "choosing a row closes the menu");
    // Submenus open on hover; their rows run too.
    g.click_text("View");
    let theme = g.find("Theme").center();
    g.hover(theme);
    assert!(g.shows("Solarized Light"), "the Theme submenu opens on hover");
    assert_eq!(g.popups().len(), 2);
    g.click_text("Solarized Light");
    assert_eq!(g.app.checked(Cmd::ThemeSolLight), Some(true));
    assert!(g.popups().is_empty());
}

#[test]
fn open_recent_lists_files_and_opens_them() {
    let body = "a,b\n1,2\n";
    let p = tmp("recent-menu.csv", body.as_bytes());
    let path = p.to_string_lossy().into_owned();
    let mut g = Gui::new([1280.0, 800.0], &[&path, "/data/reports/q1-sales.csv"], &[]);
    g.click_text("File");
    let recent = g.find("Open Recent").center();
    g.hover(recent);
    assert!(g.shows("recent-menu.csv") && g.shows("q1-sales.csv"), "recent files are listed by name");
    assert!(g.shows("/data/reports"), "with their folder beside them");
    g.click_text("recent-menu.csv");
    assert!(g.popups().is_empty());
    assert_eq!(g.app.open_titles(), vec!["recent-menu.csv".to_string()]);
    // Clear Recent Files empties the list.
    g.click_text("File");
    let recent = g.find("Open Recent").center();
    g.hover(recent);
    g.click_text("Clear Recent Files");
    g.click_text("File");
    let recent = g.find("Open Recent").center();
    g.hover(recent);
    assert!(g.shows("No Recent Files"));
}

/// File ▸ New Window asks for another window and leaves this one as it was.
#[test]
fn new_window_is_in_the_file_menu() {
    let opened = || crate::window::OPENED.with(|o| o.borrow().len());
    let before = opened();
    let p = tmp("new-window.csv", b"a,b\n1,2\n");
    let mut g = Gui::new([1280.0, 800.0], &RECENT, &[p]);
    g.click_text("File");
    g.click_text("New Window");
    assert_eq!(opened(), before + 1, "one more window was asked for");
    assert!(g.popups().is_empty());
    assert_eq!(g.app.open_titles(), vec!["new-window.csv".to_string()], "this window keeps its file");
}

/// A window too short for a menu: arrows appear, resting the pointer on one scrolls,
/// and the last row can be reached and chosen.
#[test]
fn a_menu_taller_than_the_window_scrolls_with_arrows() {
    let mut g = Gui::new([1100.0, 320.0], &RECENT, &[]);
    g.click_text("File");
    let menu = g.popups()[0];
    assert!(g.shows("New File") && !g.shows("Exit"), "the top of the menu shows first");
    let down = egui::pos2(menu.center().x, menu.bottom() - 14.0);
    for _ in 0..12 {
        g.hover(down);
    }
    assert!(g.shows("Exit") && !g.shows("New File"), "resting on the bottom arrow scrolls to the end");
    assert_eq!(g.popups()[0], menu, "the menu stays where it is while it scrolls");
    let up = egui::pos2(menu.center().x, menu.top() + 14.0);
    for _ in 0..12 {
        g.hover(up);
    }
    assert!(g.shows("New File"), "and the top arrow scrolls back");
    // Clicking an arrow doesn't dismiss the menu.
    g.click(down);
    assert_eq!(g.popups().len(), 1);
    // A submenu near the bottom still opens fully inside the window.
    for _ in 0..12 {
        g.hover(down);
    }
    let more = g.find("Close More").center();
    g.hover(more);
    assert!(g.shows("Close All Files"));
    for r in g.popups() {
        assert!(g.screen().contains_rect(r), "{r:?} leaves the window");
    }
}

#[test]
fn right_click_menu_on_the_grid() {
    let p = tmp("ctx-menu.csv", b"a,b\n1,2\n3,4\n");
    let mut g = Gui::new([1280.0, 800.0], &[], &[p]);
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(5));
        g.step(vec![]);
    }
    let cell = egui::pos2(300.0, 300.0);
    g.step(vec![egui::Event::PointerMoved(cell)]);
    let button = |pressed| egui::Event::PointerButton { pos: cell, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() };
    g.step(vec![button(true)]);
    g.step(vec![button(false)]);
    g.settle();
    assert!(g.shows("Copy Cell(s)") && g.shows("Insert Row(s) After"), "the right-click menu opens");
    assert!(g.screen().contains_rect(g.popups()[0]));
    g.key(egui::Key::Escape);
    assert!(g.popups().is_empty());
}


/// The exact failure behind "File won't open", rebuilt with a plain egui popup that is
/// allowed to be taller than the window (the menu bar's own menus no longer are): egui
/// pushes it up over its button and the cursor, where a first-row submenu used to open
/// in the frame of the click and take that click for one outside the menu, closing it.
/// Our submenu row only opens when the pointer is really on it.
#[test]
fn a_submenu_under_the_cursor_does_not_close_a_menu_as_it_opens() {
    let ctx = egui::Context::default();
    crate::rtl::install_fonts(&ctx, "");
    crate::ui_kit::apply_style(&ctx, crate::settings::Theme::Dark, 13.0, true);
    let mut t = 0.0;
    let mut frame = |events: Vec<egui::Event>| -> (egui::Rect, Option<egui::Rect>) {
        t += 1.0 / 60.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 300.0))),
            time: Some(t),
            events,
            ..Default::default()
        };
        let mut rects = (egui::Rect::NOTHING, None);
        let _ = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let button = ui.button("Things");
                let popup = egui::Popup::menu(&button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    crate::menus::submenu(ui, "More", false, |ui| {
                        let _ = crate::menus::item(ui, "Inner", "", None);
                    });
                    for i in 0..40 {
                        let _ = crate::menus::item(ui, &format!("Row {i}"), "", None);
                    }
                });
                rects = (button.rect, popup.map(|p| p.response.rect));
            });
        });
        rects
    };
    let (button, _) = frame(vec![]);
    let pos = button.center();
    let esc = |pressed| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
    let mut covered = false;
    for round in 0..3 {
        frame(vec![egui::Event::PointerMoved(pos)]);
        frame(vec![press(pos, true)]);
        frame(vec![press(pos, false)]);
        let mut popup = None;
        for _ in 0..20 {
            popup = frame(vec![]).1;
        }
        let popup = popup.unwrap_or_else(|| panic!("click {round}: the menu should stay open"));
        covered |= popup.contains(pos);
        frame(vec![esc(true)]);
        frame(vec![esc(false)]);
        for _ in 0..20 {
            frame(vec![]);
        }
        assert!(!egui::Popup::is_any_open(&ctx));
    }
    assert!(covered, "this test needs the popup to land on the cursor, as the old File menu did");
}

fn release() -> crate::updater::Release {
    crate::updater::Release { version: "9.9.9".into(), notes: Vec::new(), notes_url: "https://example.com/notes".into(), asset_url: "http://127.0.0.1:9/none.zip".into(), asset_size: 12_300_000 }
}

fn one_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ficsv-gui-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("people.csv");
    std::fs::write(&path, "name,city\nAda,London\n").unwrap();
    path
}

/// Nothing is downloaded or installed until it is asked for in the update window:
/// the card that announces an update only opens that window.
#[test]
fn an_update_is_only_installed_when_asked_for() {
    let mut gui = Gui::new([1100.0, 700.0], &[], &[]);
    gui.app.offer_update(release());
    gui.settle();
    assert!(gui.shows("FI CSV 9.9.9 is available"), "the card announces it");
    assert!(!gui.shows("Download & Install"));

    gui.click_text("View Update…");
    gui.settle();
    assert!(gui.shows("Download & Install") && gui.shows("Later"), "the window asks");
    assert!(gui.shows(&format!("You have {}. The download is 12.3 MB.", crate::updater::current_version())));
    assert_eq!(gui.app.update_state(), "available", "opening the window starts nothing");

    gui.click_text("Later");
    gui.settle();
    assert_eq!(gui.app.update_state(), "available");
    assert!(!gui.shows("FI CSV 9.9.9 is available"), "Later: no window and no card");

    // Check for Updates… brings the offer back, without checking again.
    let ctx = gui.ctx.clone();
    gui.app.run(&ctx, crate::commands::Cmd::CheckUpdates);
    gui.settle();
    assert!(gui.shows("Download & Install"));
    assert_eq!(gui.app.update_state(), "available");
    gui.key(egui::Key::Escape);
    assert!(!gui.shows("Download & Install"));
    assert!(gui.shows("View Update…"), "closed without choosing: the card is back");
}

#[test]
fn the_update_window_shows_progress_and_can_cancel() {
    let mut gui = Gui::new([1100.0, 700.0], &[], &[]);
    gui.app.offer_update(release());
    let (progress, done) = gui.app.fake_update();
    let ctx = gui.ctx.clone();
    gui.app.run(&ctx, crate::commands::Cmd::CheckUpdates);
    gui.settle();
    assert!(gui.shows("Updating to FI CSV 9.9.9"));
    assert!(gui.shows("0% · 0.0 of 12.3 MB"), "nothing downloaded yet");

    progress.add_bytes(4_182_000);
    gui.settle();
    assert!(gui.shows("34% · 4.2 of 12.3 MB"), "the figures follow the download");

    // The window can be put away; the card then carries the progress.
    gui.click_text("Continue in Background");
    gui.settle();
    assert_eq!(gui.popups().len(), 0, "the window is gone");
    assert!(gui.shows("Updating to FI CSV 9.9.9") && gui.shows("34% · 4.2 of 12.3 MB"), "the card shows the progress");
    assert_eq!(gui.app.update_state(), "downloading");
    gui.click_text("Details…");
    gui.settle();
    assert!(gui.shows("Cancel Update"));

    gui.click_text("Cancel Update");
    gui.settle();
    assert_eq!(progress.stage(), crate::updater::Stage::Cancelled, "the download was told to stop");
    assert!(gui.shows("Cancelling…"));
    assert_eq!(gui.app.update_state(), "downloading", "until the download has really stopped");
    done.send(Err(crate::updater::CANCELLED.to_string())).unwrap();
    gui.settle();
    assert_eq!(gui.app.update_state(), "available");
    assert!(gui.shows("Download & Install"), "back to the offer, with no error");
}

#[test]
fn an_update_being_installed_cannot_be_cancelled() {
    let mut gui = Gui::new([1100.0, 700.0], &[], &[]);
    gui.app.offer_update(release());
    let (progress, done) = gui.app.fake_update();
    let ctx = gui.ctx.clone();
    gui.app.run(&ctx, crate::commands::Cmd::CheckUpdates);
    progress.add_bytes(12_300_000);
    assert!(progress.begin_install());
    gui.settle();
    assert!(gui.shows("Installing…"));
    gui.click_text("Cancel Update");
    gui.settle();
    assert_eq!(progress.stage(), crate::updater::Stage::Installing, "an install under way is not interrupted");
    assert!(gui.shows("Installing…"));

    done.send(Err("can't replace the app: permission denied".into())).unwrap();
    gui.settle();
    assert_eq!(gui.app.update_state(), "failed");
    assert!(gui.shows("FI CSV 9.9.9 couldn't be installed") && gui.shows("can't replace the app: permission denied"));
    assert!(gui.shows("Try Again"));
    gui.click_text("Close");
    gui.settle();
    assert_eq!(gui.app.update_state(), "available", "it can be tried again later");
}

/// Installing does not restart the app: that is asked, and files with unsaved
/// changes are asked about before anything closes.
#[test]
fn hidden_window_cancels_close_before_drawing_unsaved_prompt() {
    use eframe::App as _;
    let mut gui = Gui::new([1100.0, 700.0], &[], &[one_file("hidden-close")]);
    gui.app.mark_unsaved();
    let mut input = egui::RawInput::default();
    let root = egui::ViewportId::ROOT;
    input.viewports.entry(root).or_default().events.push(egui::ViewportEvent::Close);
    let out = gui.ctx.run_ui(input, |ui| gui.app.logic(ui.ctx(), &mut gui.frame));
    assert!(out.viewport_output[&root].commands.contains(&egui::ViewportCommand::CancelClose));
    gui.settle();
    assert!(gui.shows("Save changes to “people.csv”?"));
}

#[test]
fn restarting_for_an_update_is_asked_and_unsaved_files_come_first() {
    let mut gui = Gui::new([1100.0, 700.0], &[], &[one_file("restart")]);
    gui.app.offer_update(release());
    let (_progress, done) = gui.app.fake_update();
    done.send(Ok(PathBuf::from("/Applications/FI CSV.app"))).unwrap();
    gui.settle();
    assert_eq!(gui.app.update_state(), "ready");
    assert!(gui.shows("FI CSV 9.9.9 is installed") && gui.shows("Restart…"), "installed in the background: a card says so");
    assert!(!gui.asked_to_close() && gui.app.restart_pending().is_none(), "and nothing restarts by itself");

    gui.app.mark_unsaved();
    gui.click_text("Restart…");
    gui.settle();
    assert!(gui.shows("Restart Now") && gui.shows("Later"), "the window asks");
    assert!(gui.shows("1 file has unsaved changes. You'll be asked what to do with them first."));
    assert!(!gui.asked_to_close());

    gui.click_text("Restart Now");
    gui.settle();
    assert!(gui.asked_to_close(), "restarting goes through the usual quit");
    assert_eq!(gui.app.restart_pending(), Some(std::path::Path::new("/Applications/FI CSV.app")));

    // The window system answers the request to close; the unsaved file stops it.
    gui.closing = true;
    gui.settle();
    assert!(!gui.asked_to_close(), "the quit is held back");
    assert!(gui.shows("Save changes to “people.csv”?"));
    gui.click_text("Cancel");
    gui.settle();
    assert!(gui.app.restart_pending().is_none(), "calling the quit off calls the restart off");
    assert_eq!(gui.app.update_state(), "ready", "the update stays installed, for a later restart");
    assert_eq!(gui.app.open_titles().len(), 1);

    // Asked again, and this time the changes are thrown away.
    gui.click_text("Restart…");
    gui.settle();
    gui.click_text("Restart Now");
    gui.closing = true;
    gui.settle();
    gui.click_text("Don't Save");
    gui.settle();
    assert!(gui.asked_to_close());
    assert!(gui.app.restart_pending().is_some(), "the new version starts when this one has quit");
}

#[test]
fn later_puts_off_a_restart() {
    let mut gui = Gui::new([1100.0, 700.0], &[], &[]);
    gui.app.offer_update(release());
    let (_progress, done) = gui.app.fake_update();
    let ctx = gui.ctx.clone();
    gui.app.run(&ctx, crate::commands::Cmd::CheckUpdates);
    gui.settle();
    done.send(Ok(PathBuf::from("/Applications/FI CSV.app"))).unwrap();
    gui.settle();
    assert!(gui.shows("Restart Now"), "the open window moves on to asking about the restart");
    gui.click_text("Later");
    gui.settle();
    assert!(!gui.asked_to_close() && gui.app.restart_pending().is_none());
    assert_eq!(gui.popups().len(), 0);
    assert!(!gui.shows("Restart…"), "and the card stays away");
    assert_eq!(gui.app.update_state(), "ready");
}

#[test]
fn download_status_reads_well() {
    use crate::app::download_status as status;
    assert_eq!(status(0, 12_300_000, 0.0), "0.0 of 12.3 MB");
    assert_eq!(status(4_200_000, 12_300_000, 1_800_000.0), "4.2 of 12.3 MB · 1.8 MB/s · about 5 s left");
    assert_eq!(status(1_000_000, 601_000_000, 1_000_000.0), "1.0 of 601.0 MB · 1.0 MB/s · about 10 min left");
    assert_eq!(status(12_299_000, 12_300_000, 2_000_000.0), "12.3 of 12.3 MB · 2.0 MB/s · a moment left");
    assert_eq!(status(12_300_000, 12_300_000, 2_000_000.0), "12.3 of 12.3 MB · 2.0 MB/s");
    assert_eq!(status(5_000_000, 0, 2_000_000.0), "5.0 MB · 2.0 MB/s", "size unknown");
    assert_eq!(status(20_000_000, 12_300_000, 0.0), "12.3 of 12.3 MB", "never more than the whole");
}

/// The first heading of this version's notes, as the window paints it.
fn first_note() -> &'static str {
    include_str!("../WHATSNEW.md").lines().find_map(|l| l.strip_prefix("## ")).expect("WHATSNEW.md starts with a heading")
}

fn whats_new_title() -> String {
    format!("What's new in FI CSV {}", crate::updater::current_version())
}

#[test]
fn whats_new_is_shown_once_after_an_update() {
    let mut gui = Gui::new([1100.0, 700.0], &[], &[]);
    assert!(!gui.shows(&whats_new_title()), "nothing to announce yet");

    gui.app.start_as(true, "0.0.1");
    gui.settle();
    assert!(gui.shows(&whats_new_title()), "the first run of a newer version says what's new");
    assert!(gui.shows(first_note()), "with this version's notes");
    assert!(gui.shows("•"), "as a list");
    assert_eq!(gui.app.last_version(), crate::updater::current_version(), "and remembers that it did");

    gui.click_text("Continue");
    assert!(!gui.shows(&whats_new_title()));
    gui.settle();
    assert!(!gui.shows(&whats_new_title()), "it doesn't come back");

    // The next launch of the same version: nothing.
    let seen = gui.app.last_version().to_string();
    gui.app.start_as(true, &seen);
    gui.settle();
    assert!(!gui.shows(&whats_new_title()));

    // Going back to an older version announces nothing either.
    gui.app.start_as(true, "999.0.0");
    gui.settle();
    assert!(!gui.shows(&whats_new_title()));
}

#[test]
fn someone_new_is_not_shown_whats_new() {
    let mut gui = Gui::new([1100.0, 700.0], &[], &[]);
    gui.app.start_as(false, "");
    gui.settle();
    assert!(!gui.shows(&whats_new_title()), "a first launch is not an update");
    assert_eq!(gui.app.last_version(), crate::updater::current_version(), "but the version is recorded for next time");
}

/// Opening a file at launch can put up a window of its own; what's new waits its turn.
#[test]
fn whats_new_waits_for_another_window_to_close() {
    let mut gui = Gui::new([1100.0, 700.0], &[], &[]);
    let ctx = gui.ctx.clone();
    gui.app.run(&ctx, crate::commands::Cmd::About);
    gui.app.start_as(true, "0.0.1");
    gui.settle();
    assert!(gui.shows("OK"), "the other window is up");
    assert!(!gui.shows(&whats_new_title()));
    gui.click_text("OK");
    gui.settle();
    assert!(gui.shows(&whats_new_title()), "then what's new takes its place");
    gui.key(egui::Key::Enter);
    assert!(!gui.shows(&whats_new_title()), "Return closes it");
}

#[test]
fn whats_new_is_in_the_help_menu() {
    let mut gui = Gui::new([1100.0, 700.0], &[], &[]);
    gui.click_text("Help");
    gui.click_text("What's New in FI CSV");
    gui.settle();
    assert!(gui.shows(&whats_new_title()));
    assert!(gui.shows(first_note()));
    assert!(gui.shows("Done") && !gui.shows("Continue"), "asked for, so there is nothing to continue to");
    gui.key(egui::Key::Escape);
    assert!(!gui.shows(&whats_new_title()));
}

#[test]
fn the_update_window_says_what_is_new() {
    use crate::whats_new::Notes;
    let mut gui = Gui::new([1100.0, 700.0], &[], &[]);
    let ctx = gui.ctx.clone();
    let mut rel = release();
    rel.notes = vec![
        Notes { version: "9.9.9".into(), markdown: "## Menus\n- **Grouped.** Related commands share a submenu.".into() },
        Notes { version: "9.9.8".into(), markdown: "- Faster saving.".into() },
    ];
    gui.app.offer_update(rel);
    gui.app.run(&ctx, crate::commands::Cmd::CheckUpdates);
    gui.settle();
    assert!(gui.shows("FI CSV 9.9.9 is available") && gui.shows("Download & Install"));
    assert!(gui.shows("Menus") && gui.shows("Grouped. Related commands share a submenu."), "the notes are in the window");
    assert!(gui.shows("VERSION 9.9.9") && gui.shows("VERSION 9.9.8") && gui.shows("Faster saving."), "for every release since this one");
    assert!(!gui.shows("What's new in 9.9.9"), "so there is no link to a web page");
    gui.click_text("Later");

    // A release nobody wrote notes for still links to its page.
    let mut gui = Gui::new([1100.0, 700.0], &[], &[]);
    let ctx = gui.ctx.clone();
    gui.app.offer_update(release());
    gui.app.run(&ctx, crate::commands::Cmd::CheckUpdates);
    gui.settle();
    assert!(gui.shows("What's new in 9.9.9"));
}
