//! Adua: a toolkit for musicians.

// A Windows GUI app: no console window opens with it. Command-line runs (--export, --convert)
// reattach to the terminal they were started from; see `attach_parent_console`.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod awake;
mod caged;
mod chart;
mod chartnum;
mod chordpro;
mod chordshape;
mod crash;
mod ear;
mod fontspec;
mod fretboard;
mod harmony;
mod keyfit;
mod markup;
mod mcp;
mod pitch;
mod programs;
mod progressions;
mod recovery;
mod refinger;
mod render;
mod score;
mod setlist;
mod splash;
mod strumming;
mod surroundings;
mod theory;
mod updater;
mod violin;

// What the app is built on, under the names its modules use (see `crates/`).
use adua_audio::{audio, midi, tuner};
use adua_formats::{fileio, gp5write, gpif, gpifwrite, gpx, musicxml, textmidi};
use adua_model::{
    chordname, drums, gm, limits, model, notation, num, safefile, sounds, style, trackicon,
};

/// The name the app had up to version 0.14.0. What was made under it is still read: the
/// settings folder, the saved Claude API key and the hidden notes in `.gp` files.
pub const OLD_NAME: &str = "GuitarCraft";

/// A file from tests/fixtures/ for a test; the test fails if it is missing (see
/// tests/fixtures/README.md for what each file is).
#[cfg(test)]
pub fn fixture(path: &str) -> Vec<u8> {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(path);
    std::fs::read(&p).unwrap_or_else(|e| panic!("test fixture {} missing: {e}", p.display()))
}
use egui::{FontData, FontDefinitions, FontFamily};
use std::path::PathBuf;
use std::sync::Arc;

