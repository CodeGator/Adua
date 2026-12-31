//! The main window: state, editing commands, playback and keyboard input.
//! The panels are drawn in `panels.rs`.

mod about;
mod actions;
mod addtrack;
mod ai;
mod aicode;
mod aifacts;
mod aihelp;
mod aipanel;
mod aitext;
mod audionotes;
mod automation;
mod batch;
mod bottom;
mod chartstyle;
mod chartsuggest;
mod chartui;
mod chartxpose;
mod chordedit;
mod chordlib;
mod chordscales;
mod circle;
mod clipmenu;
mod cursor;
mod curveedit;
mod designmode;
mod dock;
mod dockui;
mod drumview;
mod earui;
mod expression;
mod falling;
mod float;
#[cfg(test)]
mod flows;
mod harmonyui;
mod home;
mod icons;
mod jobs;
mod keyfitui;
mod keys;
mod kitview;
mod markupui;
mod menus;
mod notice;
mod palette;
mod panels;
mod pitchui;
mod popups;
mod prefs;
mod printing;
mod recover;
mod refingerui;
mod ribbon;
mod ribbonchart;
mod ribbontabs;
pub mod samples;
mod setlistui;
mod shortcuts;
mod side;
mod soundchanges;
mod stage;
mod state;
mod stylesheet;
mod tabs;
mod templates;
mod tools;
mod tour;
pub mod trackicons;
mod tuner;
mod tuning;
mod update;
mod voices;
mod widgets;
mod zoom;

use crate::num;

use crate::audio::{self, Audio, ScheduleOptions, TimelineBar};
use crate::fileio;
use crate::model::*;
use crate::score::Notation;
use std::path::PathBuf;
use widgets::sanitize;

