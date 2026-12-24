<img src="assets/icon/icon-256.png" width="96" align="right" alt="FI CSV icon">

# FI CSV

A fast desktop CSV/TSV editor for very large files, written in Rust (egui). Runs on macOS and Windows (and Linux).
Its feature set follows [Modern CSV](https://www.moderncsv.com/), including the Premium and Premium Business features.

![FI CSV showing a 5,000-row orders file in the dark theme](docs/screenshots/main.png)

| Welcome screen | Command launcher (⌘⇧P / Ctrl+Shift+P) |
|---|---|
| ![Welcome screen with the app icon](docs/screenshots/welcome.png) | ![Command launcher with fuzzy search](docs/screenshots/command-launcher.png) |

| File Analysis: unique values | Right-to-left and CJK text, light theme |
|---|---|
| ![Unique values with histogram](docs/screenshots/unique-values.png) | ![Right-to-left Dhivehi, Arabic, Hebrew, Persian and Urdu next to CJK text](docs/screenshots/rtl-light.png) |

## Why it's fast

* The file is **memory-mapped**, never fully loaded. A background thread scans it once (quote-aware, using `memchr`)
  and records where each row starts — about 0.1–0.5 s for 5 M rows / 270 MB. The first screen appears right away.
* Only the rows on screen are parsed. Scrolling tracks a row index, not pixels, so 100 M+ rows scroll smoothly.
* Editing works at any size, with **no read-only mode required**: rows, columns and edits are thin layers over the file.
  Insert, delete, move and sort only reorder ids. Saving streams unchanged rows straight from disk.
* Filter, sort, find and dedupe run on all cores (rayon). Filtering 5 M rows takes about 30 ms; a numeric sort about 0.2 s.

## Features

| Area | What's there |
|---|---|
| Files | Tabs, **new window** (⌘⇧N / Ctrl+Shift+N), drag & drop (files or folders), recent files, folder sidebar, Go to File (fuzzy), Save / Save As / Save All / **Save Visible Data As**, reload, reload with different parameters, auto-reload on external change (refresh / ask / ignore), read-only toggle, duplicate / rename / move / delete, show in Finder/Explorer, open in text editor, open terminal, copy name/path |
| Parsing | Delimiter auto-detect (`, ; tab \| space`, ASV), per-extension delimiters, RFC 4180 or "delimiter only", CRLF/LF, BOM. Encodings: UTF-8, UTF-16LE/BE, Windows-125x, ISO-8859-x, KOI8, Shift-JIS, EUC-JP/KR, GBK/GB18030, Big5 |
| Saving | Choose delimiter, encoding, line ending, quoting (as needed / all / never) and BOM. Unedited files save byte-for-byte |
| Editing | In-place editing, editor pane for multi-line cells, copy/cut/paste (TSV, with header), undo/redo for every operation, insert/remove/move/duplicate rows, columns and cells (incl. shift down/right/up/left), duplicate contents up/down, Add ID column |
| Find | Find / replace with case, regex (`$1`), whole word, whole cell, selection only, highlight matches, replace preview, count matches |
| Sort | Double-click a header, or sort by column / by row / selected cells (stable; numeric or text, empties last) |
| Filter & hide | Multiple filters with the Modern CSV query syntax (below); filter by selected cell contents; hide/show rows and columns, hide empty, hide all but selected; remove filtered-out/hidden data |
| Clean-up | Remove or select duplicate rows/columns (all or based on selection), empty rows/columns, extraneous trailing rows/columns |
| Transforms | Upper/lower/title/camel/underscore case, trim, acronym, keep left/middle/right, zero-fill, remove leading zeros, number format (1,234.5 ⇄ 1.234,5), set decimals, prepend/append, **date/time conversion** (custom strftime, ISO 8601, Unix s/ms, Excel serial), fill series, random ints/floats, UUID v4/v7, timestamp, copy main cell, **transpose** (table or selection), reshape, split/join cells |
| Analysis | File Analysis window: **statistics** (count, sum, mean, variance, std dev, median, min, max, percentiles), **column analysis** (fill rate, lengths, data type), **unique values** with histogram (filter in/out), **pivot tables**; **Column Lookup** (VLOOKUP across open files) |
| Import / export | JSON & XML import (repeating-pattern detection or lossless "preserve structure") and export; **PDF export & print** (page setup, selection only, headers on every page, labels, gridlines, centring, page order, title, page numbers) |
| Web | Follow hyperlinks, web search, map search, email addresses |
| UI | Menus for every command, **command launcher** (⌘⇧P / Ctrl+Shift+P) with fuzzy search, context menu, metadata bar, status bar with sum/avg of selection, themes (Light, Dark, Dracula, Solarized Dark/Light), text size, row height, shading, cross-hair highlight, letters or numbers for columns, row/column index base |
| Languages | **Right-to-left** Arabic, Hebrew, Persian, Urdu and **Dhivehi (Thaana)**: bidi reordering + shaping, RTL cells right-aligned. Dhivehi always uses **Faruma**, never MV Boli: a Faruma path set in Preferences is used first, then an installed Faruma, otherwise the copy bundled in the app (`assets/fonts/Faruma.otf`, © The President's Office, Maldives). CJK fallback fonts are loaded too |

### Filter syntax

`foo` contains · `=foo` equals · `f*o` wildcard · `!foo` not · `a | b` or · `a & b` and ·
`>5` `<=10` `50+` `50-` `10-20` numbers · `!` not empty · `#regex` whole query as a regex · `\|` `\&` `\*` escapes

## Build

```sh
cargo run --release -- path/to/file.csv     # run
cargo test                                   # 53 tests
cargo test --release perf_big_file -- --ignored --nocapture   # 5M-row benchmark
```

* **macOS app:** `cargo build --release && scripts/bundle-macos.sh` → `dist/FI CSV.app`
* **Windows:** `cargo build --release` on Windows → `target\release\ficsv.exe` (no console window in release builds)
* **Linux:** needs `libxkbcommon-dev libwayland-dev libgl1-mesa-dev libxcb-*-dev` (Debian/Ubuntu names). `cargo build --release && scripts/package-linux.sh`
  → `dist/ficsv-linux/` with the binary, a `.desktop` launcher, the icon and `install.sh` (per-user install into `~/.local`).
* **CI:** `.github/workflows/build.yml` builds Windows x64, macOS arm64/x64 and Linux x64/arm64 on every push and uploads them as artifacts.

## Code map

| File | Role |
|---|---|
| `src/doc.rs` | Memory map, background indexer, CSV field parser, row/column/edit layers, undo |
| `src/jobs.rs` | Background filter, sort, find/replace, dedupe, streaming save |
| `src/grid.rs` | Virtualised table widget |
| `src/app.rs` | Menus, command handlers, dialogs, palette, status bar |
| `src/commands.rs` | Command registry and shortcuts |
| `src/query.rs` | Filter query language |
| `src/transforms.rs` | Cell transforms |
| `src/analysis.rs` | File Analysis window |
| `src/formats.rs` | JSON/XML import/export, PDF writer |
| `src/rtl.rs` | Bidi/RTL display, fallback fonts, Faruma |
| `src/settings.rs` | Preferences + themes (saved to the user config dir) |
| `src/window.rs` | New Window: each window is its own copy of the app, placed a step from the last |

## Known limitations

* Selection is a single rectangle. "Select duplicates" / "Add next match" therefore show only the matching rows instead of building a multi-selection.
* Text being edited in an input box (cell editor, editor pane) uses egui's left-to-right caret. RTL text is displayed correctly in the grid, but the caret moves in logical order while you edit.
* On macOS, "Open With…" from Finder isn't wired up yet (drag & drop, the Open dialog and the command line all work).
* Keyboard shortcuts are fixed (not yet user-customisable).

## Updates

FI CSV checks GitHub for a newer release when it starts (turn this off in Preferences, or use **Check for Updates…**
in the Help menu, or in the FI CSV menu on macOS). When one is available it says what's new in it and offers
**Download & Install**: it downloads the zip for that machine from the latest [GitHub Release](../../releases), with
its progress on show, and replaces the app in place. It then asks before restarting, and unsaved files are asked about first.
The first launch of the new version shows what's new once; **Help ▸ What's New in FI CSV** shows it again.

To ship an update:

1. Write what changed, for the people using the app, in [`WHATSNEW.md`](WHATSNEW.md). It is built into the app and
   published as the release's text, above the download notes.
2. Bump `version` in `Cargo.toml` and commit.
3. Push a tag like `v0.2.4`. CI builds the release and every installed copy picks it up.

(Versions before 0.2.1 don't include the updater, so those users need to download once manually.)

## Download (manual)

Prebuilt macOS (Apple Silicon / Intel) and Windows builds are attached to each [GitHub Release](../../releases).
The macOS apps are signed with a Developer ID and notarized by Apple, so they open normally. The Windows build is not signed: choose **More info → Run anyway** if SmartScreen warns.

### Signing the macOS app

[`scripts/sign-macos.sh`](scripts/sign-macos.sh) signs an app, has Apple notarize it, and zips it:

```sh
xcrun notarytool store-credentials <profile> --apple-id <you> --team-id <team>   # once per Mac
export MACOS_SIGN_IDENTITY="Developer ID Application" MACOS_NOTARY_PROFILE=<profile>
./scripts/bundle-macos.sh target/release/ficsv dist
./scripts/sign-macos.sh "dist/FI CSV.app" dist/ficsv-macos-arm64.zip
```

CI does the same for tagged releases when these repository secrets exist. Without them it falls back to an ad-hoc
signature, and macOS warns people the first time they open the app.

| Secret | Value |
|---|---|
| `DEVELOPER_ID_P12` | The *Developer ID Application* certificate and key, exported as .p12 and base64-encoded |
| `DEVELOPER_ID_P12_PASSWORD` | The password set when exporting the .p12 |
| `DEVELOPER_ID_IDENTITY` | The certificate name, e.g. `Developer ID Application: Name (TEAMID)` |
| `NOTARY_APPLE_ID` | The Apple ID email |
| `NOTARY_TEAM_ID` | The 10-character team ID |
| `NOTARY_PASSWORD` | An app-specific password from account.apple.com |