fn main() -> eframe::Result {
    // The copy of Adua that installs an update does only that.
    let mut raw = std::env::args_os().skip(1);
    let first = raw.next();
    if first.as_ref().is_some_and(|a| a == updater::FINISH) {
        updater::finish(&raw.collect::<Vec<_>>());
        return Ok(());
    }
    // An AI app reading scores: no window, and nothing but the protocol on standard output.
    if first.is_some_and(|a| a == mcp::ARG) {
        mcp::run();
        return Ok(());
    }
    attach_parent_console();
    let mut launch = app::LaunchOptions::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--export" {
            // Print a song (or "demo") to a PDF or PNG and exit:
            // --export <from> <to.pdf|to.png> [dpi]
            let from = args.next().unwrap_or_default();
            let to = std::path::PathBuf::from(args.next().unwrap_or_default());
            let dpi = args
                .next()
                .and_then(|d| d.parse::<f32>().ok())
                .unwrap_or(150.0);
            // A chord chart ("chart" is the sample chart).
            let source = std::path::Path::new(&from);
            let is_chart = from == "chart"
                || chart::is_chart_path(source)
                || chordpro::is_chordpro_path(source);
            if is_chart {
                let doc = if from == "chart" {
                    Ok(chart::ChordChart::sample())
                } else if chordpro::is_chordpro_path(source) {
                    chordpro::load(source, chart::ChartLook::standard())
                } else {
                    chart::ChordChart::load(std::path::Path::new(&from))
                };
                let r = doc.map_err(|e| e.to_string()).and_then(|doc| {
                    let pages: Vec<usize> = (0..render::chart_page_count(&doc)).collect();
                    if to
                        .extension()
                        .map(|e| e.eq_ignore_ascii_case(chart::EXT))
                        .unwrap_or(false)
                    {
                        // Saves the chart itself (for making sample files).
                        return doc.save(&to).map_err(|e| e.to_string());
                    }
                    if chordpro::is_chordpro_path(&to) {
                        return safefile::write(&to, chordpro::export(&doc))
                            .map_err(|e| e.to_string());
                    }
                    let imgs = render::render_chart(&doc, &pages, dpi);
                    if to
                        .extension()
                        .map(|e| e.eq_ignore_ascii_case("png"))
                        .unwrap_or(false)
                    {
                        render::stack(&imgs)
                            .and_then(|i| render::save_png(&i, &to))
                            .map_err(|e| e.to_string())
                    } else {
                        safefile::write(
                            &to,
                            render::pdf(&imgs, chart::PAGE_MM.0, chart::PAGE_MM.1, &doc.title),
                        )
                        .map_err(|e| e.to_string())
                    }
                });
                exit_with(r);
            }
            let song = if from == "demo" {
                Ok(model::Song::demo())
            } else {
                fileio::load_song(std::path::Path::new(&from)).map_err(|e| e.to_string())
            };
            let r = song.and_then(|song| {
                let shown: Vec<usize> = (0..song.tracks.len())
                    .filter(|&i| song.tracks[i].visible)
                    .collect();
                let spec = render::PrintSpec {
                    song: &song,
                    shown,
                    track: 0,
                    notation: score::Notation::Both,
                    ink: &[],
                };
                let pages: Vec<usize> = (0..spec.pages()).collect();
                let png = to
                    .extension()
                    .map(|e| e.eq_ignore_ascii_case("png"))
                    .unwrap_or(false);
                let imgs = render::render_pages(&spec, &pages, dpi, false);
                if png {
                    render::stack(&imgs)
                        .and_then(|i| render::save_png(&i, &to))
                        .map_err(|e| e.to_string())
                } else {
                    let (w, h) = spec.page_mm();
                    safefile::write(&to, render::pdf(&imgs, w, h, &song.title))
                        .map_err(|e| e.to_string())
                }
            });
            exit_with(r);
        }
        if a == "--convert" {
            // Save a song (or "demo") in another format and exit: --convert <from> <to>.
            let from = args.next().unwrap_or_default();
            let to = args.next().unwrap_or_default();
            // "demo:classic" (or rock, jazz) is the demo song with a ready-made style.
            let song = if let Some(key) = from.strip_prefix("sample:") {
                // "sample:bluegrass" (or rock, classical, blues) is one of the sample songs.
                app::samples::by_key(key).ok_or_else(|| {
                    adua_formats::FormatError::Unsupported(format!("No sample song called {key}."))
                })
            } else if let Some(look) = from.strip_prefix("demo") {
                let mut s = model::Song::demo();
                match look {
                    ":rock" => s.style = style::Stylesheet::rock(),
                    ":classic" => s.style = style::Stylesheet::classic(),
                    ":jazz" => s.style = style::Stylesheet::jazz(),
                    // For checking the numbered lane against Guitar Pro 8.
                    ":numbers" => s.numbers_check(),
                    // For checking changes of instrument in Guitar Pro 8.
                    ":sounds" => {
                        let t = &mut s.tracks[0];
                        let trombone = num::fit::<u8>(t.add_sound(57));
                        t.bars[4].sound = Some(trombone);
                        t.bars[8].sound = Some(0);
                    }
                    _ => {}
                }
                Ok(s)
            } else {
                fileio::load_song(std::path::Path::new(&from))
            };
            exit_with(song.and_then(|s| fileio::export_song(&s, std::path::Path::new(&to))));
        }
        if a == "--gpx-tests" {
            // Files for finding out which part of a .gpx file Guitar Pro 8 objects to:
            // our export; Guitar Pro 8's own files packed by us; our score with
            // Guitar Pro 8's other files (from tests/fixtures/gp8). Written to shots/gpx-checks.
            let dir =
                std::path::PathBuf::from(args.next().unwrap_or_else(|| "shots/gpx-checks".into()));
            let _ = std::fs::create_dir_all(&dir);
            let demo = model::Song::demo();
            let mut made = vec![(
                "Check GPX 1 - Adua export",
                gpx::export_gpx(&demo).unwrap_or_default(),
            )];
            let gp8 = std::fs::read("tests/fixtures/gp8/Morning Walk - GP8.gpx")
                .map_err(|e| e.to_string())
                .and_then(|d| gpif::gpx_files(&d).map_err(|e| e.to_string()));
            match gp8 {
                Ok(theirs) => {
                    let pack = |v: &[(String, Vec<u8>)]| {
                        let f: Vec<(&str, Vec<u8>)> =
                            v.iter().map(|(n, d)| (n.as_str(), d.clone())).collect();
                        gpx::pack(&f)
                    };
                    made.push(("Check GPX 2 - GP8 files, Adua packing", pack(&theirs)));
                    let ours = gpx::files(&demo);
                    let mixed: Vec<(String, Vec<u8>)> = theirs
                        .iter()
                        .map(|(n, d)| {
                            match ours
                                .iter()
                                .find(|o| o.0 == "score.gpif" && n == "score.gpif")
                            {
                                Some(o) => (n.clone(), o.1.clone()),
                                None => (n.clone(), d.clone()),
                            }
                        })
                        .collect();
                    made.push(("Check GPX 3 - Adua score, GP8 other files", pack(&mixed)));
                }
                Err(e) => eprintln!("Morning Walk - GP8.gpx not read ({e}); writing only check 1."),
            }
            for (name, data) in made {
                let _ = std::fs::write(dir.join(format!("{name}.gpx")), data);
            }
            std::process::exit(0);
        }
        if a == "--gp-tests" {
            // Files for checking which parts Guitar Pro 8 accepts.
            let dir =
                std::path::PathBuf::from(args.next().unwrap_or_else(|| "shots/gp-checks".into()));
            let _ = std::fs::create_dir_all(&dir);
            let demo = model::Song::demo();
            let blank = model::Song::new_blank();
            for (name, song, chords) in [
                ("Check 2 - new format", &demo, true),
                ("Check 3 - new format, no chord names", &demo, false),
                ("Check 4 - blank song, new format", &blank, false),
            ] {
                let data = gpifwrite::export_gp_with(
                    song,
                    gpifwrite::GpOptions {
                        chords,
                        views: false,
                    },
                )
                .unwrap_or_default();
                let _ = std::fs::write(dir.join(format!("{name}.gp")), data);
            }
            std::process::exit(0);
        }
        match a.as_str() {
            "--screenshot" => launch.screenshot = args.next().map(PathBuf::from),
            "--zoom" => launch.zoom = args.next().and_then(|z| z.parse().ok()),
            "--bar" => launch.bar = args.next().and_then(|b| b.parse().ok()),
            "--track" => launch.track = args.next().and_then(|t| t.parse().ok()),
            "--home" => launch.home = true,
            "--width" => launch.width = args.next().and_then(|w| w.parse().ok()),
            "--height" => launch.height = args.next().and_then(|h| h.parse().ok()),
            _ if a.starts_with(updater::AFTER) => {
                launch.after_update = a[updater::AFTER.len()..].parse().ok()
            }
            // A comma-separated list, such as "keyboard,fretboard".
            "--show" => {
                if let Some(list) = args.next() {
                    launch
                        .show
                        .extend(list.split(',').map(|s| s.trim().to_string()));
                }
            }
            _ if !a.starts_with("--") => launch.open = Some(PathBuf::from(a)),
            _ => {}
        }
    }
    let screenshot = launch.screenshot.is_some();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Adua")
        .with_inner_size([
            launch.width.unwrap_or(1440.0),
            launch.height.unwrap_or(900.0),
        ])
        .with_min_inner_size([900.0, 600.0]);
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    if screenshot {
        // Taking a picture for a check: open without taking focus, behind other windows on Windows.
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))] // Only changed on macOS.
    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    if screenshot {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|b| {
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    // A crash leaves a note for the next start (not while taking a picture for a check).
    if !screenshot && let Some(dir) = surroundings::settings_dir() {
        crash::install(dir);
    }
    // Before anything reads the settings.
    // The splash screen is a program of its own, run to its end before the real window is made:
    // eframe shows a window as soon as it has painted once, so a window made first would flash.
    // (A picture for a check, or a file to open, has no splash: the person is waiting for it.)
    if !screenshot && launch.open.is_none() {
        splash::run()?;
    }
    eframe::run_native(
        "Adua",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, launch)))),
    )
}