/// Choices from the command line. Most are for taking screenshots of a given view.
#[derive(Debug, Default)]
pub struct LaunchOptions {
    /// Save a picture of the window here, then quit.
    pub screenshot: Option<PathBuf>,
    /// A song file to open.
    pub open: Option<PathBuf>,
    /// Bar to put the cursor on, counting from 1.
    pub bar: Option<usize>,
    /// Track to select, counting from 1.
    pub track: Option<usize>,
    pub zoom: Option<f32>,
    /// Start on the home screen.
    pub home: bool,
    /// With `--screenshot`: the window's width, to see how the ribbon folds.
    pub width: Option<f32>,
    /// With `--screenshot`: the window's height, to fit what the ribbon took from a panel.
    pub height: Option<f32>,
    /// Extra views to show, such as "keyboard" or "fretboard".
    pub show: Vec<String>,
    /// This start follows an update: the installer's exit code.
    pub after_update: Option<i32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pending {
    New,
    Open,
    Demo,
    /// One of the sample songs (see `samples::ALL`).
    Sample(usize),
    Template(usize),
    Close,
    Quit,
    /// A new chord chart.
    NewChart,
    /// Close every open file (File > Close All, Ctrl+Shift+W).
    CloseAll,
}

#[derive(Clone, Copy, PartialEq)]
enum InspectorTab {
    Song,
    Track,
}

pub struct App {
    cur_dur: Dur,
    notation: Notation,
    status: String,
    last_digit: Option<(u8, f64, usize, usize, usize)>,
    inspector: InspectorTab,
    music_font: bool,
    pending: Option<Pending>,
    title_cache: String,
    single_track: bool,
    toast: (String, f64),
    recent: Vec<PathBuf>,
    kb_octave: i32,
    /// Falling notes in place of the score.
    falling: falling::FallingState,
    /// The song tab shows every information field (More) or only title and artist (Less).
    song_more: bool,
    /// What the drum kit view is flashing.
    kit: kitview::Flashes,
    recovery: recover::Recovery,
    /// The AI Assistant panel.
    ai: aipanel::AiPanel,
    keep_pitch: bool,
    /// The track settings show the transposition (More).
    show_transposition: bool,
    /// The sound whose card is open in the track settings (0 is the first).
    open_sound: Option<usize>,
    /// The slow work under way, if any.
    job: Option<jobs::Job>,
    /// The chord chart being edited, when one is open (instead of a score).
    chart: Option<chartui::ChartState>,
    /// Whether Insert and Delete were held at the last frame (Windows hides some of their shortcuts).
    ins_down: bool,
    del_down: bool,
    /// File > Preferences: the person's settings, kept between runs.
    prefs: prefs::Prefs,
    /// The MIDI output and input ports Preferences chose.
    midi: crate::midi::Midi,
    /// Stage mode, while on.
    stage: Option<stage::Stage>,
    /// Where playback is, and how it is set.
    play: state::Playback,
    /// The mixer: the equalizer window, the Focus knob, what the player was last sent.
    mixer: state::Mixer,
    /// The speed trainer.
    trainer: state::Trainer,
    /// What the MIDI input has played, between frames.
    midi_in: state::MidiInput,
    /// Help, About, updates and the user guide.
    help: state::HelpState,
    /// The start screen (File > Browse).
    browse: state::Browse,
    /// The Transpose window and its choices.
    xpose: state::TransposeWindow,
    /// The Voices window.
    voice_ui: state::VoiceWindow,
    /// The Automation window.
    autom: state::AutomationWindow,
    /// The window itself: full screen, a request to focus, closing.
    win: state::WindowState,
    /// Where each panel is.
    layout: state::Layout,
    /// The command box (Ctrl+K).
    cmdbar: state::CommandBar,
    /// How the score is shown: zoom, layout, scrolling.
    view: state::ViewState,
    /// The Add Harmony window and the choices last made.
    harm: state::HarmonyState,
    /// The Re-finger window, when open.
    refinger: Option<refingerui::RefingerDlg>,
    /// The small editing windows (time signature, key, clef, text...) and what they edit.
    pop: state::PopupState,
    /// The Go To Bar window.
    goto: state::GotoWindow,
    /// What only the picture and check runs use.
    demo: state::PictureState,
    /// The ribbon under the title and the File backstage.
    ribbon: ribbon::Ribbon,
    /// The lyrics view.
    lyrics: state::LyricsView,
    /// What was cut or copied.
    clip: state::Clipboards,
    /// Undo and redo.
    history: state::History,
    /// Colour laid over the score: never saved, with undo of its own (`markup.rs`).
    markup: crate::markup::Markup,
    /// The song showing, and the file it belongs to.
    file: state::OpenFile,
    /// Where editing happens.
    cursor: state::Cursor,
    /// The open files.
    open: state::Tabs,
    /// The tools and the windows that open over the score.
    tools: state::ToolWindows,
    /// The first-run tour.
    tour: tour::Tour,
}

/// A file's name, without its folders.
fn file_name_of(p: &std::path::Path) -> String {
    p.file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Puts an empty bar at `at` in every track, set up like the bar it takes the place of.
fn new_bar_at(s: &mut Song, at: usize) {
    let mut mb = s.master[at.min(s.master.len() - 1)].clone();
    mb.pickup = false;
    mb.kept = None;
    mb.reset_spacing();
    mb.marker = None;
    mb.repeat_open = false;
    mb.repeat_close = 0;
    mb.tempo = None;
    s.master.insert(at, mb);
    for t in &mut s.tracks {
        let clef = t.bars.get(at.saturating_sub(1)).and_then(|b| b.clef);
        t.bars.insert(
            at,
            Bar {
                clef,
                ..Bar::empty()
            },
        );
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, launch: LaunchOptions) -> App {
        App::with_ctx(&cc.egui_ctx, launch)
    }

    /// The app, made from an egui context (tests make theirs without a window).
    pub fn with_ctx(ctx: &egui::Context, launch: LaunchOptions) -> App {
        let LaunchOptions {
            screenshot,
            open,
            bar,
            track,
            zoom,
            home,
            show,
            after_update,
            width: _,
            height: _,
        } = launch;
        // Pictures and tests always start from the standard settings, not the person's.
        let own_settings = screenshot.is_none() && crate::surroundings::is_the_persons_app();
        let no_file_asked = open.is_none();
        let music_font = crate::setup_fonts(ctx);
        crate::setup_style(ctx);
        // Open on the start screen (File > Browse), as Guitar Pro 8 does. Screenshot runs
        // keep starting in the score; they ask for the start screen with --home.
        let start_on_home = screenshot.is_none();
        let mut app = App {
            cur_dur: Dur::Eighth,
            notation: Notation::Both,
            status: "Ready. Click the score or use the arrow keys, then type fret numbers.".into(),
            last_digit: None,
            inspector: InspectorTab::Song,
            music_font,
            pending: None,
            title_cache: String::new(),
            single_track: false,
            toast: (String::new(), 0.0),
            recent: vec![],
            kb_octave: 1,
            falling: Default::default(),
            song_more: false,
            kit: Default::default(),
            recovery: Default::default(),
            ai: Default::default(),
            keep_pitch: true,
            show_transposition: false,
            open_sound: None,
            job: None,
            chart: None,
            ins_down: false,
            del_down: false,
            prefs: if own_settings {
                prefs::Prefs::load()
            } else {
                prefs::Prefs::default()
            },
            midi: Default::default(),
            stage: None,
            play: state::Playback {
                audio: None,
                sound_allowed: screenshot.is_none(),
                playing: false,
                timeline: vec![],
                start_offset: 0,
                start_bar: 0,
                beat: None,
                tick: None,
                secs: 0.0,
                total_secs: 0.0,
                metronome: false,
                count_in: false,
                looping: false,
                speed: 100.0,
                master_volume: crate::midi::USUAL_MASTER,
                sounding: vec![],
                last_pos: 0,
                metro_flash: false,
                follow_sys: None,
                while_editing: true,
                slots: vec![],
            },
            mixer: state::Mixer {
                eq_track: None,
                focus: 0.0,
                sent: (vec![], vec![]),
                sent_effects: vec![],
                sent_levels: (vec![], -1.0),
            },
            trainer: state::Trainer {
                open: false,
                on: false,
                start: 60.0,
                end: 100.0,
                step: 5.0,
            },
            midi_in: state::MidiInput {
                error: None,
                pending: vec![],
                turns: vec![],
                last: Default::default(),
            },
            help: state::HelpState {
                show_help: false,
                show_about: false,
                about: Default::default(),
                update: Default::default(),
                guide_open: false,
                guide_goto: None,
                guide_at: "",
                guide_pictures: Default::default(),
            },
            browse: state::Browse {
                show: start_on_home,
                tab: 0,
                sel: 0,
                search: String::new(),
                preview: None,
                track: None,
                listening: false,
            },
            xpose: state::TransposeWindow {
                open: false,
                amt: 2,
                all: true,
                sel_only: false,
                key: false,
                diatonic: false,
            },
            voice_ui: state::VoiceWindow {
                open: false,
                action: voices::VoiceAction::Move,
                from: 0,
                to: 1,
                range: voices::VoiceRange::Bar,
            },
            autom: state::AutomationWindow {
                open: false,
                sel: 0,
                snap: false,
                drag: false,
            },
            win: state::WindowState {
                fullscreen: false,
                fullscreen_changed: false,
                focus_request: None,
                quitting: false,
            },
            layout: state::Layout {
                dock: dock::default_layout(),
                popped: vec![],
                places: vec![],
                live: vec![],
                live_frame: 0,
                busy: false,
                cmds: vec![],
                saved: None,
            },
            cmdbar: state::CommandBar {
                open: false,
                text: String::new(),
                sel: 0,
                shown: false,
            },
            view: state::ViewState {
                zoom: 1.0,
                zoom_fit: None,
                zoom_custom: None,
                mode: 0,
                score_active: 0,
                split_frac: 0.5,
                follow: true,
                design: false,
                scroll_to_cursor: false,
                score_rect: egui::Rect::NOTHING,
                tracks_rect: None,
            },
            refinger: None,
            harm: state::HarmonyState {
                open: None,
                last: Default::default(),
                key_only: false,
            },
            pop: state::PopupState {
                which: None,
                bar: MasterBar::default(),
                beat: Beat::default(),
                note: Note::default(),
                clef: BarClef {
                    sign: ClefSign::G2,
                    ottava: 0,
                },
                transpose: true,
                text: String::new(),
                until_next: true,
                curve: vec![],
            },
            goto: state::GotoWindow {
                open: false,
                text: String::new(),
            },
            ribbon: ribbon::Ribbon::default(),
            demo: state::PictureState {
                screenshot,
                frame: 0,
                shot_requested: false,
                ctx_menu: false,
                bar_hover: None,
                icon_menu_open: false,
            },
            lyrics: state::LyricsView {
                open: false,
                snap: false,
            },
            clip: state::Clipboards {
                beats: vec![],
                bars: vec![],
                last_copy_all: false,
                mark: false,
            },
            history: state::History {
                undo: vec![],
                redo: vec![],
            },
            markup: crate::markup::Markup::default(),
            file: state::OpenFile {
                song: Song::demo(),
                path: None,
                dirty: false,
                save_hint: None,
            },
            cursor: state::Cursor {
                track: 0,
                bar: 0,
                beat: 0,
                string: 0,
                voice: 0,
                sel_anchor: None,
                std: None,
            },
            open: state::Tabs {
                tabs: vec![],
                active: 0,
            },
            tools: state::ToolWindows {
                tuner: tuner::TunerDlg::default(),
                batch: None,
                directions_open: false,
                audio_notes: None,
                add_track: Default::default(),
                tuning_dlg: None,
                chord_open: false,
                chord_ed: Default::default(),
                chord_lib_open: false,
                chord_scales: Default::default(),
                circle: Default::default(),
                keyfit: Default::default(),
                style_dlg: None,
                export_dlg: None,
                print_preview: None,
                special_paste: None,
                prefs_dlg: None,
                sound_changes_open: false,
                sound_draft: None,
                ear: Default::default(),
                pitch: Default::default(),
                set_list: None,
            },
            tour: Default::default(),
        };
        if own_settings {
            let layout = dock::load();
            app.layout.dock = layout.dock;
            app.layout.popped = layout.popped;
            app.layout.places = layout.places;
            app.layout.saved = Some(dock::to_json(
                &app.layout.dock,
                &app.layout.popped,
                &app.layout.places,
            ));
        }
        // The keys the person chose (the defaults for pictures and tests).
        shortcuts::set_keymap(shortcuts::Keymap::from_saved(&app.prefs.shortcuts));
        if own_settings {
            app.connect_midi();
        }
        if app.demo.screenshot.is_none() {
            app.recent = home::load_recent();
        }
        if app.recent.is_empty() {
            app.browse.tab = 2;
        }
        if let Some(p) = open {
            app.open_path_now(p);
        }
        if let Some(b) = bar {
            app.cursor.bar = b.saturating_sub(1);
            app.clamp_cursor();
            app.view.scroll_to_cursor = true;
        }
        Self::apply_show(&mut app, ctx, &show);
        if home {
            app.browse.show = true;
        }
        if let Some(z) = zoom {
            app.set_zoom(z);
        }
        if let Some(t) = track {
            app.cursor.track = t.saturating_sub(1);
            app.clamp_cursor();
        }
        app.play.total_secs = app.song_seconds();
        if own_settings && no_file_asked {
            app.prefs_at_start(ctx, after_update.is_some());
            if let Some(code) = after_update {
                app.after_update(code);
            }
            // The first run: the tour, once. It is marked seen at once, so closing the window
            // part way never brings it back by itself.
            if app.tour_due() {
                app.prefs.tour_seen = tour::VERSION;
                app.prefs.save();
                app.start_tour();
            }
        }
        // Last, so that anything recovered is what shows.
        if own_settings && let Some(dir) = home::app_dir() {
            app.start_recovery(&dir.join("recovery"));
        }
        app
    }

    fn apply_show(app: &mut App, ctx: &egui::Context, show: &[String]) {
        // Extra views for checking pictures: --show keyboard,fretboard,track,screen
        for part in show {
            match part.as_str() {
                "keyboard" => app.show_panel(dock::Pane::Keyboard),
                "falling" => {
                    if let Some(i) = app
                        .file
                        .song
                        .tracks
                        .iter()
                        .position(|t| t.kind() == InstrumentType::Keyboard)
                    {
                        app.cursor.track = i;
                    }
                    app.set_falling(true);
                }
                // "falling=4": falling notes on the fifth track.
                p if p.starts_with("falling=") => {
                    if let Some(i) = p["falling=".len()..]
                        .parse::<usize>()
                        .ok()
                        .filter(|i| *i < app.file.song.tracks.len())
                    {
                        app.cursor.track = i;
                    }
                    app.set_falling(true);
                }
                "ai" => app.show_panel(dock::Pane::Ai),
                "fretboard" => app.show_panel(dock::Pane::Fretboard),
                "mandolin" => app.show_panel(dock::Pane::Mandolin),
                "bass" => app.show_panel(dock::Pane::Bass),
                "banjo" => app.show_panel(dock::Pane::Banjo),
                // The violin view, on the song's first violin track.
                "violin" => {
                    let of = |t: &Track| t.instrument == Instrument::Violin;
                    if let Some(i) = app.file.song.tracks.iter().position(of) {
                        app.cursor.track = i;
                    }
                    app.show_panel(dock::Pane::Violin);
                }
                // The Audio Note Settings window.
                "audionotes" => app.open_audio_notes(),
                // The drum staff view, or the drum kit view, on the song's first drum track.
                "drums" | "kit" => {
                    if let Some(t) = app
                        .file
                        .song
                        .tracks
                        .iter()
                        .position(|t| t.kind() == InstrumentType::Drums)
                    {
                        app.cursor.track = t;
                        app.clamp_cursor();
                    }
                    app.show_panel(if part == "kit" {
                        dock::Pane::Kit
                    } else {
                        dock::Pane::Drums
                    });
                }
                // A panel in a window of its own, for checking pop-out: --show popout.
                "popout" => app.pop_out(dock::Pane::Palette),
                "track" => app.inspector = InspectorTab::Track,
                // The track settings without the track list under them, to see all of them.
                "bank" => app.open_sound = Some(0),
                "midi" => {
                    app.inspector = InspectorTab::Track;
                    app.hide_panel(dock::Pane::Tracks);
                }
                "bar" => app.open_popup(popups::Popup::TimeSig),
                "key" => app.open_popup(popups::Popup::KeySig),
                "clef" => app.open_popup(popups::Popup::Clef),
                "transposition" => {
                    app.inspector = InspectorTab::Track;
                    app.show_transposition = true;
                }
                "single" => app.single_track = true,
                // Preferences, on a given tab: prefs, prefs1 ... prefs4.
                p if p.starts_with("prefs") => {
                    app.open_prefs();
                    if let Some(d) = app.tools.prefs_dlg.as_mut() {
                        d.tab = p[5..].parse().unwrap_or(0).min(prefs::TABS.len() - 1);
                    }
                }
                "more" => app.song_more = true,
                "playing" => {
                    // A picture of playback part way through bar 1 (no sound).
                    app.play.playing = true;
                    app.play.beat = Some((0, 3));
                    app.play.tick = Some((0, 1.6 * crate::model::QUARTER as f32));
                }
                "numbers" => {
                    // The numbered lane on every track, with a tie, a grace note, a three-note chord
                    // and a triplet in bar 2 of the first track, for checking.
                    app.file.song.numbers_check();
                }
                "short" => {
                    // Bar 1 one beat short and bar 2 half a beat long, for checking.
                    let t = &mut app.file.song.tracks[0];
                    t.bars[0].beats.pop();
                    t.bars[0].beats.pop();
                    let extra = t.bars[1].beats[0].clone();
                    t.bars[1].beats.push(extra);
                }
                "icons" => {
                    app.inspector = InspectorTab::Track;
                    app.demo.icon_menu_open = true;
                }
                "tuning" => {
                    app.inspector = InspectorTab::Track;
                    app.open_tuning();
                }
                "eq" => {
                    // The first track's equalizer turned, and the Focus knob, for checking.
                    let e = &mut app.file.song.tracks[0].equalizer;
                    e.on = true;
                    e.knobs = [0.5, 0.622, 0.403, 0.5, 0.5, 0.684, 0.5, 0.324, 0.5];
                    app.mixer.eq_track = Some(0);
                    app.mixer.focus = 0.5;
                }
                "tuner" => {
                    // The tuner with a made-up strum (no microphone), for checking.
                    app.open_tuner();
                    app.tools.tuner.sample = Some(crate::tuner::Readout {
                        level: 0.08,
                        strings: vec![
                            Some(1.0),
                            Some(12.0),
                            None,
                            Some(-24.0),
                            Some(-2.0),
                            Some(-60.0),
                        ],
                        mono: Some(110.0 * (7.0f32 / 1200.0).exp2()),
                    });
                }
                "partial" => {
                    app.inspector = InspectorTab::Track;
                    app.open_tuning();
                    if let Some(d) = app.tools.tuning_dlg.as_mut() {
                        d.capo = 2;
                        d.partial = 4;
                        d.partial_strings = 0b001110;
                    }
                }
                "addtrack2" => {
                    app.open_add_track(false);
                    app.tools.add_track.choose(Instrument::Piano);
                }
                "band" => {
                    // A band with vocals, piano, guitar, bass and drums, for checking.
                    app.file.song = home::band_song();
                    app.cursor.track = 0;
                    app.cursor.bar = 0;
                    app.cursor.beat = 0;
                    app.play.total_secs = app.song_seconds();
                }
                "ring" => {
                    // Select bars 3-4 and turn let ring on, for checking.
                    app.cursor.bar = 2;
                    app.cursor.beat = 0;
                    app.cursor.sel_anchor = Some((2, 0));
                    app.cursor.bar = 3;
                    app.cursor.beat = app.file.song.tracks[0].bars[3].beats.len() - 1;
                    app.toggle_note_flag("Let ring", |n| &mut n.let_ring);
                }
                "beat" => app.open_popup(popups::Popup::Text),
                "section" => app.open_popup(popups::Popup::Section),
                "bend" => app.open_popup(popups::Popup::Bend),
                "whammy" => app.open_popup(popups::Popup::Whammy),
                "screen" => app.view.mode = 3,
                "grid" => app.view.mode = 2,
                "guide" => app.help.guide_open = true,
                // The first-run tour, from its first step (or tour3 for the fourth), for checking.
                p if p.starts_with("tour") => {
                    app.start_tour();
                    app.tour_goto(p[4..].parse().unwrap_or(0));
                }
                "palette-cmd" => app.cmdbar.open = true,
                "directions" => app.tools.directions_open = true,
                "chord" => app.open_chord_tool(),
                "chordlib" => app.tools.chord_lib_open = true,
                "exportpdf" => app.open_export(printing::ExportKind::Pdf),
                "printpreview" => app.print_song(),
                "ctxmenu" => app.demo.ctx_menu = true,
                "chart3" => {
                    let mut st = chartui::ChartState::new(crate::chart::ChordChart::sample());
                    st.doc.look.columns = 3;
                    st.tab = 0;
                    app.chart = Some(st);
                    app.browse.show = false;
                    app.status =
                        "Three columns: lines flow down each column, then on to the next.".into();
                }
                "keyfit" | "capofit" => {
                    let mut chart = crate::chart::ChordChart::sample();
                    chart.transpose(-1, crate::chart::Spelling::Auto, None);
                    chart.tuning.clear();
                    app.chart = Some(chartui::ChartState::new(chart));
                    app.browse.show = false;
                    app.show_keyfit();
                    app.tools.keyfit.voice = part == "keyfit";
                    app.status.clear();
                }
                "chartsuggest" => {
                    // Suggest Chords on the first verse with a made-up answer (nothing is asked).
                    let mut st = chartui::ChartState::new(crate::chart::ChordChart::sample());
                    st.sel = 1;
                    app.prefs.claude_code_on = true;
                    app.chart = Some(st);
                    app.browse.show = false;
                    app.open_suggest_chords();
                    if let Some(st) = &mut app.chart {
                        let words = st
                            .doc
                            .sections
                            .get(st.sel)
                            .map(|s| chartsuggest::words_of(&s.text))
                            .unwrap_or_default();
                        if let Some(d) = st.suggest.as_mut() {
                            d.style = "simple folk".into();
                            d.reply = Some(
                                words
                                    .lines()
                                    .map(|l| format!("[A]{l}"))
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            );
                        }
                    }
                }
                "chartdiagrams" => {
                    let mut st = chartui::ChartState::new(crate::chart::ChordChart::sample());
                    st.tab = 0;
                    st.doc.sections[1]
                        .text
                        .push_str("\n[Badd9]Weird [F#m7b5]chords [G6/9]too [D/F#]");
                    st.diagrams_open = true;
                    app.chart = Some(st);
                    app.browse.show = false;
                    app.status = "Chord diagrams are worked out from the chord names.".into();
                }
                "charttime" | "chartkey" => {
                    let mut st = chartui::ChartState::new(crate::chart::ChordChart::sample());
                    st.tab = 0;
                    app.chart = Some(st);
                    app.browse.show = false;
                    app.open_chart_sig(part == "charttime");
                    app.status = "The chart's key and time use the score's editors.".into();
                }
                "charttempo" => {
                    let mut st = chartui::ChartState::new(crate::chart::ChordChart::sample());
                    // A slower bridge that picks up again into the last chorus.
                    st.doc
                        .set_tempo_points(&[(0, 63, false), (10, 58, true), (11, 66, false)]);
                    st.tempo_open = true;
                    st.tempo_ed.sel = 10;
                    app.chart = Some(st);
                    app.browse.show = false;
                    app.status = "The chart's BPM opens the same tempo editor as a score's.".into();
                }
                // The About window, on a given tab: about, about2 ... about4.
                "about" | "about2" | "about3" | "about4" => {
                    app.help.show_about = true;
                    app.help.about.tab = match part.as_str() {
                        "about2" => 1,
                        "about3" => 2,
                        "about4" => 3,
                        _ => 0,
                    };
                }
                "update" | "update2" | "update3" => {
                    app.show_update_outcome(match part.as_str() {
                        "update2" => update::Outcome::UpToDate {
                            latest: env!("CARGO_PKG_VERSION").into(),
                        },
                        "update3" => update::Outcome::Newer {
                            latest: "9.9.9".into(),
                            url: "https://github.com/CodeGator/Adua/releases".into(),
                            notes: "A sample of what a release's notes look like.".into(),
                            package: None,
                        },
                        _ => update::Outcome::NoReleases,
                    });
                }
                "accidentals" => {
                    // The bass line with a sharp on its first note and a flat on its second.
                    app.cursor.track = 1;
                    app.cursor.bar = 0;
                    app.cursor.beat = 0;
                    app.set_accidental(1);
                    app.cursor.beat = 1;
                    app.set_accidental(-1);
                    app.cursor.beat = 0;
                }
                "batch" => app.open_batch(),
                _ => Self::apply_show_more(app, ctx, part),
            }
        }
    }

    /// The rest of the names `--show` takes.
    fn apply_show_more(app: &mut App, ctx: &egui::Context, part: &str) {
        match part {
            "tabs" | "tabshome" | "tabschart" | "quitprompt" => {
                // Several files open at once: the demo song, a chord chart and a new song.
                app.begin_new_doc();
                app.file.song = Song::demo();
                app.reset_after_load();
                app.browse.show = false;
                app.new_chart();
                if let Some(c) = app.chart.as_mut() {
                    c.doc = crate::chart::ChordChart::sample();
                }
                app.request(Pending::Template(0));
                app.file.song.title = "Waltz in Three".into();
                // Show the first tab, or the chart, or the start screen.
                match part {
                    "tabschart" => app.switch_to(1),
                    "tabshome" => app.switch_to(2),
                    _ => app.switch_to(0),
                }
                if part == "tabshome" {
                    app.browse.show = true;
                }
                if part == "quitprompt" {
                    // Closing the window with two files that have unsaved changes.
                    app.file.dirty = true;
                    if let Some(Some(d)) = app.open.tabs.get_mut(2) {
                        d.dirty = true;
                    }
                    app.pending = Some(Pending::Quit);
                }
            }
            "ribbonbar" | "ribbonhelp" | "ribbonwindow" | "ribbonsound" | "ribbontools"
            | "ribbonview" | "ribbonmarkup" | "ribboneffects" | "ribbonsection" | "ribbonnote"
            | "ribbontrack" => app.ribbon.show_tab(part),
            "backstage" | "importmenu" | "exportmenu" => app.ribbon.show_backstage(part),
            "chartmoved" => {
                let mut st = chartui::ChartState::new(crate::chart::ChordChart::sample());
                // Verse 2 one place earlier, as with the Sections list's up button.
                st.sel = st.doc.move_section(2, -1);
                app.chart = Some(st);
                app.browse.show = false;
                app.status = "Verse 2 moved before Verse 1: the map and the chart follow.".into();
            }
            "transpose" => {
                app.chart = Some(chartui::ChartState::new(crate::chart::ChordChart::sample()));
                app.browse.show = false;
                app.open_transpose(None);
                app.status = "Transpose: by half steps or to a key; the preview shows each chord's new name.".into();
            }
            "chartstyle" | "chartstyle2" | "chartstyle3" | "chartstage" => {
                let mut st = chartui::ChartState::new(crate::chart::ChordChart::sample());
                if part == "chartstage" {
                    st.doc.look = crate::chart::ChartLook::stage();
                }
                app.chart = Some(st);
                app.browse.show = false;
                match part {
                    "chartstyle" => app.open_chart_style(0),
                    "chartstyle2" => app.open_chart_style(2),
                    "chartstyle3" => app.open_chart_style(3),
                    _ => {}
                }
                app.status =
                    "The chart's stylesheet sets its fonts, colours and columns (F7).".into();
            }
            "chart" => {
                app.chart = Some(chartui::ChartState::new(crate::chart::ChordChart::sample()));
                app.browse.show = false;
                app.status =
                    "Click a section on the page to edit it; rearrange the song in the map.".into();
            }
            "barhover" => app.demo.bar_hover = Some(2),
            // Playback part way through bar 9 (no sound), for checking that the view follows.
            "playlate" => {
                app.play.playing = true;
                app.play.beat = Some((8, 1));
                app.play.tick = Some((8, 0.6 * crate::model::QUARTER as f32));
            }
            // A muted and a soloed track, for checking the header buttons.
            "mutesolo" => {
                app.file.song.tracks[0].mute = true;
                if let Some(t) = app.file.song.tracks.get_mut(1) {
                    t.solo = true;
                }
            }
            "specialpaste" => {
                app.copy();
                app.open_special_paste();
            }
            "exportpng" => app.open_export(printing::ExportKind::Png),
            "arpup" => app.open_popup(popups::Popup::ArpeggioUp),
            "arpdown" => app.open_popup(popups::Popup::ArpeggioDown),
            // A sample of the palette's newer marks on the demo, for checking pictures.
            "newmarks" => {
                let t = &mut app.file.song.tracks[0];
                t.bars[0].beats[0].fx.timer = true;
                t.bars[0].beats[1].fx.wah = 1;
                t.bars[0].beats[2]
                    .notes
                    .iter_mut()
                    .for_each(|n| n.fx.ornament = 1);
                t.bars[0].beats[3].fx.stem = 2;
                t.bars[0].beats[4].fx.barre = 5;
                t.bars[0].beats[5].fx.slash = true;
                t.bars[0].beats[6].fx.pedal = 1;
                t.bars[0].beats[6]
                    .notes
                    .iter_mut()
                    .for_each(|n| n.fx.lh_finger = 3);
                t.bars[0].beats[7].notes.iter_mut().for_each(|n| {
                    n.fx.string_number = true;
                    n.fx.legato = true;
                });
                t.bars[1].simile = Simile::One;
                app.file.song.tracks[1].bars[1].simile = Simile::One;
                app.file.song.master[2].free_time = true;
            }
            // The Circle of Fifths, on D major with its V chord chosen.
            // An interval answered wrongly.
            "ear" => {
                app.open_ear_training();
                app.tools.ear.question = Some(crate::ear::Question {
                    kind: crate::ear::Kind::Intervals,
                    root: 57,
                    answer: 6,
                    direction: crate::ear::Direction::Up,
                });
                app.tools.ear.answer(earui::Given::Choice(4));
                app.status.clear();
            }
            // A note named wrongly.
            "pitch" => {
                app.open_ear_training();
                app.tools.ear.pitch_tab = true;
                app.tools.pitch.question = Some(55);
                app.tools.pitch.answer(9);
                app.status.clear();
            }
            // The guitar with a second sound, changed to and back.
            "soundchanges" => {
                let t = &mut app.file.song.tracks[0];
                let trombone = num::fit::<u8>(t.add_sound(57));
                t.bars[4].sound = Some(trombone);
                t.bars[8].sound = Some(0);
                app.tools.sound_changes_open = true;
                app.status.clear();
            }
            // No status message across the picture. Named after what it is to clear.
            "quiet" => app.status.clear(),
            // The sample chart in Nashville numbers, with the setting showing.
            "numberchart" => {
                let mut st = chartui::ChartState::new(crate::chart::ChordChart::sample());
                st.doc.chords_as = crate::chartnum::ChordsAs::Numbers;
                st.tab = 0;
                app.chart = Some(st);
                app.browse.show = false;
                app.status.clear();
            }
            // The open chart on stage.
            "stage" => app.stage_open_chart(ctx),
            // A list of made-up songs, written to the temporary folder.
            "setlist" => {
                let dir = std::env::temp_dir().join("adua-pictures");
                let _ = std::fs::create_dir_all(&dir);
                let songs =
                    ["Morning Walk", "River Road", "Lantern Square", "Open Sky"].map(|title| {
                        let file = dir.join(format!("{title}.{}", crate::chart::EXT));
                        let mut chart = crate::chart::ChordChart::sample();
                        chart.title = title.into();
                        let _ = chart.save(&file);
                        file
                    });
                let list = dir.join(format!("Friday night.{}", crate::setlist::EXT));
                let _ = std::fs::remove_file(&list);
                app.open_set_list(Some(list));
                app.add_to_set_list(songs.to_vec());
                app.status.clear();
            }
            "progressions" => {
                app.open_circle();
                app.tools.circle.key = 2;
                app.tools.circle.minor = false;
                app.tools.circle.show_progression();
                app.status.clear();
            }
            "circle" => {
                app.open_circle();
                app.tools.circle.key = 2;
                app.tools.circle.minor = false;
                app.tools.circle.chord = 4;
                // The status message would cover part of the wheel in the picture.
                app.status.clear();
            }
            "scales" => {
                app.open_chord_scales(chordscales::Mode::Scales);
                app.status.clear();
            }
            "arpeggios" => {
                app.open_chord_scales(chordscales::Mode::Arpeggios);
                app.tools.chord_scales.root = 2;
                app.tools.chord_scales.arp = 1;
                app.status.clear();
            }
            "chords" | "chordscales" => {
                app.open_chord_scales(chordscales::Mode::Chords);
                app.tools.chord_scales.root = 4;
                app.tools.chord_scales.chord = 18;
                app.tools.chord_scales.label = 2;
                app.status.clear();
            }
            "caged" | "caged1" | "caged2" | "cagedmandolin" | "cagedbanjo" | "banjochords"
            | "caged7" | "cagedukulele" => {
                app.open_caged();
                app.tools.chord_scales.followed = Some(app.cursor.track);
                app.tools.chord_scales.root = 0;
                app.tools.chord_scales.chord = 0;
                match part {
                    // DADGAD, which has no CAGED shapes of its own.
                    "caged2" => {
                        app.tools.chord_scales.tuning = 4;
                        app.tools.chord_scales.root = 2;
                    }
                    "cagedmandolin" => app.tools.chord_scales.tuning = 8,
                    "cagedbanjo" => app.tools.chord_scales.tuning = 11,
                    "cagedukulele" => app.tools.chord_scales.tuning = 15,
                    "caged7" => app.tools.chord_scales.tuning = 18,
                    "banjochords" => {
                        app.tools.chord_scales.tuning = 11;
                        app.tools.chord_scales.caged = false;
                        app.tools.chord_scales.root = 7;
                    }
                    _ => {}
                }
                if part == "caged1" {
                    app.tools.chord_scales.shape = Some('A');
                }
                app.status.clear();
            }
            "identify" => {
                app.open_chord_scales(chordscales::Mode::Chords);
                app.tools.chord_scales.identify = true;
                app.tools.chord_scales.picks = vec![None, None, Some(4), Some(4), Some(2), None];
                app.status.clear();
            }
            "scalesrelated" => {
                app.open_chord_scales(chordscales::Mode::Scales);
                app.tools.chord_scales.root = 2;
                app.tools.chord_scales.scale = 0;
                app.tools.chord_scales.related = true;
            }
            "lyrics" => app.lyrics.open = true,
            "addtrack" => app.open_add_track(false),
            "newdoc" => app.open_add_track(true),
            "std" => {
                // Cursor on the lowest note of the beat, in the notation.
                if let Some(n) = app
                    .cur_beat()
                    .notes
                    .iter()
                    .max_by_key(|n| n.string)
                    .cloned()
                {
                    app.cursor.string = n.string as usize;
                }
                app.enter_std();
            }
            "tab1" => app.cursor.string = 1,
            "voicetool" => app.voice_ui.open = true,
            // Add Harmony over the demo, with bars 5 to 8 selected.
            "refinger" => app.open_refinger(),
            "harmony" => {
                app.cursor.sel_anchor = Some((4, 0));
                app.cursor.bar = 7;
                app.cursor.beat = 0;
                app.open_harmony();
                app.status.clear();
            }
            "tempo" => {
                app.file.song.master[4].tempo = Some(112);
                app.file.song.master[8].tempo_ramp = false;
                app.file.song.master[4].tempo_ramp = true;
                app.file.song.master[8].tempo = Some(84);
                app.open_automations(4);
            }
            "move2" => {
                // Move the cursor's note (bar 1, low string) to voice 2, for checking.
                app.cursor.string = 5;
                app.move_to_voice(1);
            }
            "voice2" => {
                // A second voice in bar 1 (bass in half notes) for checking pictures.
                let b = &mut app.file.song.tracks[0].bars[0];
                b.pad_voices();
                b.voices[0] = vec![
                    Beat {
                        notes: vec![Note::new(5, 3)],
                        ..Beat::rest(Dur::Half)
                    },
                    Beat {
                        notes: vec![Note::new(4, 2)],
                        ..Beat::rest(Dur::Half)
                    },
                ];
                app.cursor.voice = 1;
                app.cursor.string = 5;
            }
            "help" => app.help.show_help = true,
            // The Stylesheet window on one of its tabs, for checking pictures.
            "stylesheet" | "stylesheet1" | "stylesheet2" | "stylesheet3" | "stylesheet4"
            | "stylesheet5" => {
                app.open_stylesheet();
                if let Some(d) = app.tools.style_dlg.as_mut() {
                    d.tab = part
                        .trim()
                        .trim_start_matches("stylesheet")
                        .parse::<usize>()
                        .unwrap_or(1)
                        .clamp(1, 5)
                        - 1;
                }
            }
            "style-rock" => app.file.song.style = crate::style::Stylesheet::rock(),
            "style-classic" => app.file.song.style = crate::style::Stylesheet::classic(),
            "style-jazz" => app.file.song.style = crate::style::Stylesheet::jazz(),
            _ => {}
        }
    }

    // ----- helpers -----

    fn tr(&self) -> &Track {
        &self.file.song.tracks[self.cursor.track]
    }
    fn cur_beat(&self) -> &Beat {
        &self.file.song.tracks[self.cursor.track].bars[self.cursor.bar].voice(self.cursor.voice)
            [self.cursor.beat]
    }
    fn clamp_cursor(&mut self) {
        self.cursor.track = self.cursor.track.min(self.file.song.tracks.len() - 1);
        self.cursor.bar = self.cursor.bar.min(self.file.song.bar_count() - 1);
        let nb = self.file.song.tracks[self.cursor.track].bars[self.cursor.bar]
            .voice(self.cursor.voice)
            .len();
        self.cursor.beat = self.cursor.beat.min(nb.saturating_sub(1));
        self.cursor.string = self.cursor.string.min(self.tr().strings() - 1);
    }
    fn selection(&self) -> Option<((usize, usize), (usize, usize))> {
        let a = self.cursor.sel_anchor?;
        let c = (self.cursor.bar, self.cursor.beat);
        if a == c {
            return None;
        }
        Some((a.min(c), a.max(c)))
    }

    fn snapshot(&mut self) {
        self.history.undo.push(self.file.song.clone());
        if self.history.undo.len() > 200 {
            self.history.undo.remove(0);
        }
        self.history.redo.clear();
        self.file.dirty = true;
    }

    fn edit(&mut self, f: impl FnOnce(&mut Song, usize, usize, usize, usize)) {
        self.snapshot();
        let (t, b, j, s) = (
            self.cursor.track,
            self.cursor.bar,
            self.cursor.beat,
            self.cursor.string,
        );
        // Editing voice 2-4: put that voice where voice 1 normally is for the change.
        self.file.song.swap_in(t, self.cursor.voice);
        f(&mut self.file.song, t, b, j, s);
        self.file.song.swap_out_all();
        self.file.song.normalize();
        self.clamp_cursor();
        self.play.total_secs = self.song_seconds();
    }

    fn do_undo(&mut self) {
        if let Some(s) = self.history.undo.pop() {
            self.history
                .redo
                .push(std::mem::replace(&mut self.file.song, s));
            self.file.song.normalize();
            self.clamp_cursor();
            self.file.dirty = true;
            self.status = "Undone.".into();
        }
    }
    fn do_redo(&mut self) {
        if let Some(s) = self.history.redo.pop() {
            self.history
                .undo
                .push(std::mem::replace(&mut self.file.song, s));
            self.file.song.normalize();
            self.clamp_cursor();
            self.file.dirty = true;
            self.status = "Redone.".into();
        }
    }

    fn song_seconds(&self) -> f32 {
        let tempos = self.file.song.tempos();
        let mut t = 0.0;
        for bi in self.file.song.play_order() {
            t += self.file.song.master[bi].ticks() as f32 / QUARTER as f32 * 60.0
                / tempos.at(bi) as f32;
        }
        t / (self.play.speed / 100.0)
    }

    fn preview(&mut self, n: &Note) {
        if self.play.playing || !self.play.sound_allowed || !self.play.while_editing {
            return;
        }
        // A MIDI output, when one is chosen, hears the note as well.
        if self.midi.output_open() {
            let t = self.file.song.tracks[self.cursor.track].as_heard_at(self.cursor.bar);
            let channels = crate::midi::playing(&self.file.song.tracks)[self.cursor.track];
            self.midi.preview_note(
                channels.of(n.string, false),
                &t.patch(),
                t.sound(n),
                num::whole::<u8>(0.8 * t.volume.max(0.3) * 127.0),
                600,
            );
        }
        self.ensure_audio();
        if self.device_plays(self.cursor.track) {
            return;
        }
        if let Some(a) = &self.play.audio
            && a.error.is_none()
        {
            let sr = a.sample_rate();
            let ev = audio::note_preview(
                &self.file.song.tracks[self.cursor.track].as_heard_at(self.cursor.bar),
                self.cursor.track,
                n,
                sr,
            );
            a.preview(vec![ev]);
        }
    }

    fn ensure_audio(&mut self) {
        if self.play.audio.is_none() {
            self.play.audio = Some(if self.play.sound_allowed {
                Audio::with_output(self.prefs.output_device.as_deref(), self.prefs.buffer)
            } else {
                Audio::silent()
            });
            if let Some(e) = self.play.audio.as_ref().and_then(|a| a.error.clone()) {
                self.status = notice::failed(format!("Sound unavailable: {e}"));
            }
            // A new player starts with a plain mix: send it all again.
            self.mixer.sent = (vec![], vec![]);
            self.mixer.sent_levels = (vec![], -1.0);
            self.sync_track_mix();
        }
    }

    // ----- cursor movement -----

    fn bar_full(&self, bar: usize) -> bool {
        let b = &self.file.song.tracks[self.cursor.track].bars[bar];
        let v = b.voice(self.cursor.voice);
        v.iter().map(|x| x.ticks()).sum::<u32>() >= self.file.song.master[bar].ticks()
            || (v.len() == 1 && v[0].is_rest() && v[0].dur == Dur::Whole)
    }

    fn move_right(&mut self, extend: bool) {
        self.update_anchor(extend);
        let nb = self.file.song.tracks[self.cursor.track].bars[self.cursor.bar]
            .voice(self.cursor.voice)
            .len();
        if self.cursor.beat + 1 < nb {
            self.cursor.beat += 1;
        } else if !extend && !self.bar_full(self.cursor.bar) {
            let d = self.cur_beat().dur;
            let dotted = self.cur_beat().dotted;
            let tup = self.cur_beat().tuplet;
            self.edit(|s, t, b, _, _| {
                let mut nbt = Beat::rest(d);
                nbt.dotted = dotted;
                nbt.tuplet = tup;
                s.tracks[t].bars[b].beats.push(nbt)
            });
            self.cursor.beat = nb;
        } else if self.cursor.bar + 1 < self.file.song.bar_count() {
            self.cursor.bar += 1;
            self.cursor.beat = 0;
        } else if !extend {
            self.edit(|s, _, _, _, _| {
                let mut mb = s.master.last().cloned().unwrap_or_default();
                mb.pickup = false;
                mb.kept = None;
                mb.marker = None;
                mb.repeat_open = false;
                mb.repeat_close = 0;
                mb.tempo = None;
                s.master.push(mb);
            });
            self.cursor.bar += 1;
            self.cursor.beat = 0;
            self.status = "Added a new bar at the end.".into();
        }
        self.view.scroll_to_cursor = true;
    }

    fn move_left(&mut self, extend: bool) {
        self.update_anchor(extend);
        if self.cursor.beat > 0 {
            self.cursor.beat -= 1;
        } else if self.cursor.bar > 0 {
            self.cursor.bar -= 1;
            self.cursor.beat = self.file.song.tracks[self.cursor.track].bars[self.cursor.bar]
                .voice(self.cursor.voice)
                .len()
                - 1;
        }
        self.view.scroll_to_cursor = true;
    }

    fn update_anchor(&mut self, extend: bool) {
        if extend {
            if self.cursor.sel_anchor.is_none() {
                self.cursor.sel_anchor = Some((self.cursor.bar, self.cursor.beat));
            }
        } else {
            self.cursor.sel_anchor = None;
        }
    }

    /// Chooses the voice to edit (0 = voice 1).
    fn set_voice(&mut self, v: usize) {
        self.cursor.voice = v.min(VOICES - 1);
        self.cursor.sel_anchor = None;
        self.clamp_cursor();
        self.status = format!("Editing voice {}.", self.cursor.voice + 1);
    }

    fn goto_bar(&mut self, bar: usize) {
        self.cursor.bar = bar.min(self.file.song.bar_count() - 1);
        self.cursor.beat = 0;
        self.cursor.sel_anchor = None;
        self.view.scroll_to_cursor = true;
    }

    // ----- editing -----

    fn set_fret(&mut self, string: usize, fret: u8) {
        let cur_dur = self.cur_dur;
        self.edit(|s, t, b, j, _| {
            let bar = &mut s.tracks[t].bars[b];
            let placeholder =
                bar.beats.len() == 1 && bar.beats[0].is_rest() && bar.beats[0].dur == Dur::Whole;
            let beat = &mut bar.beats[j];
            if placeholder {
                beat.dur = cur_dur;
            }
            if let Some(n) = beat.note_on_mut(num::fit::<u8>(string)) {
                n.fret = fret;
                n.tie = false;
                n.dead = false;
            } else {
                beat.notes.push(Note::new(num::fit::<u8>(string), fret));
                beat.notes.sort_by_key(|n| n.string);
            }
        });
        let n = Note::new(num::fit::<u8>(string), fret);
        if self.cursor.std.is_some()
            && let Some(placed) = self.cur_beat().note_on(num::fit::<u8>(string)).cloned()
        {
            self.cursor.std = Some(self.staff_pos_of(&placed));
        }
        self.preview(&n);
        let pitch = self.tr().pitch(&n);
        self.status = if self.on_drum_track() {
            format!("{} (MIDI {pitch})", drum_name(pitch))
        } else {
            format!(
                "String {}, fret {} ({})",
                string + 1,
                fret,
                note_name_oct(pitch)
            )
        };
    }

    fn type_digit(&mut self, d: u8, now: f64) {
        let pos = (self.cursor.bar, self.cursor.beat, self.cursor.string);
        let max = self.tr().frets;
        let mut fret = d;
        if let Some((prev, t, b, j, s)) = self.last_digit
            && (b, j, s) == pos
            && now - t < 0.8
        {
            let combined = prev as u32 * 10 + d as u32;
            if combined <= max as u32 {
                fret = num::fit::<u8>(combined);
                // Replace the one-digit entry instead of adding an undo step.
                self.history.undo.pop();
            }
        }
        self.set_fret(self.cursor.string, fret);
        self.last_digit = Some((fret, now, pos.0, pos.1, pos.2));
    }

    fn delete_at_cursor(&mut self) {
        if let Some((a, b)) = self.selection() {
            self.edit(|s, t, _, _, _| {
                for bi in (a.0..=b.0).rev() {
                    let beats = &mut s.tracks[t].bars[bi].beats;
                    let from = if bi == a.0 { a.1 } else { 0 };
                    let to = if bi == b.0 { b.1 } else { beats.len() - 1 };
                    for j in (from..=to.min(beats.len() - 1)).rev() {
                        beats.remove(j);
                    }
                    if beats.is_empty() {
                        beats.push(Beat::rest(Dur::Whole));
                    }
                }
            });
            self.cursor.bar = a.0;
            self.cursor.beat = a.1;
            self.cursor.sel_anchor = None;
            self.clamp_cursor();
            return;
        }
        let has_note = self
            .cur_beat()
            .note_on(num::fit::<u8>(self.cursor.string))
            .is_some();
        if has_note {
            self.edit(|s, t, b, j, st| {
                s.tracks[t].bars[b].beats[j]
                    .notes
                    .retain(|n| n.string != num::fit::<u8>(st))
            });
        } else if self.cur_beat().is_rest()
            && self.file.song.tracks[self.cursor.track].bars[self.cursor.bar]
                .voice(self.cursor.voice)
                .len()
                > 1
        {
            self.edit(|s, t, b, j, _| {
                s.tracks[t].bars[b].beats.remove(j);
            });
        } else if !self.cur_beat().is_rest() {
            self.edit(|s, t, b, j, _| s.tracks[t].bars[b].beats[j].notes.clear());
        }
    }

    fn insert_beat(&mut self) {
        let d = self.cur_dur;
        self.edit(|s, t, b, j, _| s.tracks[t].bars[b].beats.insert(j, Beat::rest(d)));
    }

    fn set_duration(&mut self, d: Dur) {
        self.cur_dur = d;
        self.edit(|s, t, b, j, _| s.tracks[t].bars[b].beats[j].dur = d);
        self.status = format!("{} selected.", d.name());
    }

    fn toggle_note_flag(&mut self, name: &str, f: fn(&mut Note) -> &mut bool) {
        // With a selection, the effect goes on (or off) for every selected note.
        if let Some((sa, sb)) = self.selection() {
            let mut all_on = true;
            let mut any = false;
            for bi in sa.0..=sb.0 {
                let beats =
                    self.file.song.tracks[self.cursor.track].bars[bi].voice(self.cursor.voice);
                let from = if bi == sa.0 { sa.1 } else { 0 };
                let to = if bi == sb.0 {
                    sb.1
                } else {
                    beats.len().saturating_sub(1)
                };
                for beat in beats.iter().take(to + 1).skip(from) {
                    for n in &beat.notes {
                        any = true;
                        let mut c = n.clone();
                        all_on &= *f(&mut c);
                    }
                }
            }
            if !any {
                self.refuse("The selection has no notes.");
                return;
            }
            let on = !all_on;
            self.edit(|s, t, _, _, _| {
                for (bi, bar) in s.tracks[t]
                    .bars
                    .iter_mut()
                    .enumerate()
                    .take(sb.0 + 1)
                    .skip(sa.0)
                {
                    let beats = &mut bar.beats;
                    let from = if bi == sa.0 { sa.1 } else { 0 };
                    let to = if bi == sb.0 {
                        sb.1
                    } else {
                        beats.len().saturating_sub(1)
                    };
                    for beat in beats.iter_mut().take(to + 1).skip(from) {
                        for n in &mut beat.notes {
                            *f(n) = on;
                        }
                    }
                }
            });
            self.status = format!(
                "{name} {} for the selected notes.",
                if on { "on" } else { "off" }
            );
            return;
        }
        if self.cur_beat().is_rest() {
            self.refuse("Put a note on this beat first.");
            return;
        }
        let on_string = self
            .cur_beat()
            .note_on(num::fit::<u8>(self.cursor.string))
            .is_some()
            && (self.cursor.std.is_none() || self.note_at_std().is_some());
        self.edit(|s, t, b, j, st| {
            let beat = &mut s.tracks[t].bars[b].beats[j];
            if on_string {
                if let Some(n) = beat.note_on_mut(num::fit::<u8>(st)) {
                    let v = f(n);
                    *v = !*v;
                }
            } else {
                let newv = !beat.notes.iter_mut().all(|n| *f(n));
                for n in &mut beat.notes {
                    *f(n) = newv;
                }
            }
        });
        let on = self
            .cur_beat()
            .note_on(num::fit::<u8>(self.cursor.string))
            .or(self.cur_beat().notes.first())
            .map(|n| {
                let mut c = n.clone();
                *f(&mut c)
            })
            .unwrap_or(false);
        self.status = format!("{name}: {}.", if on { "on" } else { "off" });
    }

    /// Gives the note (or each selected note) an artificial harmonic of one kind, which replaces any
    /// other: 1 A.H., 2 T.H. (tapped), 3 S.H. (semi) or 9 P.H. (pinch). The kind it already has
    /// is taken off.
    pub(super) fn toggle_art_harmonic(&mut self, kind: u8) {
        self.note_edit(move |x| {
            let was = if kind == 9 {
                x.pinch_harmonic
            } else {
                x.fx.art_harmonic == kind
            };
            x.pinch_harmonic = false;
            x.fx.art_harmonic = 0;
            if !was {
                if kind == 9 {
                    x.pinch_harmonic = true;
                } else {
                    x.fx.art_harmonic = kind;
                }
            }
        });
    }

    fn cycle_bend(&mut self) {
        if self.cur_beat().is_rest() {
            self.refuse("Put a note on this beat first.");
            return;
        }
        self.edit(|s, t, b, j, st| {
            let beat = &mut s.tracks[t].bars[b].beats[j];
            let idx = beat
                .notes
                .iter()
                .position(|n| n.string == num::fit::<u8>(st))
                .unwrap_or(0);
            let n = &mut beat.notes[idx];
            n.bend = match n.bend {
                0 => 4,
                4 => 2,
                2 => 6,
                6 => 8,
                _ => 0,
            };
            n.bend_points.clear();
        });
    }

    /// Bar > Multirest (Ctrl+R): the current track shows its runs of empty bars as one bar with
    /// their number, or goes back to showing them one by one.
    fn toggle_multirest(&mut self) {
        let ti = self.cursor.track;
        let on = !self.file.song.tracks[ti].multirest;
        self.edit(move |s, _, _, _, _| s.tracks[ti].multirest = on);
        self.status = if on {
            "Multirest on: empty bars in a row show as one (Ctrl+R to turn it off). It shows when this track is on its own.".into()
        } else {
            "Multirest off.".into()
        };
    }

    fn insert_bar(&mut self, at: usize) {
        self.edit(|s, _, _, _, _| new_bar_at(s, at));
        self.goto_bar(at);
        self.status = format!("Inserted bar {}.", at + 1);
    }

    fn delete_bar(&mut self, at: usize) {
        if self.file.song.bar_count() <= 1 {
            return;
        }
        self.edit(|s, _, _, _, _| {
            s.master.remove(at);
            for t in &mut s.tracks {
                t.bars.remove(at);
            }
        });
        self.goto_bar(at.min(self.file.song.bar_count() - 1));
        self.status = format!("Deleted bar {}.", at + 1);
    }

    fn copy(&mut self) {
        let mut out = vec![];
        if let Some((a, b)) = self.selection() {
            for bi in a.0..=b.0 {
                let beats =
                    &self.file.song.tracks[self.cursor.track].bars[bi].voice(self.cursor.voice);
                let from = if bi == a.0 { a.1 } else { 0 };
                let to = if bi == b.0 { b.1 } else { beats.len() - 1 };
                out.extend_from_slice(&beats[from..=to.min(beats.len() - 1)]);
            }
        } else {
            out.push(self.cur_beat().clone());
        }
        let n = out.len();
        self.strip_copied_diagrams(&mut out);
        self.clip.beats = out;
        self.status = format!("Copied {n} beat(s).");
    }

    fn paste(&mut self) {
        if self.clip.beats.is_empty() {
            return;
        }
        let clip = self.clip.beats.clone();
        let n = clip.len();
        self.edit(|s, t, b, j, _| {
            let bar = &mut s.tracks[t].bars[b];
            let placeholder =
                bar.beats.len() == 1 && bar.beats[0].is_rest() && bar.beats[0].dur == Dur::Whole;
            if placeholder {
                bar.beats.clear();
                bar.beats.extend(clip);
            } else {
                for (k, bt) in clip.into_iter().enumerate() {
                    bar.beats.insert(j + k, bt);
                }
            }
        });
        self.status = format!("Pasted {n} beat(s).");
    }

    fn transpose(&mut self, delta: i32) {
        let sel = self.selection();
        let (a, b) = sel.unwrap_or((
            (self.cursor.bar, self.cursor.beat),
            (self.cursor.bar, self.cursor.beat),
        ));
        let maxf = self.tr().frets as i32;
        self.edit(|s, t, _, _, _| {
            for (bi, bar) in s.tracks[t]
                .bars
                .iter_mut()
                .enumerate()
                .take(b.0 + 1)
                .skip(a.0)
            {
                let beats = &mut bar.beats;
                let from = if bi == a.0 { a.1 } else { 0 };
                let to = if bi == b.0 { b.1 } else { beats.len() - 1 };
                let to = to.min(beats.len() - 1);
                for beat in &mut beats[from..=to] {
                    for n in &mut beat.notes {
                        n.fret = num::fit::<u8>((n.fret as i32 + delta).clamp(0, maxf));
                    }
                }
            }
        });
        self.status = format!(
            "Moved notes {} a half step.",
            if delta > 0 { "up" } else { "down" }
        );
    }

    fn remove_track(&mut self) {
        if self.file.song.tracks.len() <= 1 {
            self.refuse("A song needs at least one track.");
            return;
        }
        let ti = self.cursor.track;
        self.edit(|s, _, _, _, _| {
            s.tracks.remove(ti);
        });
        self.cursor.track = self.cursor.track.min(self.file.song.tracks.len() - 1);
        self.clamp_cursor();
    }

    // ----- files -----

    fn new_song(&mut self) {
        // Preferences > General can start new songs from a template.
        let k = self.prefs.default_template;
        if k > 0 && k < home::TEMPLATES.len() {
            self.new_from_template(k);
            return;
        }
        self.begin_new_doc();
        self.file.song = Song::new_blank();
        self.file.song.style = stylesheet::default_style();
        self.prefs.fill_song(&mut self.file.song);
        self.file.path = None;
        self.reset_after_load();
        self.browse.show = false;
        self.status = "New song. Click a string and type fret numbers.".into();
        // The first thing to do with an empty document is to add a track.
        self.open_add_track(true);
    }

    /// A new song from one of the standard templates.
    fn new_from_template(&mut self, k: usize) {
        self.begin_new_doc();
        self.file.song = home::template(k);
        self.prefs.fill_song(&mut self.file.song);
        self.file.path = None;
        self.reset_after_load();
        self.browse.show = false;
    }

    fn reset_after_load(&mut self) {
        // A score is open now, not a chord chart.
        self.chart = None;
        self.file.dirty = false;
        self.history.undo.clear();
        self.history.redo.clear();
        self.markup = crate::markup::Markup::default();
        // Start on the first track the score shows (hidden tracks stay out of view).
        self.cursor.track = self
            .file
            .song
            .tracks
            .iter()
            .position(|t| t.visible)
            .unwrap_or(0);
        self.cursor.bar = 0;
        self.cursor.beat = 0;
        self.cursor.string = 0;
        self.cursor.sel_anchor = None;
        self.play.total_secs = self.song_seconds();
        self.inspector = InspectorTab::Song;
        self.apply_forced_view();
    }

    /// The folder file dialogs start in: the open song's folder, otherwise the
    /// folder of the file opened or saved last.
    fn dialog_dir(&self) -> Option<PathBuf> {
        self.file
            .path
            .iter()
            .chain(self.file.save_hint.iter())
            .chain(self.recent.iter())
            .filter_map(|p| full_path(p).parent().map(|d| d.to_path_buf()))
            .find(|d| d.is_dir())
    }

    /// A file dialog starting in `dialog_dir`.
    fn file_dialog(&self) -> rfd::FileDialog {
        let d = rfd::FileDialog::new();
        match self.dialog_dir() {
            Some(dir) => d.set_directory(dir),
            None => d,
        }
    }

    fn open_dialog(&mut self) {
        if self.demo.screenshot.is_some() {
            return;
        }
        let mut all = vec![
            "gp",
            "gpx",
            "gp3",
            "gp4",
            "gp5",
            "ptb",
            "tef",
            crate::chart::EXT,
            crate::setlist::EXT,
        ];
        all.extend(crate::chordpro::EXTS);
        let f = self
            .file_dialog()
            .add_filter("Guitar Pro files and chord charts", &all)
            .add_filter("Guitar Pro files", &["gp", "gpx", "gp3", "gp4", "gp5"])
            .add_filter("Power Tab files", &["ptb"])
            .add_filter("TablEdit files", &["tef"])
            .add_filter("Adua chord charts", &[crate::chart::EXT])
            .add_filter("ChordPro files", &crate::chordpro::EXTS)
            .add_filter("Set lists", &[crate::setlist::EXT])
            .pick_file();
        if let Some(p) = f {
            self.open_path(p);
        }
    }

    /// Opens a file. A song is read on a thread of its own.
    fn open_path(&mut self, p: PathBuf) {
        if self.job.is_some() {
            self.refuse("Wait for what is under way to finish.");
            return;
        }
        let Some(p) = self.song_to_open(p) else {
            return;
        };
        let name = file_name_of(&p);
        self.start_job(
            format!("Opening {name}\u{2026}"),
            jobs::Closing::Allowed,
            move || {
                let read = fileio::load_song(&p);
                Box::new(move |app: &mut App| app.show_opened(p, read))
            },
        );
    }

    /// Opens a file before returning: for the start, when what comes next needs it.
    fn open_path_now(&mut self, p: PathBuf) {
        if let Some(p) = self.song_to_open(p) {
            let read = fileio::load_song(&p);
            self.show_opened(p, read);
        }
    }

    /// Deals with every file that needs no reading of a song (already open, gone, a set
    /// list, a chord chart), and gives back the path of one that does.
    fn song_to_open(&mut self, p: PathBuf) -> Option<PathBuf> {
        // Kept as a full location, so later dialogs can start in its folder.
        let p = full_path(&p);
        if let Some(i) = self.find_open(&p) {
            self.switch_to(i);
            self.refuse("That file is already open.");
            return None;
        }
        // Gone since the list was made (deleted or moved while Adua was open): say so, and
        // stop offering it.
        if !p.exists() {
            self.recent.retain(|x| full_path(x) != p);
            home::save_recent(&self.recent);
            self.status = notice::failed(
                "That file is no longer there, so it was removed from the recent files."
                    .to_string(),
            );
            return None;
        }
        if crate::setlist::is_set_list_path(&p) {
            self.open_set_list(Some(p));
            return None;
        }
        if crate::chart::is_chart_path(&p) {
            self.open_chart_path(p);
            return None;
        }
        if crate::chordpro::is_chordpro_path(&p) {
            self.open_chordpro_path(p);
            return None;
        }
        Some(p)
    }

    /// Puts a song that has been read in a tab of its own, or says why it couldn't be read.
    fn show_opened(&mut self, p: PathBuf, read: Result<Song, adua_formats::FormatError>) {
        match read {
            Ok(song) => {
                self.begin_new_doc();
                self.file.song = song;
                // Files saved straight back: Guitar Pro 5 and this app's own. Other
                // Guitar Pro files are saved next to the original as .gp5.
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let native = [fileio::GP_EXT, fileio::GP5_EXT].contains(&ext.as_str());
                self.file.path = if native { Some(p.clone()) } else { None };
                self.file.save_hint = if native {
                    None
                } else {
                    Some(p.with_extension(fileio::GP_EXT))
                };
                self.reset_after_load();
                self.add_recent(&p);
                self.browse.show = false;
                let name = file_name_of(&p);
                self.status = format!("Opened {name}.");
            }
            Err(e) => self.status = notice::failed(format!("Couldn't open the file: {e}")),
        }
    }

    fn save(&mut self, save_as: bool) {
        // A chord chart is only ever saved as a chord chart (Guitar Pro has no
        // place for one).
        if self.chart.is_some() {
            self.save_chart(save_as);
            return;
        }
        if self.demo.screenshot.is_some() {
            return;
        }
        let path = if save_as || self.file.path.is_none() {
            // Starts in the song's own folder, or the folder used last.
            let mut d = self
                .file_dialog()
                .add_filter("Guitar Pro file", &[fileio::GP_EXT])
                .add_filter("Guitar Pro 5 file (older)", &[fileio::GP5_EXT]);
            match (&self.file.save_hint, &self.file.path) {
                (_, Some(p)) | (Some(p), None) => {
                    let stem = p
                        .file_stem()
                        .map(|x| x.to_string_lossy().to_string())
                        .unwrap_or_else(|| sanitize(&self.file.song.title));
                    d = d.set_file_name(format!("{stem}.{}", fileio::GP_EXT));
                }
                _ => {
                    d = d.set_file_name(format!(
                        "{}.{}",
                        sanitize(&self.file.song.title),
                        fileio::GP_EXT
                    ))
                }
            }
            d.save_file()
        } else {
            self.file.path.clone()
        };
        if let Some(p) = path {
            match fileio::save_song(&self.file.song, &p) {
                Ok(()) => {
                    self.file.dirty = false;
                    let gp = p
                        .extension()
                        .map(|e| e.eq_ignore_ascii_case(fileio::GP5_EXT))
                        .unwrap_or(false);
                    let lost = if gp {
                        fileio::gp5_losses(&self.file.song)
                    } else {
                        vec![]
                    };
                    self.status = format!("Saved {}.", p.display());
                    if !lost.is_empty() {
                        self.refuse(format!(
                            "Saved {}, but Guitar Pro 5 can't keep: {}. Save as .gp to keep them.",
                            p.display(),
                            lost.join(", ")
                        ));
                    }
                    self.file.save_hint = None;
                    let p = full_path(&p);
                    self.add_recent(&p);
                    self.file.path = Some(p);
                }
                Err(e) => self.status = notice::failed(format!("Couldn't save: {e}")),
            }
        }
    }

    /// Asks where to export, suggesting the song's title with this extension.
    /// Never asks while taking a screenshot.
    fn export_path(&self, kind: &str, ext: &str) -> Option<PathBuf> {
        if self.demo.screenshot.is_some() {
            return None;
        }
        self.file_dialog()
            .add_filter(kind, &[ext])
            .set_file_name(format!("{}.{ext}", sanitize(&self.file.song.title)))
            .save_file()
    }

    /// Writes an exported file and says how it went.
    fn write_export(&mut self, p: &std::path::Path, data: impl AsRef<[u8]>) {
        self.status = match crate::safefile::write(p, data) {
            Ok(()) => format!("Exported {}.", p.display()),
            Err(e) => notice::failed(format!("Couldn't export: {e}")),
        };
    }

    fn export_midi(&mut self) {
        if let Some(p) = self.export_path("MIDI file", "mid") {
            self.write_export(&p, fileio::export_midi(&self.file.song));
        }
    }

    fn export_ascii(&mut self) {
        if let Some(p) = self.export_path("Text file", "txt") {
            self.write_export(&p, fileio::export_ascii(&self.file.song, self.cursor.track));
        }
    }

    /// File > Export > GPX: a Guitar Pro 6 file.
    fn export_gpx(&mut self) {
        if let Some(p) = self.export_path("Guitar Pro 6 file", "gpx") {
            match crate::gpx::export_gpx(&self.file.song) {
                Ok(data) => self.write_export(&p, data),
                Err(e) => self.status = notice::failed(format!("Couldn't export: {e}")),
            }
        }
    }

    /// File > Export > GP5: a Guitar Pro 5 file, saying what that older format can't keep.
    fn export_gp5(&mut self) {
        if let Some(p) = self.export_path("Guitar Pro 5 file", "gp5") {
            self.write_export(&p, crate::gp5write::export_gp5(&self.file.song));
            let lost = fileio::gp5_losses(&self.file.song);
            if !lost.is_empty() && self.status.starts_with("Exported") {
                self.refuse(format!(
                    "{} Guitar Pro 5 can't keep: {}. Save as .gp to keep them.",
                    self.status,
                    lost.join(", ")
                ));
            }
        }
    }

    /// File > Export > MusicXML.
    fn export_musicxml(&mut self) {
        if let Some(p) = self.export_path("MusicXML file", "musicxml") {
            self.write_export(&p, crate::musicxml::export_musicxml(&self.file.song));
        }
    }

    fn add_recent(&mut self, p: &std::path::Path) {
        if self.demo.screenshot.is_some() {
            return;
        }
        let p = p.to_path_buf();
        self.recent.retain(|x| x != &p);
        self.recent.insert(0, p);
        self.recent.truncate(20);
        home::save_recent(&self.recent);
    }

    /// Tells the song which view of the score is shown: Design mode's layout is kept for each, the
    /// full score's and that of a track shown alone. A one-track song has only its full score's.
    fn set_shown_view(&mut self) {
        let alone = self.single_track && self.file.song.tracks.len() > 1;
        self.file.song.view.0 = if alone {
            crate::model::View::Track(self.cursor.track)
        } else {
            crate::model::View::Full
        };
    }

    /// Tracks shown in the score.
    fn shown_tracks(&self) -> Vec<usize> {
        if self.single_track {
            return vec![self.cursor.track];
        }
        (0..self.file.song.tracks.len())
            .filter(|&i| self.file.song.tracks[i].visible || i == self.cursor.track)
            .collect()
    }

    fn request(&mut self, what: Pending) {
        // Opening and creating add a tab, so only closing a tab or quitting can lose changes.
        let ask = match what {
            Pending::Close => self.file.dirty,
            Pending::Quit | Pending::CloseAll => self.any_dirty(),
            _ => false,
        };
        if ask {
            self.pending = Some(what);
        } else {
            self.run_pending(what);
        }
    }

    fn run_pending(&mut self, what: Pending) {
        match what {
            Pending::New => self.new_song(),
            Pending::Open => self.open_dialog(),
            Pending::Demo => {
                self.begin_new_doc();
                self.file.song = Song::demo();
                self.file.path = None;
                self.reset_after_load();
                self.browse.show = false;
            }
            Pending::Sample(k) => {
                if let Some(s) = samples::ALL.get(k) {
                    self.begin_new_doc();
                    self.file.song = (s.build)();
                    self.file.path = None;
                    self.reset_after_load();
                    self.browse.show = false;
                }
            }
            // The empty template is an empty document: it asks for its first track.
            Pending::Template(0) => self.new_song(),
            Pending::Template(k) => self.new_from_template(k),
            Pending::Close => self.close_song(),
            Pending::CloseAll => self.close_all(),
            Pending::NewChart => self.new_chart(),
            Pending::Quit => {
                self.file.dirty = false;
                self.pending = None;
                self.win.quitting = true;
            }
        }
    }

    // ----- playback -----

    fn toggle_play(&mut self) {
        if self.play.playing {
            self.pause();
        } else {
            if self.trainer.on {
                self.play.speed = self.trainer.start;
                self.play.looping = true;
            }
            self.play();
        }
    }

    fn play(&mut self) {
        self.ensure_audio();
        let Some(a) = &self.play.audio else { return };
        if let Some(e) = &a.error {
            self.status = notice::failed(format!("Sound unavailable: {e}"));
            return;
        }
        let sr = a.sample_rate();
        let sel = if self.play.looping {
            self.selection()
        } else {
            None
        };
        // Looping without a selection repeats the whole song, starting from the cursor's bar.
        let whole_loop = self.play.looping && sel.is_none();
        let opt = ScheduleOptions {
            from_bar: if whole_loop { 0 } else { self.cursor.bar },
            metronome: self.play.metronome,
            count_in: self.play.count_in && !(whole_loop && self.cursor.bar > 0),
            speed: self.play.speed / 100.0,
            only_bars: sel.map(|(x, y)| (x.0, y.0)),
        };
        // Every track is scheduled, so that the mixer can still be moved while it plays.
        let (live, scheduled_at) = audio::for_live_play(&self.file.song);
        let mut sch = audio::build_schedule(&live, sr, &opt);
        let at_tick = |t: &audio::TimelineBar, tick: u32| t.sample_of(tick);
        let song_end = sch
            .timeline
            .last()
            .map(|t| at_tick(t, t.ticks))
            .unwrap_or(sch.end);
        let mut start_pos = 0u64;
        let loop_range = match (sel, self.play.looping) {
            (Some((a0, b0)), true) => {
                // Exactly the highlighted beats: from the first one's start to the last one's end.
                let bars = &self.file.song.tracks[self.cursor.track].bars;
                let start_tick = bars[a0.0].beat_start(self.cursor.voice, a0.1);
                let end_tick = bars[b0.0].beat_start(self.cursor.voice, b0.1)
                    + bars[b0.0]
                        .voice(self.cursor.voice)
                        .get(b0.1)
                        .map(|x| x.ticks())
                        .unwrap_or(0);
                let first = sch.timeline.first().cloned();
                let last = sch.timeline.last().cloned();
                match (first, last) {
                    (Some(f), Some(l)) => {
                        let ls = at_tick(&f, start_tick);
                        let le = at_tick(&l, end_tick.min(l.ticks)).max(ls + 1);
                        // Notes of the first bar before the selection aren't played.
                        let off = sch.start_offset;
                        sch.events
                            .retain(|e| e.start >= ls || e.start < off || e.track == usize::MAX);
                        if off == 0 {
                            start_pos = ls;
                        }
                        Some((ls, le))
                    }
                    _ => None,
                }
            }
            (None, true) => {
                let from = sch
                    .timeline
                    .iter()
                    .find(|t| t.bar == self.cursor.bar)
                    .map(|t| t.start)
                    .unwrap_or(sch.start_offset);
                if from > sch.start_offset {
                    start_pos = from;
                }
                Some((sch.start_offset, song_end))
            }
            _ => None,
        };
        // A chosen MIDI output plays along (and, unless Preferences says otherwise, instead).
        self.midi.setup_tracks(&self.file.song.tracks);
        let link = audio::MidiLink {
            tx: self.midi.sender(),
            mute_builtin: self.mute_builtin(),
        };
        let levels = audio::levels(&self.file.song.tracks);
        self.mixer.sent_levels = (levels.clone(), self.play.master_volume);
        self.play.slots = self.new_slots(&levels);
        self.falling
            .set(&self.file.song, &sch.events, &sch.timeline);
        a.play(audio::Playback {
            events: sch.events,
            pos: start_pos,
            end: sch.end,
            loop_range,
            master: self.play.master_volume,
            midi: link,
            scheduled_at,
            levels,
        });
        self.play.timeline = sch.timeline;
        self.falling.forget_preview();
        self.play.start_offset = sch.start_offset;
        self.play.start_bar = self.cursor.bar;
        self.play.playing = true;
        self.play.last_pos = 0;
        self.status = "Playing…".into();
    }

    /// Each track's gain from the Focus knob: the selected track against the others.
    fn focus_gains(&self) -> Vec<f32> {
        let f = self.mixer.focus.clamp(-1.0, 1.0);
        (0..self.file.song.tracks.len())
            .map(|k| match (k == self.cursor.track, f >= 0.0) {
                (true, true) => 1.0 + 0.3 * f,
                (true, false) => 1.0 + 0.85 * f,
                (false, true) => 1.0 - 0.85 * f,
                (false, false) => 1.0,
            })
            .collect()
    }

    /// The slots for the song as it is now, which is about to be played.
    fn new_slots(&self, levels: &[audio::Level]) -> Vec<state::Slot> {
        let tracks = &self.file.song.tracks;
        let channels = crate::midi::playing(tracks);
        let gains = self.focus_gains();
        tracks
            .iter()
            .enumerate()
            .map(|(k, t)| state::Slot {
                id: t.id,
                channels: channels[k].all(t.tuning.len()).into_iter().collect(),
                level: levels[k],
                eq: audio::heard_equalizer(t),
                gain: gains[k],
                effects: audio::effects_of(std::slice::from_ref(t)).remove(0),
            })
            .collect()
    }

    /// Where each of the player's tracks is in the song now (None: it has been taken away).
    /// While nothing plays, the player's tracks are simply the song's.
    fn places(&self) -> Vec<Option<usize>> {
        let tracks = &self.file.song.tracks;
        if !self.play.playing {
            return (0..tracks.len()).map(Some).collect();
        }
        self.play
            .slots
            .iter()
            .map(|s| tracks.iter().position(|t| t.id.same(s.id)))
            .collect()
    }

    /// Sends the master volume, and while a song plays its volumes, pans, mutes and solos,
    /// to the player when they have changed. A track added is only heard from the next Play.
    fn sync_levels(&mut self) {
        let master = self.play.master_volume;
        self.midi.set_master(master);
        if self.mixer.sent_levels.1 != master {
            if let Some(a) = &self.play.audio {
                a.set_master(master);
            }
            self.mixer.sent_levels.1 = master;
        }
        if !self.play.playing {
            return;
        }
        let now = audio::levels(&self.file.song.tracks);
        let places = self.places();
        let levels: Vec<_> = self
            .play
            .slots
            .iter()
            .zip(&places)
            .map(|(s, p)| p.map_or(s.level, |k| now[k]))
            .collect();
        if self.mixer.sent_levels.0 == levels {
            return;
        }
        for (slot, &level) in self.play.slots.iter_mut().zip(&levels) {
            if slot.level.pan != level.pan {
                self.midi.set_pan(&slot.channels, level.pan);
            }
            slot.level = level;
        }
        if let Some(a) = &self.play.audio {
            a.set_levels(levels.clone());
        }
        self.mixer.sent_levels.0 = levels;
    }

    /// Sends the tracks' mixer settings, equalizers and Focus gains to the player when they
    /// have changed (a control moved, another track selected, another tab shown). Called
    /// every frame.
    pub(super) fn sync_track_mix(&mut self) {
        // The song heard from the start screen has its own tracks, not the open file's.
        if self.browse.listening {
            return;
        }
        self.sync_levels();
        let tracks = &self.file.song.tracks;
        let mut eqs: Vec<_> = tracks.iter().map(audio::heard_equalizer).collect();
        let mut gains = self.focus_gains();
        let mut effects = audio::effects_of(&self.file.song.tracks);
        if self.play.playing {
            // In the player's order, whatever has been moved since.
            let places = self.places();
            for (slot, place) in self.play.slots.iter_mut().zip(&places) {
                if let &Some(k) = place {
                    (slot.eq, slot.gain) = (eqs[k], gains[k]);
                    slot.effects.clone_from(&effects[k]);
                }
            }
            eqs = self.play.slots.iter().map(|s| s.eq).collect();
            gains = self.play.slots.iter().map(|s| s.gain).collect();
            effects = self.play.slots.iter().map(|s| s.effects.clone()).collect();
        }
        if self.mixer.sent.0 == eqs
            && self.mixer.sent.1 == gains
            && self.mixer.sent_effects == effects
        {
            return;
        }
        if let Some(a) = &self.play.audio {
            a.set_track_mix(&eqs, &gains, &effects);
        }
        self.mixer.sent = (eqs, gains);
        self.mixer.sent_effects = effects;
    }

    fn pause(&mut self) {
        if let Some(a) = &self.play.audio {
            a.stop();
        }
        if let (Some((b, j)), None) = (self.play.beat, self.selection()) {
            self.cursor.bar = b;
            self.cursor.beat = j;
            self.clamp_cursor();
        }
        self.play.playing = false;
        self.play.beat = None;
        self.play.tick = None;
        self.status = "Paused.".into();
    }

    fn stop(&mut self) {
        if let Some(a) = &self.play.audio {
            a.stop();
        }
        if self.play.playing {
            self.cursor.bar = self.play.start_bar.min(self.file.song.bar_count() - 1);
            self.cursor.beat = 0;
        }
        self.play.playing = false;
        self.play.beat = None;
        self.play.tick = None;
        self.play.secs = 0.0;
    }

    fn poll_playback(&mut self) -> Vec<(usize, u8, u8)> {
        let mut sounding = vec![];
        self.poll_listening();
        if !self.play.playing {
            if let Some(a) = &self.play.audio {
                sounding = a.sounding();
            }
            return sounding;
        }
        let Some(a) = &self.play.audio else {
            return sounding;
        };
        let places = self.places();
        sounding = a
            .sounding()
            .into_iter()
            .filter_map(|(t, string, fret)| Some(((*places.get(t)?)?, string, fret)))
            .collect();
        let ((pos, still), sr) = (a.status(), a.sample_rate());
        if !still {
            self.play.playing = false;
            self.play.beat = None;
            self.play.tick = None;
            self.status = "Finished.".into();
            return sounding;
        }
        // The loop came round again: the speed trainer raises the speed.
        if pos < self.play.last_pos
            && self.play.looping
            && self.trainer.on
            && self.play.speed < self.trainer.end
        {
            self.play.speed = (self.play.speed + self.trainer.step).min(self.trainer.end);
            self.play.last_pos = 0;
            let keep = (self.cursor.bar, self.cursor.beat);
            if let Some((b, _)) = self.play.timeline.first().map(|t| (t.bar, 0)) {
                self.cursor.bar = b;
                self.cursor.beat = 0;
            }
            self.play();
            self.cursor.bar = keep.0;
            self.cursor.beat = keep.1;
            self.status = format!("Speed trainer: {}%", self.play.speed.round());
            return sounding;
        }
        self.play.last_pos = pos;
        self.play.secs = pos.saturating_sub(self.play.start_offset) as f32 / sr;
        let idx = self.play.timeline.partition_point(|t| t.start <= pos);
        if idx > 0 {
            let tb = &self.play.timeline[idx - 1];
            let exact = tb.tick_at(pos);
            self.play.tick = Some((tb.bar, num::single(exact)));
            let tick = num::whole::<u32>(exact);
            let beat_len = QUARTER * 4 / self.file.song.master[tb.bar].den.max(1) as u32;
            self.play.metro_flash = tick % beat_len < beat_len / 5;
            let beats =
                &self.file.song.tracks[self.cursor.track].bars[tb.bar].voice(self.cursor.voice);
            let mut acc = 0;
            let mut j = 0;
            for (k, b) in beats.iter().enumerate() {
                if acc <= tick {
                    j = k;
                }
                acc += b.ticks();
            }
            let new = Some((tb.bar, j));
            if new != self.play.beat && self.view.follow {
                self.view.scroll_to_cursor = true;
            }
            self.play.beat = new;
        }
        sounding
    }

    // ----- input -----

    /// Shortcuts that work on the start screen too.
    fn handle_global_keys(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() || self.tools.prefs_dlg.is_some() {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = ev
            {
                // Esc does nothing here, as in Guitar Pro 8.
                let b = shortcuts::Binding::of(key, modifiers);
                match shortcuts::find(shortcuts::Place::Home, &b) {
                    Some(shortcuts::Act::New) => self.request(Pending::New),
                    Some(shortcuts::Act::NewChart) => self.request(Pending::NewChart),
                    Some(shortcuts::Act::Open) => self.request(Pending::Open),
                    Some(shortcuts::Act::Browse) => self.back_from_home(),
                    Some(shortcuts::Act::Prefs) => self.open_prefs(),
                    Some(shortcuts::Act::Help) => self.help.guide_open = true,
                    _ => {}
                }
            }
        }
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.demo.screenshot.clone() else {
            return;
        };
        self.demo.frame += 1;
        ctx.request_repaint();
        if self.demo.frame >= 120 && !self.demo.shot_requested {
            self.demo.shot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let shot = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = shot {
            let [w, h] = img.size;
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match image::RgbaImage::from_raw(
                num::fit::<u32>(w),
                num::fit::<u32>(h),
                img.as_raw().to_vec(),
            ) {
                Some(buf) => {
                    if let Err(e) = buf.save(&path) {
                        eprintln!("Couldn't save the screenshot: {e}");
                    }
                }
                None => eprintln!("Screenshot had an unexpected size"),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.demo.frame > 600 {
            eprintln!("Screenshot timed out");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

/// The full location of a file (a path typed or passed in short form is made
/// complete), without Windows' "\\?\" prefix that dialogs don't accept.
fn full_path(p: &std::path::Path) -> PathBuf {
    let full = std::fs::canonicalize(p).unwrap_or_else(|_| {
        std::env::current_dir()
            .map(|d| d.join(p))
            .unwrap_or_else(|_| p.to_path_buf())
    });
    let text = full.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => full,
    }
}

#[cfg(test)]
mod path_tests {
    use super::full_path;

    #[test]
    fn short_paths_become_full_ones() {
        let p = full_path(std::path::Path::new("Cargo.toml"));
        assert!(p.is_absolute());
        assert!(p.parent().map(|d| d.is_dir()).unwrap_or(false));
        assert!(!p.to_string_lossy().starts_with(r"\\?\"));
    }
}