/// The window, taskbar and Alt-Tab icon. Regenerate it with `cargo xtask icons`.
fn app_icon() -> Option<egui::IconData> {
    let png: &[u8] = include_bytes!("../assets/app-icon/adua-256.png");
    eframe::icon_data::from_png_bytes(png).ok()
}

/// On Windows the app has no console of its own, so when it is started from a terminal it
/// borrows that terminal's console. Messages from command-line runs (`--export`, `--convert`)
/// then appear there. Started from Explorer or the Start menu there is no parent console, and
/// this does nothing.
fn attach_parent_console() {
    #[cfg(target_os = "windows")]
    // SAFETY: AttachConsole only takes a process id; failing (no parent console) is harmless.
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(
            windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
        );
    }
}

fn font_file(name: &str) -> Option<Vec<u8>> {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let candidates = [
        format!("{windir}\\Fonts\\{name}"),
        format!("/usr/share/fonts/truetype/{name}"),
        format!("/Library/Fonts/{name}"),
    ];
    candidates.iter().find_map(|p| std::fs::read(p).ok())
}

/// Loads system fonts when available. Returns true when a font with music
/// symbols (clefs, rests) was found.
pub fn setup_fonts(ctx: &egui::Context) -> bool {
    let mut fonts = FontDefinitions::default();
    let base_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let add = |fonts: &mut FontDefinitions, key: &str, file: &str| -> bool {
        if let Some(d) = font_file(file) {
            fonts
                .font_data
                .insert(key.to_owned(), Arc::new(FontData::from_owned(d)));
            true
        } else {
            false
        }
    };
    let ui_font = add(&mut fonts, "ui", "segoeui.ttf");
    let bold = add(&mut fonts, "ui-bold", "segoeuib.ttf");
    let italic = add(&mut fonts, "ui-italic", "segoeuii.ttf");
    let music = add(&mut fonts, "music", "seguisym.ttf");
    let serif = add(&mut fonts, "serif", "times.ttf");
    let serif_b = add(&mut fonts, "serif-bold", "timesbd.ttf");
    let serif_bi = add(&mut fonts, "serif-bi", "timesbi.ttf");

    let mut prop = base_prop;
    if ui_font {
        prop.insert(0, "ui".into());
    }
    if music {
        prop.push("music".into());
    }
    fonts
        .families
        .insert(FontFamily::Proportional, prop.clone());
    let mut b = prop.clone();
    if bold {
        b.insert(0, "ui-bold".into());
    }
    fonts.families.insert(FontFamily::Name("bold".into()), b);
    let mut i = prop.clone();
    if italic {
        i.insert(0, "ui-italic".into());
    }
    fonts.families.insert(FontFamily::Name("italic".into()), i);
    for (fam, ok, key) in [
        ("serif", serif, "serif"),
        ("serif-bold", serif_b, "serif-bold"),
        ("serif-bi", serif_bi, "serif-bi"),
    ] {
        let mut v = prop.clone();
        if ok {
            v.insert(0, key.to_string());
        }
        fonts.families.insert(FontFamily::Name(fam.into()), v);
    }
    // The fonts a stylesheet can choose.
    fontspec::register_fonts(&mut fonts, &prop, font_file);
    let mut m = vec![];
    if music {
        m.push("music".to_string());
    }
    m.extend(prop);
    fonts.families.insert(FontFamily::Name("music".into()), m);
    if music && let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
        mono.push("music".into());
    }
    // The ribbon's icons: Phosphor's, as a fallback of the proportional font.
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);
    music
}

/// The app's look: its colors, spacing and scroll speed.
pub fn setup_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    // egui's default (40 points per wheel notch) feels sluggish; this applies to every scroll area.
    ctx.options_mut(|o| o.input_options.line_scroll_speed = 80.0);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        s.spacing.button_padding = egui::vec2(8.0, 4.0);
        s.visuals.panel_fill = egui::Color32::from_rgb(36, 38, 43);
        // Popups and message boxes: lighter than the panels behind them, with a
        // clear edge, rounder corners, a softer shadow, and text that is easy to read.
        s.visuals.window_fill = egui::Color32::from_rgb(58, 62, 71);
        s.visuals.window_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(104, 110, 124));
        s.visuals.window_corner_radius = egui::CornerRadius::same(8);
        s.visuals.menu_corner_radius = egui::CornerRadius::same(6);
        s.visuals.window_shadow = egui::Shadow {
            offset: [0, 6],
            blur: 24,
            spread: 0,
            color: egui::Color32::from_black_alpha(110),
        };
        s.visuals.popup_shadow = s.visuals.window_shadow;
        s.visuals.widgets.noninteractive.fg_stroke.color = egui::Color32::from_gray(228);
        s.visuals.widgets.open.fg_stroke.color = egui::Color32::WHITE;
        s.visuals.weak_text_color = Some(egui::Color32::from_gray(178));
        s.spacing.window_margin = egui::Margin::same(14);
        s.spacing.item_spacing = egui::vec2(8.0, 7.0);
        s.visuals.selection.bg_fill = egui::Color32::from_rgb(55, 100, 180);
        s.visuals.selection.stroke.color = egui::Color32::WHITE;
        s.visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(84, 90, 103);
        s.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(84, 90, 103);
        s.visuals.extreme_bg_color = egui::Color32::from_rgb(26, 28, 32);
    });
}

/// Ends a command-line run: exit code 0, or print the error and exit with 1.
fn exit_with<E: std::fmt::Display>(r: Result<(), E>) -> ! {
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1);
    }
    std::process::exit(0)
}
