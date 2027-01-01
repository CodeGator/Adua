//! Tests that drive the whole app through a few frames, the way a person uses
//! it: start on the start screen, make or open a song, then edit it with the
//! keyboard and the menus. They run without a window.

use super::*;
use crate::num;
use egui::{Event, Key, Modifiers, Pos2, RawInput, Rect, Vec2};

struct Rig {
    ctx: egui::Context,
    app: App,
    time: f64,
    /// The window's width.
    width: f32,
}

impl Rig {
    fn new() -> Rig {
        let ctx = egui::Context::default();
        // A normal start, on the start screen.
        let launch = LaunchOptions::default();
        let mut app = App::with_ctx(&ctx, launch);
        app.browse.show = true;
        let mut r = Rig {
            ctx,
            app,
            time: 0.0,
            width: 1440.0,
        };
        r.frame(vec![]);
        r
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(self.width, 900.0),
            )),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.frame_ui(ui));
        // No pixels are drawn here, so the texture updates aren't needed.
        out.textures_delta.clear();
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(vec![]);
        }
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]);
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers,
        }]);
    }
}

/// How far the ribbon pushes everything below it down.
const RIBBON_H: f32 = 98.0;

#[test]
fn a_new_song_can_be_edited_with_the_keyboard() {
    let mut r = Rig::new();
    assert!(r.app.browse.show);
    // Home > New File: a new tab, asking for its first track.
    r.app.request(Pending::New);
    r.frames(2);
    assert!(!r.app.browse.show, "the new song is showing");
    assert_eq!(r.app.open.tabs.len(), 1);
    assert!(
        r.app.tools.add_track.open && r.app.tools.add_track.new_doc,
        "the Add Track window is up"
    );
    // Skip: keep the default track.
    r.app.tools.add_track.open = false;
    r.frames(2);
    let bars = r.app.doc.song.bar_count();
    r.key(Key::Insert, Modifiers::COMMAND);
    assert_eq!(
        r.app.doc.song.bar_count(),
        bars + 1,
        "Ctrl+Ins inserts a bar"
    );
    // Typing a fret number puts a note on the cursor's beat.
    r.frame(vec![
        Event::Key {
            key: Key::Num3,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
        Event::Text("3".into()),
    ]);
    r.frame(vec![Event::Key {
        key: Key::Num3,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    r.frames(2);
    let notes: usize = r.app.doc.song.tracks[0]
        .bars
        .iter()
        .flat_map(|b| b.beats.iter())
        .map(|b| b.notes.len())
        .sum();
    assert!(notes > 0, "a note was added");
}

#[test]
fn creating_the_first_track_leaves_nothing_blocking_the_editing() {
    let mut r = Rig::new();
    r.app.request(Pending::New);
    r.frames(2);
    // Create: pick a bass.
    r.app.tools.add_track.choose(Instrument::Bass);
    let t = r.app.tools.add_track.build();
    r.app.tools.add_track.open = false;
    r.app.doc.song.tracks = vec![t];
    r.app.doc.song.normalize();
    r.frames(2);
    assert!(!r.app.dialog_open(), "no window is left open");
    assert!(r.app.pending.is_none());
    let bars = r.app.doc.song.bar_count();
    r.key(Key::Insert, Modifiers::COMMAND);
    assert_eq!(r.app.doc.song.bar_count(), bars + 1);
}

#[test]
fn the_menus_work_while_a_song_is_showing() {
    let mut r = Rig::new();
    r.app.request(Pending::Demo);
    r.frames(3);
    assert!(!r.app.browse.show);
    // The menu bar is not greyed out: it is greyed only on the start screen.
    assert!(!r.app.browse.show);
    let bars = r.app.doc.song.bar_count();
    // The Bar menu's Insert Bar does what the keyboard shortcut does.
    r.app.insert_bar(r.app.doc.cursor.bar);
    assert_eq!(r.app.doc.song.bar_count(), bars + 1);
    // Back to the start screen and into the song again through its tab.
    r.app.browse.show = true;
    r.frames(2);
    r.app.switch_to(0);
    r.frames(2);
    assert!(!r.app.browse.show);
    r.key(Key::Insert, Modifiers::COMMAND);
    assert_eq!(r.app.doc.song.bar_count(), bars + 2);
}

#[test]
fn opening_a_second_song_from_the_start_screen_keeps_both_editable() {
    let mut r = Rig::new();
    r.app.request(Pending::Demo);
    r.frames(2);
    r.app.browse.show = true;
    r.frames(2);
    r.app.request(Pending::Template(3));
    r.frames(2);
    assert_eq!(r.app.open.tabs.len(), 2);
    assert!(!r.app.browse.show);
    let bars = r.app.doc.song.bar_count();
    r.key(Key::Insert, Modifiers::COMMAND);
    assert_eq!(
        r.app.doc.song.bar_count(),
        bars + 1,
        "the new tab is editable"
    );
    r.app.switch_to(0);
    r.frames(2);
    let first_bars = r.app.doc.song.bar_count();
    r.key(Key::Insert, Modifiers::COMMAND);
    assert_eq!(
        r.app.doc.song.bar_count(),
        first_bars + 1,
        "so is the first tab"
    );
}

impl Rig {
    fn click(&mut self, x: f32, y: f32) {
        let pos = Pos2::new(x, y);
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        self.frame(vec![Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        self.frames(2);
    }

    /// Clicks Insert on the Bar tab of the ribbon.
    fn click_insert_bar(&mut self) {
        self.click(169.0, 17.0);
        self.click(40.0, 66.0);
    }
}

fn type_digit(r: &mut Rig, key: Key, text: &str) {
    r.frame(vec![
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
        Event::Text(text.into()),
    ]);
    r.frame(vec![Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    r.frames(2);
}

fn note_count(r: &Rig) -> usize {
    r.app
        .doc
        .song
        .tracks
        .iter()
        .flat_map(|t| t.bars.iter())
        .flat_map(|b| b.beats.iter())
        .map(|b| b.notes.len())
        .sum()
}

#[test]
fn clicking_skip_in_the_add_track_window_leaves_the_song_editable() {
    let mut r = Rig::new();
    r.app.request(Pending::New);
    r.frames(3);
    assert!(r.app.tools.add_track.open);
    r.click(893.0, 693.0);
    assert!(!r.app.tools.add_track.open, "Skip closed the window");
    assert!(!r.app.browse.show && r.app.pending.is_none());
    assert!(!r.app.dialog_open(), "nothing else is open");
    let n = note_count(&r);
    type_digit(&mut r, Key::Num3, "3");
    assert!(note_count(&r) > n, "typing a fret number adds a note");
    let bars = r.app.doc.song.bar_count();
    r.key(Key::Insert, Modifiers::COMMAND);
    assert_eq!(r.app.doc.song.bar_count(), bars + 1);
}

#[test]
fn clicking_create_in_the_add_track_window_adds_that_track_and_leaves_the_song_editable() {
    let mut r = Rig::new();
    r.app.request(Pending::New);
    r.frames(3);
    // Keyboards, then Create.
    r.click(611.0, 288.0);
    assert_eq!(r.app.tools.add_track.kind, InstrumentType::Keyboard);
    r.click(827.0, 693.0 - 18.0);
    assert!(!r.app.tools.add_track.open, "Create closed the window");
    assert_eq!(r.app.doc.song.tracks.len(), 1);
    assert_eq!(r.app.doc.song.tracks[0].instrument, Instrument::Piano);
    assert!(!r.app.dialog_open());
    let bars = r.app.doc.song.bar_count();
    r.key(Key::Insert, Modifiers::COMMAND);
    assert_eq!(r.app.doc.song.bar_count(), bars + 1);
}

#[test]
fn the_bar_tab_inserts_a_bar() {
    let mut r = Rig::new();
    r.app.request(Pending::Demo);
    r.frames(3);
    let bars = r.app.doc.song.bar_count();
    r.click_insert_bar();
    assert_eq!(
        r.app.doc.song.bar_count(),
        bars + 1,
        "Bar > Insert inserted a bar"
    );
}

#[test]
fn the_song_tabs_are_greyed_only_on_the_start_screen() {
    let mut r = Rig::new();
    r.app.request(Pending::Demo);
    r.frames(3);
    r.app.browse.show = true;
    r.frames(2);
    let bars = r.app.doc.song.bar_count();
    r.click_insert_bar();
    assert_eq!(
        r.app.doc.song.bar_count(),
        bars,
        "on the start screen the Bar tab does nothing"
    );
    r.app.switch_to(0);
    r.frames(2);
    r.click_insert_bar();
    assert_eq!(
        r.app.doc.song.bar_count(),
        bars + 1,
        "after returning to the song the Bar tab works"
    );
}

#[test]
fn the_keyboard_is_free_again_after_typing_in_the_add_track_window() {
    let mut r = Rig::new();
    r.app.request(Pending::New);
    r.frames(3);
    // Click into the track name box and type a name.
    r.click(688.0, 550.0);
    assert!(
        r.ctx.egui_wants_keyboard_input(),
        "the name box has the keyboard"
    );
    r.frame(vec![Event::Text("Lead".into())]);
    r.frames(2);
    // Create.
    r.click(827.0, 693.0);
    assert!(!r.app.tools.add_track.open);
    r.frames(3);
    let n = note_count(&r);
    type_digit(&mut r, Key::Num3, "3");
    assert!(note_count(&r) > n, "typing a fret number adds a note");
    let bars = r.app.doc.song.bar_count();
    r.key(Key::Insert, Modifiers::COMMAND);
    assert_eq!(r.app.doc.song.bar_count(), bars + 1);
}

#[test]
fn a_score_opened_after_a_chord_chart_is_fully_editable() {
    let mut r = Rig::new();
    r.app.request(Pending::NewChart);
    r.frames(3);
    assert!(r.app.doc.chart.is_some());
    // Home, then a score from the start screen.
    r.app.browse.show = true;
    r.frames(2);
    r.app.request(Pending::Demo);
    r.frames(3);
    assert!(
        r.app.doc.chart.is_none(),
        "the score is showing, not the chart"
    );
    assert!(!r.app.browse.show && r.app.pending.is_none() && !r.app.dialog_open());
    let bars = r.app.doc.song.bar_count();
    r.click_insert_bar();
    assert_eq!(
        r.app.doc.song.bar_count(),
        bars + 1,
        "the score's Bar tab works"
    );
    let n = note_count(&r);
    type_digit(&mut r, Key::Num3, "3");
    assert!(note_count(&r) > n);
    // And back to the chart and the score again by their tabs.
    r.app.switch_to(0);
    r.frames(2);
    assert!(r.app.doc.chart.is_some());
    r.app.switch_to(1);
    r.frames(2);
    assert!(r.app.doc.chart.is_none());
    let bars = r.app.doc.song.bar_count();
    r.key(Key::Insert, Modifiers::COMMAND);
    assert_eq!(r.app.doc.song.bar_count(), bars + 1);
}

#[test]
fn suggested_chords_are_used_only_when_accepted_and_one_undo_takes_them_back() {
    let mut r = Rig::new();
    r.app.request(Pending::NewChart);
    r.frames(3);
    // With no Claude provider switched on there is nothing to open.
    r.app.prefs.claude_code_on = false;
    r.app.prefs.claude_on = false;
    r.app.prefs.ollama_on = true;
    let st = r.app.doc.chart.as_mut().unwrap();
    st.sel = 0;
    st.doc.sections[0].kind = crate::chart::Kind::Verse;
    st.doc.sections[0].text = "[G]Out along the river".into();
    r.frames(2);
    r.app.open_suggest_chords();
    assert!(
        r.app.doc.chart.as_ref().unwrap().suggest.is_none(),
        "Ollama isn't asked for chords"
    );
    r.app.prefs.claude_code_on = true;
    r.app.open_suggest_chords();
    let text = |r: &Rig| {
        r.app.doc.chart.as_ref().unwrap().doc.sections[0]
            .text
            .clone()
    };
    let dlg = r
        .app
        .doc
        .chart
        .as_mut()
        .unwrap()
        .suggest
        .as_mut()
        .expect("the window opens");
    dlg.reply = Some("[C]Out along the [D]river".into());
    r.frames(3);
    assert_eq!(
        text(&r),
        "[G]Out along the river",
        "showing a suggestion changes nothing"
    );
    let steps = r.app.doc.chart.as_ref().unwrap().undo.len();
    r.app
        .doc
        .chart
        .as_mut()
        .unwrap()
        .suggest
        .as_mut()
        .unwrap()
        .accept = true;
    r.frames(3);
    assert_eq!(text(&r), "[C]Out along the [D]river");
    assert!(
        r.app.doc.chart.as_ref().unwrap().suggest.is_none(),
        "the window closes"
    );
    assert!(r.app.doc.dirty);
    assert_eq!(
        r.app.doc.chart.as_ref().unwrap().undo.len(),
        steps + 1,
        "one undo step"
    );
    r.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(text(&r), "[G]Out along the river");
    // Escape closes it without a change.
    r.app.open_suggest_chords();
    r.frames(2);
    r.key(Key::Escape, Modifiers::NONE);
    assert!(r.app.doc.chart.as_ref().unwrap().suggest.is_none());
}

#[test]
fn closing_the_add_track_window_with_cancel_leaves_the_other_tabs_editable() {
    let mut r = Rig::new();
    r.app.request(Pending::Demo);
    r.frames(2);
    r.app.browse.show = true;
    r.frames(2);
    r.app.request(Pending::New);
    r.frames(3);
    assert!(r.app.tools.add_track.open);
    // Cancel: the new document is discarded and the first song is showing again.
    r.click(957.0, 693.0);
    assert!(!r.app.tools.add_track.open);
    assert_eq!(r.app.open.tabs.len(), 1);
    assert!(!r.app.browse.show && r.app.pending.is_none());
    let bars = r.app.doc.song.bar_count();
    r.key(Key::Insert, Modifiers::COMMAND);
    assert_eq!(r.app.doc.song.bar_count(), bars + 1);
}

fn press(r: &mut Rig, key: Key, modifiers: Modifiers) {
    r.key(key, modifiers);
    r.frames(1);
}

fn text(r: &mut Rig, t: &str) {
    r.frame(vec![Event::Text(t.into())]);
    r.frames(1);
}

/// A new song with one note (fret 3) under the cursor.
fn song_with_a_note() -> Rig {
    let mut r = Rig::new();
    r.app.request(Pending::New);
    r.frames(3);
    r.app.tools.add_track.open = false;
    r.frames(2);
    type_digit(&mut r, Key::Num3, "3");
    // Back onto the note.
    r.key(Key::ArrowLeft, Modifiers::NONE);
    r.frames(1);
    assert!(!r.app.cur_beat().is_rest(), "the cursor is on a note");
    r
}

const CA: Modifiers = Modifiers {
    alt: true,
    ctrl: true,
    shift: false,
    mac_cmd: false,
    command: true,
};
const AS: Modifiers = Modifiers {
    alt: true,
    ctrl: false,
    shift: true,
    mac_cmd: false,
    command: false,
};
const CS: Modifiers = Modifiers {
    alt: false,
    ctrl: true,
    shift: true,
    mac_cmd: false,
    command: true,
};

#[test]
fn guitar_pro_8_effect_keys_toggle_their_effects() {
    let mut r = song_with_a_note();
    press(&mut r, Key::H, Modifiers::SHIFT);
    assert!(r.app.cur_beat().notes[0].fx.legato, "Shift+H is legato");
    assert!(!r.app.cur_beat().notes[0].hammer, "not hammer-on");
    press(&mut r, Key::I, Modifiers::SHIFT);
    assert!(r.app.cur_beat().fx.barre > 0, "Shift+I is a barre");
    press(&mut r, Key::I, Modifiers::SHIFT);
    assert_eq!(r.app.cur_beat().fx.barre, 0);
    press(&mut r, Key::R, Modifiers::SHIFT);
    assert!(r.app.cur_beat().fx.rasgueado, "Shift+R is rasgueado");
    text(&mut r, "@");
    assert!(r.app.cur_beat().fx.timer, "@ is a timer");
    text(&mut r, ">");
    assert!(r.app.cur_beat().fx.fade_out, "> is fade out");
    text(&mut r, "<");
    assert!(
        r.app.cur_beat().fade_in && !r.app.cur_beat().fx.fade_out,
        "< is fade in"
    );
    press(&mut r, Key::Period, AS);
    assert!(r.app.cur_beat().fx.swell, "Alt+Shift+. is a volume swell");
    press(&mut r, Key::W, Modifiers::NONE);
    assert_eq!(
        r.app.cur_beat().fx.bridge_vibrato,
        1,
        "W is a slight tremolo-bar vibrato"
    );
    press(&mut r, Key::W, CA);
    assert_eq!(
        r.app.cur_beat().fx.bridge_vibrato,
        2,
        "Ctrl+Alt+W is a wide one"
    );
    press(&mut r, Key::V, CA);
    assert!(r.app.cur_beat().fx.whammy, "Ctrl+Alt+V is the tremolo bar");
    press(&mut r, Key::O, CA);
    assert_eq!(r.app.cur_beat().fx.wah, 1, "Ctrl+Alt+O is wah open");
    press(&mut r, Key::C, CA);
    assert_eq!(r.app.cur_beat().fx.wah, 2, "Ctrl+Alt+C is wah closed");
    text(&mut r, "(");
    assert!(
        r.app.cur_beat().notes[0].fx.lh_tap,
        "( is left-hand tapping"
    );
    press(&mut r, Key::G, CA);
    assert!(
        r.app.cur_beat().fx.grace_on_beat && r.app.cur_beat().notes[0].grace.is_some(),
        "Ctrl+Alt+G is a grace note on the beat"
    );
}

#[test]
fn guitar_pro_8_bar_keys() {
    let mut r = song_with_a_note();
    press(&mut r, Key::L, AS);
    assert!(
        r.app.doc.song.master[r.app.doc.cursor.bar].free_time,
        "Alt+Shift+L is free time"
    );
    text(&mut r, "%");
    assert_eq!(
        r.app.doc.song.tracks[0].bars[r.app.doc.cursor.bar].simile,
        Simile::One,
        "% repeats the previous bar"
    );
    press(&mut r, Key::Num5, CS);
    assert_eq!(
        r.app.doc.song.tracks[0].bars[r.app.doc.cursor.bar].simile,
        Simile::Two,
        "Ctrl+% repeats the two previous bars"
    );
    // Ctrl+Shift+D / U ask about an arpeggio (the note is on the beat after a few presses: put it back).
    r.app.doc.song.tracks[0].bars[r.app.doc.cursor.bar].simile = Simile::None;
    press(&mut r, Key::D, CS);
    assert_eq!(r.app.pop.which, Some(popups::Popup::ArpeggioDown));
    r.app.pop.which = None;
    press(&mut r, Key::U, CS);
    assert_eq!(r.app.pop.which, Some(popups::Popup::ArpeggioUp));
    r.app.pop.which = None;
    // Shift+S: the scale diagram.
    press(&mut r, Key::S, Modifiers::SHIFT);
    assert!(
        r.app.tools.chord_scales.open && r.app.tools.chord_scales.mode == chordscales::Mode::Scales
    );
}

#[test]
fn ctrl_alt_arrows_move_the_note_on_the_staff() {
    let mut r = song_with_a_note();
    let fret = r.app.cur_beat().notes[0].fret;
    press(&mut r, Key::ArrowUp, CA);
    let up = r.app.cur_beat().notes[0].fret;
    assert!(
        up > fret && up - fret <= 2,
        "the note moved up to the next staff position ({fret} to {up})"
    );
    press(&mut r, Key::ArrowDown, CA);
    press(&mut r, Key::ArrowDown, CA);
    assert!(r.app.cur_beat().notes[0].fret < up);
}

#[test]
fn close_all_asks_about_each_file_with_changes() {
    let mut r = Rig::new();
    r.app.request(Pending::Demo);
    r.frames(2);
    r.app.doc.dirty = true;
    r.app.browse.show = true;
    r.frames(2);
    r.app.request(Pending::Template(3));
    r.frames(2);
    r.app.doc.dirty = true;
    r.frames(1);
    assert_eq!(r.app.open.tabs.len(), 2);
    assert_eq!(r.app.dirty_count(), 2);
    // Ctrl+Shift+W, then Cancel at the first question: nothing is closed.
    super::notice::answer_next(&[super::notice::Unsaved::Cancel]);
    press(&mut r, Key::W, CS);
    r.frames(2);
    assert!(r.app.pending.is_none());
    assert_eq!(
        r.app.open.tabs.len(),
        2,
        "nothing is closed when the question is cancelled"
    );
    // Again, answering Don't save for each of the two files.
    super::notice::answer_next(&[
        super::notice::Unsaved::DontSave,
        super::notice::Unsaved::DontSave,
    ]);
    press(&mut r, Key::W, CS);
    r.frames(4);
    assert!(
        r.app.open.tabs.is_empty() && r.app.browse.show,
        "every file is closed and the start screen shows"
    );
}

#[test]
fn the_star_key_toggles_a_dot_on_a_note_or_a_rest() {
    let mut r = song_with_a_note();
    assert!(!r.app.cur_beat().dotted);
    text(&mut r, "*");
    assert!(r.app.cur_beat().dotted, "* dots the note");
    text(&mut r, "*");
    assert!(!r.app.cur_beat().dotted, "* again takes the dot off");
    // A rest too: move to the next beat (an empty one) and star it.
    r.key(Key::ArrowRight, Modifiers::NONE);
    r.frames(1);
    assert!(r.app.cur_beat().is_rest());
    text(&mut r, "*");
    assert!(r.app.cur_beat().dotted, "* dots the rest");
    // It is the same dot as the period key: the period takes it off.
    press(&mut r, Key::Period, Modifiers::NONE);
    assert!(!r.app.cur_beat().dotted);
    // A double dot is replaced by a single one.
    r.app.beat_edit(|b| b.double_dot = true);
    text(&mut r, "*");
    assert!(r.app.cur_beat().dotted && !r.app.cur_beat().double_dot);
}

#[test]
fn the_update_window_shows_each_answer_and_closes_with_escape() {
    use super::update::Outcome;
    let mut r = song_with_a_note();
    for o in [
        Outcome::UpToDate {
            latest: "0.4.0".into(),
        },
        Outcome::Newer {
            latest: "9.9.9".into(),
            url: "https://github.com/CodeGator/Adua/releases".into(),
            notes: "Notes".into(),
            package: None,
        },
        Outcome::NoReleases,
        Outcome::Failed("Couldn't reach GitHub.".into()),
    ] {
        r.app.show_update_outcome(o);
        r.frames(2);
        assert!(r.app.help.update.open);
        r.key(Key::Escape, Modifiers::NONE);
        r.frames(2);
        assert!(!r.app.help.update.open);
    }
}

// ----- shortcuts chosen by the person (Preferences > Shortcuts) -----

#[test]
fn a_changed_shortcut_runs_and_the_old_key_is_free() {
    use super::shortcuts::{Act, Binding, keymap, set_keymap};
    let mut r = song_with_a_note();
    let mut km = keymap();
    km.set(Act::Rest, vec![Binding::of(Key::Q, Modifiers::NONE)]);
    set_keymap(km);
    press(&mut r, Key::R, Modifiers::NONE);
    assert!(!r.app.cur_beat().is_rest(), "R does nothing now");
    press(&mut r, Key::Q, Modifiers::NONE);
    assert!(r.app.cur_beat().is_rest(), "Q makes a rest");
    assert_eq!(
        super::shortcuts::sc(Act::Rest),
        "Q",
        "the menus show the new key"
    );
}

#[test]
fn shift_period_is_a_fade_out_only() {
    let mut r = song_with_a_note();
    // A keyboard sends the key and the symbol it types in the same frame.
    r.frame(vec![
        Event::Key {
            key: Key::Period,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::SHIFT,
        },
        Event::Text(">".into()),
    ]);
    r.frames(1);
    assert!(r.app.cur_beat().fx.fade_out, "> is a fade out");
    assert!(!r.app.cur_beat().dotted, "and not a dot as well");
}

#[test]
fn ctrl_b_shows_the_start_screen() {
    let mut r = song_with_a_note();
    press(&mut r, Key::B, Modifiers::COMMAND);
    assert!(r.app.browse.show, "Ctrl+B is Browse, as the File menu says");
    press(&mut r, Key::B, Modifiers::COMMAND);
    assert!(!r.app.browse.show, "Ctrl+B again goes back to the song");
}

/// Where the start screen's "Back" link was drawn, if it was.
fn back_link_at(r: &Rig) -> Option<Rect> {
    r.ctx
        .read_response(egui::Id::new("home-back"))
        .map(|resp| resp.rect)
}

#[test]
fn back_on_the_start_screen_returns_to_the_open_score_or_chart() {
    // With nothing open there is no link, and Ctrl+B stays on the start screen.
    let mut r = Rig::new();
    r.frames(2);
    assert!(back_link_at(&r).is_none());
    press(&mut r, Key::B, Modifiers::COMMAND);
    assert!(r.app.browse.show);
    // Esc does nothing there.
    press(&mut r, Key::Escape, Modifiers::NONE);
    r.frames(2);
    assert!(r.app.browse.show && r.app.open.tabs.is_empty());
    // A chord chart: Ctrl+B shows the start screen, and the link goes back to the chart.
    r.app.request(Pending::NewChart);
    r.frames(3);
    press(&mut r, Key::B, Modifiers::COMMAND);
    r.frames(2);
    assert!(r.app.browse.show);
    let at = back_link_at(&r).expect("the Back link").center();
    r.click(at.x, at.y);
    r.frames(2);
    assert!(!r.app.browse.show && r.app.doc.chart.is_some());
    // Nor does Esc leave the start screen with a file open.
    press(&mut r, Key::B, Modifiers::COMMAND);
    press(&mut r, Key::Escape, Modifiers::NONE);
    assert!(r.app.browse.show);
    // A score opened next is the one gone back to.
    r.app.request(Pending::Demo);
    r.frames(2);
    press(&mut r, Key::B, Modifiers::COMMAND);
    r.frames(2);
    let at = back_link_at(&r).expect("the Back link").center();
    r.click(at.x, at.y);
    r.frames(2);
    assert!(!r.app.browse.show && r.app.doc.chart.is_none());
    assert_eq!((r.app.open.tabs.len(), r.app.open.active), (2, 1));
}

#[test]
fn preferences_record_a_new_shortcut() {
    use super::shortcuts::{Act, sc};
    let mut r = song_with_a_note();
    press(&mut r, Key::Comma, Modifiers::COMMAND);
    assert!(r.app.tools.prefs_dlg.is_some(), "Ctrl+, opens Preferences");
    // Change, then Ctrl+Alt+B: Bend gets it, and the score doesn't see the key.
    r.app.tools.prefs_dlg.as_mut().unwrap().page = super::prefs::Page::Shortcuts;
    r.app.tools.prefs_dlg.as_mut().unwrap().recording = Some((Act::Bend, false));
    let before = r.app.doc.song.clone();
    press(&mut r, Key::B, CA);
    assert_eq!(sc(Act::Bend), "Ctrl+Alt+B");
    assert!(
        r.app.prefs.shortcuts.contains_key("Bend"),
        "kept in the preferences"
    );
    assert!(
        r.app.doc.song == before && r.app.pop.which.is_none(),
        "the key went to Preferences only"
    );
    // A key another action uses is asked about first: R is Rest.
    r.app.tools.prefs_dlg.as_mut().unwrap().recording = Some((Act::Bend, false));
    press(&mut r, Key::R, Modifiers::NONE);
    assert!(
        r.app.tools.prefs_dlg.as_ref().unwrap().clash.is_some(),
        "R is taken by Rest"
    );
    assert_eq!(sc(Act::Rest), "R", "nothing changed yet");
    // Esc while recording cancels and keeps the window open.
    r.app.tools.prefs_dlg.as_mut().unwrap().clash = None;
    r.app.tools.prefs_dlg.as_mut().unwrap().recording = Some((Act::Bend, false));
    press(&mut r, Key::Escape, Modifiers::NONE);
    assert!(
        r.app
            .tools
            .prefs_dlg
            .as_ref()
            .is_some_and(|d| d.recording.is_none()),
        "Esc cancels, the window stays"
    );
    assert_eq!(sc(Act::Bend), "Ctrl+Alt+B");
}

#[test]
fn the_chord_window_names_a_chord_and_shows_its_diagram_on_an_empty_beat() {
    let mut r = song_with_a_note();
    r.key(Key::ArrowRight, Modifiers::NONE);
    r.frames(1);
    assert!(r.app.cur_beat().is_rest());
    r.app.open_chord_tool();
    r.frames(2);
    assert!(r.app.tools.chord_open);
    // Starts on C, with fingerings to choose from.
    assert_eq!(r.app.tools.chord_ed.name, "C");
    assert!(r.app.tools.chord_ed.frets().is_some());
    // Typing a name moves the controls and the fingerings follow.
    r.app.tools.chord_ed.name = "Am7".into();
    r.app.tools.chord_ed.read_name();
    r.frames(2);
    assert_eq!(r.app.tools.chord_ed.sel.name().as_deref(), Some("Am7"));
    let ed = r.app.tools.chord_ed.clone();
    r.app.apply_chord(&ed, false);
    r.frames(2);
    let b = r.app.cur_beat();
    assert_eq!(b.chord.as_deref(), Some("Am7"));
    assert!(b.chord_frets.is_some());
    // The diagram is switched on by the "Display diagram" option, and works without notes.
    r.app.tools.chord_open = false;
    r.app.open_chord_tool();
    r.frames(2);
    r.app.tools.chord_ed.show_diagram = true;
    r.app.tools.chord_ed.show_name = false;
    let ed = r.app.tools.chord_ed.clone();
    r.app.apply_chord(&ed, false);
    r.frames(2);
    let b = r.app.cur_beat();
    assert!(b.has_diagram() && b.chord_name_hidden && b.is_rest());
    let frets = b.diagram_frets(6);
    assert!(frets.iter().flatten().count() >= 4, "{frets:?}");
    // Deleting takes it all off.
    r.app.open_chord_tool();
    let ed = r.app.tools.chord_ed.clone();
    r.app.apply_chord(&ed, true);
    r.frames(1);
    let b = r.app.cur_beat();
    assert!(b.chord.is_none() && b.chord_frets.is_none() && !b.chord_diagram);
}

#[test]
fn sharps_and_flats_change_the_note_and_leave_the_key_signature_alone() {
    let mut r = song_with_a_note();
    let key = r.app.doc.song.master[r.app.doc.cursor.bar].key;
    let pitch = |r: &Rig| {
        let b = r.app.cur_beat();
        r.app.tr().pitch(&b.notes[0]) as i32
    };
    let alter = |r: &Rig| {
        let b = r.app.cur_beat().clone();
        crate::score::written_alter(r.app.tr(), r.app.tr().clef(), &b, key, &b.notes[0]).unwrap()
    };
    let (p0, a0) = (pitch(&r), alter(&r) as i32);
    let natural = p0 - a0;
    r.app.set_accidental(1);
    r.frames(1);
    assert_eq!(pitch(&r), natural + 1, "a sharp raises the note to sharp");
    assert_eq!(alter(&r), 1);
    assert_eq!(r.app.cur_beat().notes[0].spell, 1);
    // Asking again changes nothing.
    r.app.set_accidental(1);
    assert_eq!(pitch(&r), natural + 1);
    r.app.set_accidental(-1);
    r.frames(1);
    assert_eq!(pitch(&r), natural - 1, "a flat lowers it to flat");
    assert_eq!(alter(&r), -1);
    r.app.set_accidental(0);
    r.frames(1);
    assert_eq!(pitch(&r), natural);
    assert_eq!(alter(&r), 0);
    assert_eq!(
        r.app.doc.song.master[r.app.doc.cursor.bar].key, key,
        "the key signature is never touched"
    );
    assert!(r.app.doc.song.master.iter().all(|m| m.key == key));
    // The whole thing can be undone.
    r.app.set_accidental(1);
    r.app.do_undo();
    assert_eq!(pitch(&r), natural);
}

#[test]
fn swapping_the_accidental_keeps_the_pitch_and_flips_the_sign() {
    let mut r = song_with_a_note();
    let key = r.app.doc.song.master[r.app.doc.cursor.bar].key;
    let read = |r: &Rig| {
        let b = r.app.cur_beat().clone();
        let n = &b.notes[0];
        (
            r.app.tr().pitch(n) as i32,
            n.fret,
            crate::score::written_alter(r.app.tr(), r.app.tr().clef(), &b, key, n).unwrap(),
        )
    };
    r.app.set_accidental(1);
    r.frames(1);
    let (pitch, fret, alter) = read(&r);
    assert_eq!(alter, 1);
    r.app.swap_accidental();
    r.frames(1);
    assert_eq!(
        read(&r),
        (pitch, fret, -1),
        "same pitch and fret, written as a flat"
    );
    r.app.swap_accidental();
    r.frames(1);
    assert_eq!(read(&r), (pitch, fret, 1), "and back to a sharp");
    // A natural note has no other spelling and is left alone.
    r.app.set_accidental(0);
    r.frames(1);
    let natural = read(&r);
    r.app.swap_accidental();
    r.frames(1);
    assert_eq!(read(&r), natural);
    // One undo puts the previous spelling back.
    r.app.set_accidental(1);
    r.app.swap_accidental();
    r.app.do_undo();
    assert_eq!(read(&r).2, 1);
}

#[test]
fn double_sharps_and_flats_move_the_note_two_semitones_on_the_same_line() {
    let mut r = song_with_a_note();
    let key = r.app.doc.song.master[r.app.doc.cursor.bar].key;
    let read = |r: &Rig| {
        let b = r.app.cur_beat().clone();
        let n = &b.notes[0];
        (
            r.app.tr().pitch(n) as i32,
            crate::score::written_alter(r.app.tr(), r.app.tr().clef(), &b, key, n).unwrap(),
            crate::score::written_name(r.app.tr(), r.app.tr().clef(), &b, key, n),
        )
    };
    r.app.set_accidental(0);
    r.frames(1);
    let (natural, a, name) = read(&r);
    assert_eq!(a, 0);
    r.app.set_accidental(2);
    r.frames(1);
    let (p, a, dname) = read(&r);
    assert_eq!((p, a), (natural + 2, 2), "double sharp: two semitones up");
    assert_eq!(
        dname,
        format!("{}\u{1D12A}{}", &name[..1], &name[1..]),
        "same letter, written with a double sharp"
    );
    assert_eq!(r.app.cur_beat().notes[0].spell, 4);
    r.app.set_accidental(-2);
    r.frames(1);
    let (p, a, _) = read(&r);
    assert_eq!((p, a), (natural - 2, -2), "double flat: two semitones down");
    assert_eq!(r.app.cur_beat().notes[0].spell, 3);
    // Back to a single sign and to natural.
    r.app.set_accidental(1);
    assert_eq!(read(&r).0, natural + 1);
    r.app.set_accidental(0);
    assert_eq!(read(&r).0, natural);
    // Undo puts the double sign back.
    r.app.set_accidental(2);
    r.app.set_accidental(0);
    r.app.do_undo();
    assert_eq!(read(&r).1, 2);
}

#[test]
fn a_refusal_is_a_warning_box_and_a_failure_is_an_error_box() {
    let mut r = song_with_a_note();
    super::notice::take_shown();
    // Refusal: the only track can't be removed.
    r.app.doc.song.tracks.truncate(1);
    r.app.remove_track();
    assert_eq!(
        super::notice::take_shown(),
        vec![("warning", "A song needs at least one track.".to_string())]
    );
    assert_eq!(r.app.status, "A song needs at least one track.");
    // A file that has gone: it says so, and is dropped from the recent files.
    r.app
        .open_path(std::path::PathBuf::from("Z:/no/such/file.gp"));
    let shown = super::notice::take_shown();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].0, "error");
    assert!(
        shown[0].1.starts_with("That file is no longer there"),
        "{}",
        shown[0].1
    );
    // Failure: a file that is there but can't be read.
    let bad = std::env::temp_dir().join(format!("gc-bad-{}.gp", std::process::id()));
    std::fs::write(&bad, b"this is not a Guitar Pro file").unwrap();
    r.app.open_path(bad.clone());
    r.app.finish_job();
    let shown = super::notice::take_shown();
    let _ = std::fs::remove_file(&bad);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].0, "error");
    assert!(
        shown[0].1.starts_with("Couldn't open the file"),
        "{}",
        shown[0].1
    );
}

#[test]
fn a_song_opens_off_the_window_s_thread_and_keys_wait() {
    let mut r = Rig::new();
    let file = std::env::temp_dir().join(format!("adua-flow-job-{}.gp", std::process::id()));
    crate::fileio::save_song(&crate::model::Song::demo(), &file).unwrap();
    r.app.open_path(file.clone());
    assert!(r.app.job.is_some() && r.app.browse.show, "not read yet");
    // A second file waits its turn.
    r.app.open_path(file.clone());
    assert_eq!(r.app.status, "Wait for what is under way to finish.");
    r.app.finish_job();
    r.frames(2);
    assert!(!r.app.browse.show);
    assert_eq!(
        r.app.doc.path.as_ref().and_then(|p| p.file_name()),
        file.file_name()
    );
    // While a job runs, keys do nothing, and closing waits for one that is writing.
    let (go, wait) = std::sync::mpsc::channel::<()>();
    r.app
        .start_job("Exporting", super::jobs::Closing::Waits, move || {
            let _ = wait.recv();
            Box::new(|app: &mut App| app.status = "done".into())
        });
    let beat = r.app.doc.cursor.beat;
    r.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(r.app.doc.cursor.beat, beat);
    assert!(r.app.job_holds_close());
    go.send(()).unwrap();
    r.app.finish_job();
    assert_eq!(r.app.status, "done");
    r.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(r.app.doc.cursor.beat, beat + 1);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn a_chordpro_file_opens_as_an_unsaved_chart_and_is_left_alone() {
    let mut r = Rig::new();
    let file = std::env::temp_dir().join(format!("adua-flow-{}.cho", std::process::id()));
    let text = "{title: From Elsewhere}\n{soc}\n[G]Sing it\n{eoc}\n";
    std::fs::write(&file, text).unwrap();
    r.app.open_path(file.clone());
    r.frames(3);
    let chart = r.app.doc.chart.as_ref().expect("a chord chart");
    assert_eq!(chart.doc.title, "From Elsewhere");
    // Saving asks where to write, so the ChordPro file is never written over.
    assert_eq!((r.app.doc.path.clone(), r.app.doc.dirty), (None, false));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn stage_mode_turns_pages_with_pedal_keys_and_leaves_with_esc() {
    let mut r = Rig::new();
    r.app.new_chart();
    // Enough words for several screens.
    r.app.doc.chart.as_mut().unwrap().doc.sections[1].text =
        vec!["[G]A line of words to [C]sing"; 80].join("\n");
    r.frames(2);
    let ctx = r.ctx.clone();
    r.app.stage_open_chart(&ctx);
    r.frames(2);
    let page = |r: &Rig| r.app.stage.as_ref().map(|s| s.page);
    assert_eq!(page(&r), Some(0));
    r.key(Key::PageDown, Modifiers::NONE);
    assert_eq!(page(&r), Some(1));
    r.key(Key::Space, Modifiers::NONE);
    assert_eq!(page(&r), Some(2));
    r.key(Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(page(&r), Some(1));
    r.key(Key::Home, Modifiers::NONE);
    assert_eq!(page(&r), Some(0));
    let size = r.app.prefs.stage_text;
    r.key(Key::Plus, Modifiers::NONE);
    assert!(r.app.prefs.stage_text > size);
    r.key(Key::Escape, Modifiers::NONE);
    assert!(
        r.app.stage.is_none() && r.app.doc.chart.is_some(),
        "back on the chart"
    );
}

#[test]
fn midi_switches_are_learned_and_turn_the_pages() {
    let mut r = Rig::new();
    // Preferences waits for a switch; a bank select isn't one.
    r.app.midi.pretend(&[0xB0, 0, 0]);
    r.app.open_prefs();
    let d = r.app.tools.prefs_dlg.as_mut().unwrap();
    (d.page, d.learning) = (super::prefs::Page::Midi, Some(true));
    r.frames(2);
    assert!(
        r.app.prefs.midi_next.is_none()
            && r.app.tools.prefs_dlg.as_ref().unwrap().learning == Some(true)
    );
    r.app.midi.pretend(&[0xB0, 80, 127]);
    r.app.midi.pretend(&[0xB0, 80, 0]);
    r.frames(2);
    assert_eq!(r.app.prefs.midi_next.map(|s| s.control.number), Some(80));
    assert!(r.app.tools.prefs_dlg.as_ref().unwrap().learning.is_none());
    // The other way is a pad that sends a note.
    r.app.tools.prefs_dlg.as_mut().unwrap().learning = Some(false);
    r.app.midi.pretend(&[0x90, 36, 90]);
    r.frames(2);
    assert_eq!(
        r.app.prefs.midi_previous.map(|s| s.control.number),
        Some(36)
    );
    // Esc stops waiting and leaves the window open.
    r.app.tools.prefs_dlg.as_mut().unwrap().learning = Some(false);
    r.key(Key::Escape, Modifiers::NONE);
    assert!(
        r.app
            .tools
            .prefs_dlg
            .as_ref()
            .is_some_and(|d| d.learning.is_none())
    );
    r.key(Key::Escape, Modifiers::NONE);
    assert!(r.app.tools.prefs_dlg.is_none());

    // With a score showing, the pad is not entered as a note.
    r.app.browse.show = false;
    r.app.doc.song = Song::demo();
    r.frames(2);
    let cursor = (r.app.doc.cursor.bar, r.app.doc.cursor.beat);
    r.app.midi.pretend(&[0x90, 36, 90]);
    std::thread::sleep(crate::midi::CHORD_WINDOW * 2);
    r.frames(3);
    assert_eq!(
        (
            (r.app.doc.cursor.bar, r.app.doc.cursor.beat),
            r.app.doc.dirty
        ),
        (cursor, false)
    );

    // In stage mode over that score: one page for each press, and notes played there aren't
    // typed into the score afterwards.
    let mut chart = crate::chart::ChordChart::sample();
    chart.sections[1].text = vec!["[G]A line of words to [C]sing"; 80].join("\n");
    let ctx = r.ctx.clone();
    r.app.start_stage(&ctx, vec![chart]);
    r.frames(2);
    let page = |r: &Rig| r.app.stage.as_ref().map(|s| s.page);
    for (message, now) in [
        ([0xB0, 80, 127], 1),
        ([0xB0, 80, 0], 1),
        ([0xB0, 80, 127], 2),
        ([0x90, 36, 90], 1),
    ] {
        r.app.midi.pretend(&message);
        r.frames(2);
        assert_eq!(page(&r), Some(now), "after {message:?}");
    }
    r.app.midi.pretend(&[0x90, 64, 90]);
    r.frames(1);
    r.key(Key::Escape, Modifiers::NONE);
    std::thread::sleep(crate::midi::CHORD_WINDOW * 2);
    r.frames(3);
    assert!(r.app.stage.is_none());
    assert_eq!(
        (
            (r.app.doc.cursor.bar, r.app.doc.cursor.beat),
            r.app.doc.dirty
        ),
        (cursor, false)
    );
}

#[test]
fn midi_switches_move_through_a_set_list() {
    let mut r = Rig::new();
    let dir = std::env::temp_dir().join(format!("adua-flow-midi-set-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let list = dir.join("Gig.setlist");
    crate::setlist::SetList::default().save(&list).unwrap();
    r.app.open_path(list);
    r.app.add_to_set_list(
        ["One.cho", "Two.cho", "Three.cho"]
            .iter()
            .map(|n| dir.join(n))
            .collect(),
    );
    let switch = |bytes: &[u8]| {
        Some(super::prefs::PageSwitch {
            control: crate::midi::control_message(bytes).unwrap().0,
            every: false,
        })
    };
    r.app.prefs.midi_previous = switch(&[0xC0, 1]);
    r.app.prefs.midi_next = switch(&[0xC0, 2]);
    r.frames(2);
    // It stops at each end.
    for (program, selected) in [(1, 0), (2, 1), (2, 2), (2, 2), (1, 1)] {
        r.app.midi.pretend(&[0xC0, program]);
        r.frames(2);
        assert_eq!(
            r.app.tools.set_list.as_ref().map(|w| w.selected),
            Some(selected),
            "after program {program}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_set_list_plays_its_songs_in_order() {
    let mut r = Rig::new();
    let dir = std::env::temp_dir().join(format!("adua-flow-set-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (one, two) = (dir.join("One.cho"), dir.join("Two.cho"));
    std::fs::write(&one, "{title: One}\n[G]la\n").unwrap();
    std::fs::write(&two, "{title: Two}\n[C]la\n").unwrap();
    let list = dir.join("Gig.setlist");
    crate::setlist::SetList::default().save(&list).unwrap();
    // Opening a set list file shows the window, and songs added are saved at once.
    r.app.open_path(list.clone());
    r.app
        .add_to_set_list(vec![one, two.clone(), dir.join("not a chart.gp")]);
    r.frames(2);
    assert_eq!(crate::setlist::SetList::load(&list).unwrap().songs.len(), 2);
    r.app.tools.set_list.as_mut().unwrap().selected = 0;
    let ctx = r.ctx.clone();
    r.app.start_set_list(&ctx);
    r.frames(2);
    let song = |r: &Rig| {
        r.app
            .stage
            .as_ref()
            .map(|s| (s.songs[s.song].title.clone(), s.ended))
    };
    assert_eq!(song(&r), Some(("One".into(), false)));
    r.key(Key::PageDown, Modifiers::NONE);
    assert_eq!(song(&r), Some(("Two".into(), false)));
    r.key(Key::PageDown, Modifiers::NONE);
    assert_eq!(song(&r), Some(("Two".into(), true)), "the end of the set");
    r.key(Key::PageUp, Modifiers::NONE);
    assert_eq!(song(&r), Some(("One".into(), false)));
    // Esc leaves stage mode and keeps the list open.
    r.key(Key::Escape, Modifiers::NONE);
    assert!(r.app.stage.is_none() && r.app.tools.set_list.is_some());
    // A song that has gone is reported before playing starts.
    super::notice::take_shown();
    std::fs::remove_file(&two).unwrap();
    r.app.start_set_list(&ctx);
    assert!(r.app.stage.is_none());
    assert!(super::notice::take_shown()[0].1.contains("Two"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ear_training_asks_takes_one_answer_and_keeps_score() {
    use super::earui::Given;
    let mut r = Rig::new();
    r.app.open_ear_training();
    r.frames(2);
    assert!(
        r.app.tools.ear.question.is_none(),
        "nothing plays until asked"
    );
    r.app.ear_next();
    r.frames(2);
    let q = r.app.tools.ear.question.expect("a question");
    r.app.tools.ear.answer(Given::Choice(q.answer));
    // A second answer to the same question doesn't count.
    r.app.tools.ear.answer(Given::OtherNote);
    assert_eq!((r.app.tools.ear.right, r.app.tools.ear.asked), (1, 1));
    // The next one answered on the fretboard: the first note again is no answer, the
    // second note is the right one.
    r.app.ear_next();
    let q = r.app.tools.ear.question.unwrap();
    r.app.tools.ear.answer_note(q.root);
    assert_eq!(r.app.tools.ear.given, None);
    r.app.tools.ear.answer_note(q.second());
    assert_eq!((r.app.tools.ear.right, r.app.tools.ear.asked), (2, 2));
    // A note a half step off is counted as the interval it makes.
    r.app.ear_next();
    let q = r.app.tools.ear.question.unwrap();
    r.app.tools.ear.answer_note(q.second() + 1);
    assert_eq!((r.app.tools.ear.right, r.app.tools.ear.asked), (2, 3));
    // Changing what is practised drops the question; Esc closes.
    r.app.tools.ear.kind = crate::ear::Kind::Chords;
    r.app.ear_next();
    r.frames(2);
    assert_eq!(
        r.app.tools.ear.question.map(|q| q.kind),
        Some(crate::ear::Kind::Chords)
    );
    r.key(Key::Escape, Modifiers::NONE);
    assert!(!r.app.tools.ear.open);
}

#[test]
fn the_pitch_trainer_asks_takes_one_answer_and_keeps_score() {
    let mut r = Rig::new();
    r.app.open_ear_training();
    r.app.tools.ear.pitch_tab = true;
    r.frames(2);
    assert!(
        r.app.tools.pitch.question.is_none(),
        "nothing plays until asked"
    );
    r.app.pitch_next();
    r.frames(2);
    let q = r.app.tools.pitch.question.expect("a note");
    // The same note an octave higher is right; a second answer doesn't count.
    r.app.tools.pitch.answer(q + 12);
    r.app.tools.pitch.answer(q + 1);
    assert_eq!((r.app.tools.pitch.right, r.app.tools.pitch.asked), (1, 1));
    r.app.pitch_next();
    let q = r.app.tools.pitch.question.unwrap();
    assert_eq!(r.app.tools.pitch.given, None);
    r.app.tools.pitch.answer(q + 1);
    assert_eq!((r.app.tools.pitch.right, r.app.tools.pitch.asked), (1, 2));
    // Its score is apart from the other tabs', and the window opens on the tab last shown.
    assert_eq!((r.app.tools.ear.right, r.app.tools.ear.asked), (0, 0));
    r.frames(2);
    r.key(Key::Escape, Modifiers::NONE);
    assert!(!r.app.tools.ear.open);
    r.app.open_ear_training();
    assert!(r.app.tools.ear.pitch_tab);
}

#[test]
fn the_user_guide_shows_its_pictures() {
    let mut r = Rig::new();
    r.app.help.guide_open = true;
    r.frames(3);
    assert_eq!(r.app.help.guide_at, "The main screen");
    // Pictures are read as they come into view.
    assert!(r.app.help.guide_pictures.contains_key("readme/editing.png"));
    assert!(!r.app.help.guide_pictures.contains_key("readme/ear.png"));
    // The contents lead to a section.
    r.app.help.guide_goto = Some("Ear training");
    r.frames(60);
    assert_eq!(
        (r.app.help.guide_goto, r.app.help.guide_at),
        (None, "Ear training")
    );
    assert!(r.app.help.guide_pictures.contains_key("readme/ear.png"));
}

#[test]
fn the_sound_changes_window_works_with_the_current_track() {
    let mut r = on_the_demo();
    r.app.tools.sound_changes_open = true;
    // With one sound it says what to do first.
    r.frames(2);
    r.app.edit(|s, t, _, _, _| {
        let k = num::fit::<u8>(s.tracks[t].add_sound(57));
        s.tracks[t].bars[4].sound = Some(k);
    });
    r.frames(2);
    assert!(r.app.tools.sound_changes_open && r.app.doc.song.tracks[0].switches());
    // A change inside a bar is listed and played, and Remove-ing it works through the window's edit.
    r.app
        .edit(|s, t, _, _, _| s.tracks[t].set_change(1, 2, Some(1)));
    r.frames(2);
    assert_eq!(r.app.doc.song.tracks[0].changes(), [(1, 2, 1), (4, 0, 1)]);
    assert_eq!(r.app.doc.song.tracks[0].sound_in(1, 2), 1);
    r.app.do_undo();
    r.app.do_undo();
    assert!(!r.app.doc.song.tracks[0].switches());
    r.key(Key::Escape, Modifiers::NONE);
    assert!(!r.app.tools.sound_changes_open);
}

#[test]
fn a_popped_out_panel_stays_out_until_docked() {
    use super::dock::Pane;
    let mut r = Rig::new();
    r.app.browse.show = false;
    r.frames(2);
    assert!(r.app.panel_shown(Pane::Palette));
    r.app.pop_out(Pane::Palette);
    r.frames(3);
    assert!(
        r.app.layout.popped.contains(&Pane::Palette),
        "it is in a window of its own"
    );
    assert!(
        !super::dock::is_open(&r.app.layout.dock, Pane::Palette),
        "and no longer docked"
    );
    r.app.dock_panel(Pane::Palette);
    r.frames(2);
    assert!(
        super::dock::is_open(&r.app.layout.dock, Pane::Palette) && r.app.layout.popped.is_empty()
    );
}

#[test]
fn pop_out_from_the_tab_menu() {
    use super::dock::Pane;
    use egui::PointerButton;
    let mut r = Rig::new();
    r.app.browse.show = false;
    r.frames(3);
    let at = Pos2::new(50.0, 110.0 + RIBBON_H);
    r.frame(vec![Event::PointerMoved(at)]);
    r.frame(vec![Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed: true,
        modifiers: Modifiers::NONE,
    }]);
    r.frame(vec![Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]);
    r.frames(2);
    // The first item of the menu is under and a little below the pointer.
    for dy in [8.0, 14.0, 20.0] {
        let item = Pos2::new(at.x + 25.0, at.y + dy);
        r.frame(vec![Event::PointerMoved(item)]);
        r.frame(vec![Event::PointerButton {
            pos: item,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        r.frame(vec![Event::PointerButton {
            pos: item,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        r.frames(2);
        if r.app.layout.popped.contains(&Pane::Palette) {
            break;
        }
    }
    assert!(
        r.app.layout.popped.contains(&Pane::Palette),
        "popped: {:?}",
        r.app.layout.popped
    );
}

/// The pitches on the cursor's beat, lowest first.
fn beat_pitches(r: &Rig) -> Vec<u8> {
    let mut p: Vec<u8> = r
        .app
        .cur_beat()
        .notes
        .iter()
        .map(|n| r.app.tr().pitch(n))
        .collect();
    p.sort();
    p
}

/// A band song with the cursor on an empty first beat of its drum track.
fn on_the_drums() -> Rig {
    let mut r = Rig::new();
    r.app.browse.show = false;
    r.app.doc.song = super::home::band_song();
    r.app.doc.cursor.track = 4;
    r.app.doc.cursor.bar = 0;
    r.app.doc.cursor.beat = 0;
    r.app.doc.song.tracks[4].bars[0].beats[0].notes.clear();
    r.frames(3);
    r
}

#[test]
fn clicking_the_drumkit_view_adds_and_removes_a_sound() {
    use super::dock::Pane;
    let mut r = on_the_drums();
    r.app.show_panel(Pane::Drums);
    r.frames(3);
    let node = r.app.layout.dock.find_tab(&Pane::Drums).expect("open").node;
    let pane = r.app.layout.dock.main_surface()[node]
        .rect()
        .expect("drawn");
    // The ninth column of the staff is the second kick (36), after the side strip and clef.
    let (x, y) = (
        pane.left() + 56.0 + 70.0 + 8.5 * 28.0,
        pane.top() + 22.0 + 170.0,
    );
    r.click(x, y);
    assert_eq!(beat_pitches(&r), vec![36]);
    assert_eq!(r.app.status, "Kick (hit) (MIDI 36)");
    // The first column, a snare, joins it.
    r.click(pane.left() + 56.0 + 70.0 + 0.5 * 28.0, y);
    assert_eq!(beat_pitches(&r), vec![36, 38]);
    r.click(x, y);
    assert_eq!(beat_pitches(&r), vec![38]);
    r.app.do_undo();
    assert_eq!(beat_pitches(&r), vec![36, 38]);
}

#[test]
fn clicking_the_drum_kit_adds_and_removes_a_piece() {
    use super::dock::Pane;
    let mut r = on_the_drums();
    r.app.show_panel(Pane::Kit);
    r.frames(3);
    let node = r.app.layout.dock.find_tab(&Pane::Kit).expect("open").node;
    let pane = r.app.layout.dock.main_surface()[node]
        .rect()
        .expect("drawn");
    // The kick is in the middle of the picture, below its centre.
    let tab = 24.0;
    let area = Rect::from_min_max(Pos2::new(pane.left(), pane.top() + tab), pane.max).shrink(4.0);
    let k = (area.width() / 1000.0).min(area.height() / 500.0);
    let at = area.center() + Vec2::new(-5.0, 150.0) * k;
    r.click(at.x, at.y);
    assert_eq!(beat_pitches(&r), vec![36]);
    r.click(at.x, at.y);
    assert!(beat_pitches(&r).is_empty());
}

#[test]
fn number_keys_choose_among_the_drum_sounds_of_a_line() {
    let mut r = on_the_drums();
    assert!(
        r.app.doc.cursor.std.is_some(),
        "drums are edited in the notation"
    );
    // The top line: 1 ride edge, 2 ride middle, 3 ride bell, 4 cowbell.
    r.app.doc.cursor.std = Some(8);
    type_digit(&mut r, Key::Num2, "2");
    assert_eq!(beat_pitches(&r), vec![51]);
    // Another key changes the way the same line is played.
    type_digit(&mut r, Key::Num3, "3");
    assert_eq!(beat_pitches(&r), vec![53]);
    type_digit(&mut r, Key::Num9, "9");
    assert_eq!(beat_pitches(&r), vec![53]);
    assert_eq!(r.app.status, "Keys 1 to 4 choose the sounds on this line.");
    // Another line adds a sound.
    r.app.doc.cursor.std = Some(5);
    type_digit(&mut r, Key::Num3, "3");
    assert_eq!(beat_pitches(&r), vec![53, 91]);
}

#[test]
fn a_beat_holds_eight_drum_sounds() {
    let mut r = on_the_drums();
    for sound in [35, 36, 38, 42, 45, 47, 48, 49] {
        r.app.toggle_drum(sound);
    }
    assert_eq!(beat_pitches(&r).len(), 8);
    r.app.toggle_drum(51);
    assert_eq!(beat_pitches(&r).len(), 8);
    assert_eq!(r.app.status, "A beat holds at most 8 drum sounds.");
}

#[test]
fn views_toggle_on_and_off() {
    use super::dock::Pane;
    let mut r = on_the_drums();
    assert!(!r.app.panel_shown(Pane::Fretboard));
    r.app.toggle_panel(Pane::Fretboard);
    assert!(r.app.panel_shown(Pane::Fretboard));
    r.app.toggle_panel(Pane::Fretboard);
    assert!(!r.app.panel_shown(Pane::Fretboard));
    // The mandolin view waits for a mandolin track.
    assert!(r.app.view_unusable(Pane::Mandolin).is_some());
    r.app.doc.song.tracks[0].set_instrument(crate::model::Instrument::Mandolin);
    assert!(r.app.view_unusable(Pane::Mandolin).is_none());
}

#[test]
fn the_view_key_opens_the_view_that_suits_the_track() {
    use super::dock::Pane;
    let mut r = on_the_drums();
    r.key(Key::F6, Modifiers::COMMAND);
    assert!(r.app.panel_shown(Pane::Drums) && !r.app.panel_shown(Pane::Keyboard));
    r.key(Key::F6, Modifiers::COMMAND);
    assert!(!r.app.panel_shown(Pane::Drums));
    r.app.doc.cursor.track = 1;
    r.frames(2);
    r.key(Key::F6, Modifiers::COMMAND);
    assert!(r.app.panel_shown(Pane::Keyboard) && !r.app.panel_shown(Pane::Drums));
}

#[test]
fn importing_text_tab_shows_it_whether_or_not_a_song_is_open() {
    let file = std::env::temp_dir().join(format!("gc-tab-{}.txt", std::process::id()));
    std::fs::write(
        &file,
        "e|--0--3--|
B|--------|
G|--------|
D|--------|
A|--------|
E|--------|
",
    )
    .unwrap();
    // From the start screen: the tab opens as a song, on screen.
    let mut r = Rig::new();
    assert!(r.app.browse.show);
    r.app.import_ascii_file(file.clone());
    r.app.finish_job();
    r.frames(2);
    assert!(!r.app.browse.show, "the imported tab is showing");
    assert_eq!((r.app.doc.song.tracks.len(), note_count(&r)), (1, 2));
    // With a song showing: another track of it.
    let mut r = Rig::new();
    r.app.browse.show = false;
    r.app.doc.song = Song::demo();
    r.frames(2);
    let tracks = r.app.doc.song.tracks.len();
    r.app.import_ascii_file(file.clone());
    r.frames(2);
    assert_eq!(r.app.doc.song.tracks.len(), tracks + 1);
    assert_eq!(r.app.doc.cursor.track, tracks, "the new track is chosen");
    let _ = std::fs::remove_file(&file);
}

/// The guitar's first bar of the demo song, with the cursor on its first note.
fn on_the_demo() -> Rig {
    let mut r = Rig::new();
    r.app.browse.show = false;
    r.app.doc.song = Song::demo();
    r.app.doc.cursor.track = 0;
    r.app.doc.cursor.bar = 0;
    r.app.doc.cursor.beat = 0;
    r.app.doc.cursor.string = r.app.doc.song.tracks[0].bars[0].beats[0].notes[0].string as usize;
    r.frames(3);
    r
}

#[test]
fn audio_note_settings_change_the_note_at_the_cursor_or_the_selection() {
    let mut r = on_the_demo();
    r.key(Key::F, Modifiers::SHIFT);
    assert!(
        r.app.tools.audio_notes.is_some(),
        "Shift+F opens the window"
    );
    let of = |r: &Rig, beat: usize| r.app.doc.song.tracks[0].bars[0].beats[beat].notes[0].playback;
    let steps = r.app.doc.history.undo.len();
    // Dragging a control makes many changes and one undo step.
    for percent in [90, 70, 50] {
        r.app.set_note_playback(move |p| p.percent = percent);
    }
    assert_eq!(
        (
            of(&r, 0).percent,
            of(&r, 1).percent,
            r.app.doc.history.undo.len()
        ),
        (50, 100, steps + 1)
    );
    r.app.do_undo();
    assert_eq!(of(&r, 0), NotePlayback::default());
    // A selection: each note keeps the settings that aren't changed.
    r.app.set_note_playback(|p| p.offset = 5);
    r.app.doc.cursor.sel_anchor = Some((0, 0));
    r.app.doc.cursor.beat = 2;
    r.app.set_note_playback(|p| p.db = -6);
    assert_eq!([of(&r, 0).offset, of(&r, 1).offset], [5, 0]);
    assert!((0..3).all(|b| of(&r, b).db == -6) && of(&r, 3).db == 0);
    // Reset, and an arpeggio's notes have no settings.
    r.app.set_note_playback(|p| *p = NotePlayback::default());
    assert!((0..3).all(|b| of(&r, b) == NotePlayback::default()));
    r.app.doc.cursor.sel_anchor = None;
    r.app.doc.cursor.beat = 0;
    r.app.doc.song.tracks[0].bars[0].beats[0].fx.arpeggio = 1;
    r.app.set_note_playback(|p| p.percent = 200);
    assert_eq!(of(&r, 0).percent, 100);
}

/// Where a part of the Audio Note Settings window was drawn.
fn audio_part(r: &Rig, label: &str, part: &str) -> Rect {
    let id = egui::Id::new(("audio-note-setting", label));
    let id = if part.is_empty() { id } else { id.with(part) };
    r.ctx
        .read_response(id)
        .unwrap_or_else(|| panic!("{label} {part} isn't showing"))
        .rect
}

#[test]
fn the_audio_note_boxes_work_with_their_arrows_and_by_typing() {
    let mut r = on_the_demo();
    r.app.open_audio_notes();
    r.frames(3);
    let of = |r: &Rig, beat: usize| r.app.doc.song.tracks[0].bars[0].beats[beat].notes[0].playback;
    let click = |r: &mut Rig, label: &str, part: &str| {
        let at = audio_part(r, label, part).center();
        r.click(at.x, at.y);
    };
    // The arrows step by one.
    click(&mut r, "Duration:", "up");
    click(&mut r, "Duration:", "up");
    click(&mut r, "Offset:", "down");
    click(&mut r, "Relative Velocity:", "up");
    assert_eq!(
        (of(&r, 0).percent, of(&r, 0).offset, of(&r, 0).db),
        (102, -1, 1)
    );
    // Typing replaces what is in the box, and Return takes it; the note's other settings stay.
    click(&mut r, "Duration:", "text");
    r.frame(vec![Event::Text("80".into())]);
    r.key(Key::Enter, Modifiers::NONE);
    r.frames(2);
    assert_eq!((of(&r, 0).percent, of(&r, 0).offset), (80, -1));
    // Typed digits go to the box, not into the score.
    let notes = note_count(&r);
    click(&mut r, "Offset:", "text");
    type_digit(&mut r, Key::Num7, "7");
    r.key(Key::Enter, Modifiers::NONE);
    r.frames(2);
    assert_eq!((of(&r, 0).offset, note_count(&r)), (7, notes));
    // Beyond the range: the nearest end of it.
    click(&mut r, "Duration:", "text");
    r.frame(vec![Event::Text("5000".into())]);
    r.key(Key::Enter, Modifiers::NONE);
    r.frames(2);
    assert_eq!(of(&r, 0).percent, 1200);
    // Escape leaves the box as it was.
    click(&mut r, "Relative Velocity:", "text");
    r.frame(vec![Event::Text("-9".into())]);
    r.key(Key::Escape, Modifiers::NONE);
    r.frames(2);
    assert_eq!(of(&r, 0).db, 1);
    // Something typed goes to the note it was typed for, though another note is clicked.
    click(&mut r, "Relative Velocity:", "text");
    r.frame(vec![Event::Text("-4".into())]);
    r.app.doc.cursor.beat = 1;
    r.app.doc.cursor.string = r.app.doc.song.tracks[0].bars[0].beats[1].notes[0].string as usize;
    let at = Pos2::new(5.0, 890.0);
    r.click(at.x, at.y);
    assert_eq!((of(&r, 0).db, of(&r, 1).db), (-4, 0));
    // Close.
    click(&mut r, "close", "");
    assert!(r.app.tools.audio_notes.is_none());
}

/// Numbered notation shown alone draws and takes notes, on a stringed track and on one
/// without strings.
#[test]
fn numbered_notation_alone_can_be_shown_and_edited() {
    for instrument in [Instrument::SteelGuitar, Instrument::Piano] {
        let mut r = on_the_demo();
        let mut t = Track::of_instrument(instrument, "Alone");
        t.show_std = false;
        t.show_tab = false;
        t.show_num = true;
        r.app.doc.song.tracks = vec![t];
        r.app.doc.song.normalize();
        r.app.doc.cursor.track = 0;
        r.app.doc.cursor.bar = 0;
        r.app.doc.cursor.beat = 0;
        r.frames(3);
        assert_eq!(
            crate::score::staves(&r.app.doc.song.tracks[0], r.app.notation),
            (false, false)
        );
        type_digit(&mut r, Key::Num3, "3");
        r.frames(2);
        assert_eq!(note_count(&r), 1, "{instrument:?}");
        // 0 makes it a rest.
        type_digit(&mut r, Key::Num0, "0");
        assert_eq!(note_count(&r), 0, "{instrument:?}");
        type_digit(&mut r, Key::Num5, "5");
        assert_eq!(note_count(&r), 1, "{instrument:?}");
        for key in [
            Key::ArrowUp,
            Key::ArrowDown,
            Key::Tab,
            Key::ArrowRight,
            Key::Delete,
        ] {
            r.key(key, Modifiers::NONE);
        }
        r.frames(2);
    }
}

/// The typing the owner did in Guitar Pro 8, with the notes it made there.
#[test]
fn numbers_typed_in_numbered_notation_make_the_notes_guitar_pro_makes() {
    let mut r = on_the_demo();
    {
        let t = &mut r.app.doc.song.tracks[0];
        (t.show_std, t.show_tab, t.show_num) = (false, false, true);
    }
    r.frames(2);
    // (bar, beat, number typed, pitch Guitar Pro 8 wrote, its string from the top, its fret)
    for (bar, beat, key, text, pitch, string, fret) in [
        (0, 0, Key::Num5, "5", 50, 3, 0), // a low G becomes the D above it
        (2, 0, Key::Num1, "1", 55, 2, 0), // a low E: that octave's G is too low
        (5, 2, Key::Num1, "1", 55, 2, 0), // F sharp becomes the G below
        (7, 3, Key::Num3, "3", 59, 1, 0), // a rest: the octave of the note before
        (9, 0, Key::Num1, "1", 55, 2, 0), // a low chord becomes one note
    ] {
        r.app.doc.cursor.bar = bar;
        r.app.doc.cursor.beat = beat;
        r.frames(2);
        type_digit(&mut r, key, text);
        let t = &r.app.doc.song.tracks[0];
        let notes = &t.bars[bar].beats[beat].notes;
        assert_eq!(notes.len(), 1, "bar {}", bar + 1);
        assert_eq!(
            (t.pitch(&notes[0]), notes[0].string, notes[0].fret),
            (pitch, string, fret),
            "bar {}",
            bar + 1
        );
    }
    // A rest made after a note two octaves down takes its octave.
    r.app.doc.cursor.bar = 8;
    r.app.doc.cursor.beat = 1;
    r.frames(2);
    r.app.beat_edit(|b| b.notes.clear());
    type_digit(&mut r, Key::Num5, "5");
    let t = &r.app.doc.song.tracks[0];
    assert_eq!(t.pitch(&t.bars[8].beats[1].notes[0]), 50);
    // Only voice 1 shows, as in Guitar Pro 8: another voice takes no numbers.
    r.app.set_voice(1);
    r.frames(2);
    let song = r.app.doc.song.clone();
    type_digit(&mut r, Key::Num5, "5");
    assert!(r.app.doc.song == song);
    r.app.set_voice(0);
    r.frames(2);
    // Up and Down do nothing here.
    let before = r.app.doc.cursor.string;
    r.key(Key::ArrowUp, Modifiers::NONE);
    assert_eq!(r.app.doc.cursor.string, before);
}

#[test]
fn the_zoom_fits_the_window_or_takes_a_set_size() {
    use super::zoom::{ZOOM_MAX, ZOOM_MIN, ZoomFit};
    let mut r = on_the_demo();
    r.app.view.zoom_fit = Some(ZoomFit::Width);
    r.frames(3);
    let wide = r.app.view.zoom;
    r.app.view.zoom_fit = Some(ZoomFit::Page);
    r.frames(3);
    assert!(
        r.app.view.zoom < wide,
        "the whole page is smaller than the page's width"
    );
    // Zooming in leaves the fit.
    press(&mut r, Key::Plus, Modifiers::COMMAND);
    assert!(r.app.view.zoom_fit.is_none());
    // The ends of the list draw.
    for z in [ZOOM_MIN, ZOOM_MAX] {
        r.app.set_zoom(z);
        r.frames(3);
        assert_eq!(r.app.view.zoom, z);
    }
    // Custom: Return takes the number, and the score gets no keys meanwhile.
    r.app.view.zoom_custom = Some(135);
    r.frames(2);
    let notes = note_count(&r);
    type_digit(&mut r, Key::Num7, "7");
    assert_eq!(note_count(&r), notes);
    r.key(Key::Enter, Modifiers::NONE);
    r.frames(2);
    assert!(r.app.view.zoom_custom.is_none());
    assert_eq!(r.app.view.zoom, 1.35);
    // The arrows step by one, within 25% to 800%; the number can be typed too.
    r.app.view.zoom_custom = Some(799);
    r.frames(3);
    let click = |r: &mut Rig, part: &str| {
        let at = audio_part(r, "Zoom:", part).center();
        r.click(at.x, at.y);
    };
    click(&mut r, "up");
    click(&mut r, "up");
    assert_eq!(r.app.view.zoom_custom, Some(800));
    click(&mut r, "down");
    assert_eq!(r.app.view.zoom_custom, Some(799));
    click(&mut r, "text");
    r.frame(vec![Event::Text("10".into())]);
    r.key(Key::Enter, Modifiers::NONE);
    r.frames(2);
    assert!(r.app.view.zoom_custom.is_none());
    assert_eq!(
        r.app.view.zoom, ZOOM_MIN,
        "too small a number gives the smallest size"
    );
    r.app.set_zoom(1.35);
    // Escape leaves the zoom as it was.
    r.app.view.zoom_custom = Some(50);
    r.key(Key::Escape, Modifiers::NONE);
    r.frames(2);
    assert!(r.app.view.zoom_custom.is_none() && r.app.view.zoom == 1.35);
}

#[test]
fn the_clef_window_changes_the_clef_with_or_without_moving_the_notes() {
    let mut r = on_the_demo();
    r.app.doc.cursor.bar = 2;
    r.app.doc.cursor.beat = 0;
    let pitches = |r: &Rig, bar: usize| {
        let t = &r.app.doc.song.tracks[0];
        t.bars[bar]
            .beats
            .iter()
            .map(|b| b.notes.iter().map(|n| t.pitch(n)).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    let places = |r: &Rig, bar: usize| {
        let t = &r.app.doc.song.tracks[0];
        let key = r.app.doc.song.master[bar].key;
        t.bars[bar]
            .beats
            .iter()
            .map(|b| {
                b.notes
                    .iter()
                    .map(|n| crate::score::note_staff_pos(t, t.clef_at(bar), b, key, n, false))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    let (sound, seen) = (pitches(&r, 2), places(&r, 2));
    // Transpose on (as the window opens): the notes keep their pitch.
    r.app.open_popup(super::popups::Popup::Clef);
    r.frames(2);
    assert!(r.app.pop.transpose);
    r.app.pop.clef.sign = ClefSign::F4;
    r.key(Key::Enter, Modifiers::NONE);
    r.frames(2);
    let clef = Some(BarClef {
        sign: ClefSign::F4,
        ottava: 0,
    });
    assert!(
        r.app.doc.song.tracks[0].bars[2..]
            .iter()
            .all(|b| b.clef == clef)
    );
    assert!(
        r.app.doc.song.tracks[0].bars[..2]
            .iter()
            .all(|b| b.clef.is_none())
    );
    assert_eq!(pitches(&r, 2), sound);
    assert_ne!(places(&r, 2), seen);
    // One undo step.
    r.app.do_undo();
    assert!(
        r.app.doc.song.tracks[0]
            .bars
            .iter()
            .all(|b| b.clef.is_none())
    );
    // Transpose off: the notes stay where they are written and sound different: under an 8va,
    // an octave higher.
    r.app.change_clef(
        BarClef {
            sign: ClefSign::G2,
            ottava: 1,
        },
        false,
    );
    r.frames(2);
    assert_eq!(places(&r, 2), seen);
    let higher: Vec<Vec<u8>> = sound
        .iter()
        .map(|b| b.iter().map(|p| p + 12).collect())
        .collect();
    assert_eq!(pitches(&r, 2), higher);
    r.app.do_undo();
    // A place too low for the instrument in the new clef: that note stays as it was.
    r.app.change_clef(
        BarClef {
            sign: ClefSign::C4,
            ottava: 0,
        },
        false,
    );
    r.frames(2);
    assert_eq!(pitches(&r, 2)[0], sound[0]);
    assert!(
        r.app.status.contains("couldn't be played"),
        "{}",
        r.app.status
    );
    r.app.do_undo();
    // Escape leaves the clef alone.
    let song = r.app.doc.song.clone();
    r.app.open_popup(super::popups::Popup::Clef);
    r.app.pop.clef.sign = ClefSign::C3;
    r.key(Key::Escape, Modifiers::NONE);
    r.frames(2);
    assert!(r.app.doc.song == song && r.app.pop.which.is_none());
}

/// Ctrl+Alt+Y is the artificial harmonic (A.H.), not the pinch one; each kind replaces the others
/// and chosen again it goes.
#[test]
fn the_artificial_harmonic_key_makes_an_artificial_harmonic() {
    let mut r = song_with_a_note();
    let kinds = |r: &Rig| {
        let n = &r.app.cur_beat().notes[0];
        (n.fx.art_harmonic, n.pinch_harmonic, n.harmonic)
    };
    press(&mut r, Key::Y, CA);
    assert_eq!(kinds(&r), (1, false, false), "A.H.");
    r.app.toggle_art_harmonic(9);
    assert_eq!(kinds(&r), (0, true, false), "pinch replaces it");
    r.app.toggle_art_harmonic(2);
    assert_eq!(kinds(&r), (2, false, false), "tapped replaces that");
    r.app.toggle_art_harmonic(2);
    assert_eq!(kinds(&r), (0, false, false), "chosen again it goes");
    press(&mut r, Key::Y, Modifiers::NONE);
    assert_eq!(
        kinds(&r),
        (0, false, true),
        "Y is still the natural harmonic"
    );
}

/// The Bend and Whammy Bar windows: a curve drawn in them is what the note or beat gets, one
/// undo step takes it back, and Escape leaves things as they were.
#[test]
fn the_bend_and_whammy_windows_apply_the_curve_drawn() {
    let mut r = song_with_a_note();
    r.app.open_popup(super::popups::Popup::Bend);
    r.frames(2);
    assert_eq!(
        r.app.pop.curve,
        crate::model::plain_bend_points(4, 0),
        "a new bend starts as a full bend"
    );
    let before = r.app.doc.song.clone();
    r.app.pop.curve = vec![(0, 0), (10, 100), (30, 0), (50, 150)];
    r.key(Key::Escape, Modifiers::NONE);
    r.frames(2);
    assert!(
        r.app.doc.song == before && r.app.pop.which.is_none(),
        "Escape leaves the note alone"
    );
    r.app.open_popup(super::popups::Popup::Bend);
    r.app.pop.curve = vec![(0, 0), (10, 100), (30, 0), (50, 150)];
    r.key(Key::Enter, Modifiers::NONE);
    r.frames(2);
    let n = r.app.cur_beat().notes[0].clone();
    assert_eq!(
        (n.bend, n.bend_points.clone()),
        (6, vec![(0, 0), (10, 100), (30, 0), (50, 150)])
    );
    assert!(n.has_own_shape());
    // Opening it again shows what was drawn.
    r.app.open_popup(super::popups::Popup::Bend);
    assert_eq!(r.app.pop.curve, n.bend_points);
    r.app.pop.which = None;
    r.app.do_undo();
    assert_eq!(
        r.app.cur_beat().notes[0].bend,
        0,
        "one undo takes the bend back"
    );
    // A plain bend chosen in the window keeps no points of its own.
    r.app.open_popup(super::popups::Popup::Bend);
    r.key(Key::Enter, Modifiers::NONE);
    r.frames(2);
    let n = r.app.cur_beat().notes[0].clone();
    assert_eq!(
        (n.bend, n.bend_kind, n.bend_points.is_empty()),
        (4, 0, true)
    );

    r.app.open_popup(super::popups::Popup::Whammy);
    r.frames(2);
    assert_eq!(
        r.app.pop.curve,
        crate::model::WHAMMY_DIP.to_vec(),
        "a new whammy bar starts as the usual dip"
    );
    r.app.pop.curve = vec![(0, 0), (20, -300), (60, 100)];
    r.key(Key::Enter, Modifiers::NONE);
    r.frames(2);
    let fx = r.app.cur_beat().fx.clone();
    assert!(fx.whammy && fx.whammy_points == [(0, 0), (20, -300), (60, 100)]);
    r.app.open_popup(super::popups::Popup::Whammy);
    assert_eq!(
        r.app.pop.curve, fx.whammy_points,
        "opened again, it shows what was drawn"
    );
    // The usual dip keeps no points; a flat curve is no whammy bar.
    r.app.pop.curve = crate::model::WHAMMY_DIP.to_vec();
    r.key(Key::Enter, Modifiers::NONE);
    r.frames(2);
    assert!(r.app.cur_beat().fx.whammy && r.app.cur_beat().fx.whammy_points.is_empty());
    r.app.open_popup(super::popups::Popup::Whammy);
    r.app.pop.curve = vec![(0, 0), (60, 0)];
    r.key(Key::Enter, Modifiers::NONE);
    r.frames(2);
    assert!(!r.app.cur_beat().fx.whammy);
}

/// The menus on the start screen offer these windows, which need no song on show.
#[test]
fn the_start_screens_menu_windows_show_there() {
    let mut r = Rig::new();
    r.frames(2);
    // A window is known by its title.
    let shown = |r: &Rig, title: &str| {
        r.ctx
            .memory(|m| m.area_rect(egui::Id::new(Some(title))))
            .is_some()
    };
    let titles = ["Adua user guide", "Tuner", "Batch Converter"];
    assert!(titles.iter().all(|t| !shown(&r, t)));
    // Help > User Guide, Tools > Tuner and File > Batch Converter.
    r.app.help.guide_open = true;
    r.app.open_tuner();
    r.app.open_batch();
    r.frames(3);
    assert!(r.app.browse.show);
    for t in titles {
        assert!(shown(&r, t), "{t} doesn't show on the start screen");
    }
}

#[test]
fn the_circle_of_fifths_reads_and_sets_the_key_at_the_cursor() {
    let shown = |r: &Rig| {
        r.ctx
            .memory(|m| m.area_rect(egui::Id::new(Some("Circle of Fifths"))))
    };
    // On the start screen it opens on C, with nothing to use in a song.
    let mut r = Rig::new();
    r.app.open_circle();
    r.frames(3);
    assert!(shown(&r).is_some() && r.app.tools.circle.key == 0);
    // On a score it opens on the key at the cursor.
    let mut r = on_the_demo();
    r.app.doc.cursor.bar = 4;
    r.app.doc.cursor.beat = 0;
    let (key, minor) = (
        r.app.doc.song.master[4].key,
        r.app.doc.song.master[4].key_minor,
    );
    r.app.tools.circle.key = -3;
    r.app.open_circle();
    r.frames(3);
    assert_eq!(
        (r.app.tools.circle.key, r.app.tools.circle.minor),
        (key, minor)
    );
    let window = shown(&r).expect("the window shows");
    // Resting the pointer on a chord pops up its diagram.
    let content = window.left_bottom()
        + Vec2::new(
            (window.width() - 968.0) * 0.5,
            -(window.width() - 968.0) * 0.5 - 584.0,
        );
    let popup = |r: &Rig| {
        r.ctx.memory(|m| {
            m.areas()
                .visible_layer_ids()
                .iter()
                .any(|l| l.order == egui::Order::Tooltip)
        })
    };
    assert!(!popup(&r));
    r.frame(vec![Event::PointerMoved(
        content + Vec2::new(564.0 + 27.0, 213.0),
    )]);
    r.frames(30);
    assert!(popup(&r), "the chord's diagram shows");
    // A click on the wheel's D, then on Set bar 5.
    let song = r.app.doc.song.clone();
    let wheel = content + Vec2::new(268.0, 270.0);
    r.click(
        wheel.x + 226.0 * 60f32.to_radians().sin(),
        wheel.y - 226.0 * 60f32.to_radians().cos(),
    );
    assert_eq!(
        (r.app.tools.circle.key, r.app.tools.circle.minor),
        (2, false)
    );
    r.click(content.x + 564.0 + 305.0, content.y + 527.0);
    assert!(
        r.app.doc.song.master[4..]
            .iter()
            .all(|m| m.key == 2 && !m.key_minor),
        "from the cursor's bar on"
    );
    assert!(
        r.app.doc.song.master[..4]
            .iter()
            .zip(&song.master[..4])
            .all(|(a, b)| a.key == b.key)
    );
    assert!(
        r.app.doc.song.tracks == song.tracks,
        "the notes stay as they are"
    );
    // One undo step.
    r.app.do_undo();
    assert!(r.app.doc.song == song);
    // Put the chosen chord (D) on the beat.
    r.click(content.x + 564.0 + 100.0, content.y + 527.0);
    assert_eq!(r.app.cur_beat().chord.as_deref(), Some("D"));
    r.app.do_undo();
    r.key(Key::Escape, Modifiers::NONE);
    assert!(!r.app.tools.circle.open);
}

#[test]
fn a_progression_goes_into_a_chord_chart_from_the_circle() {
    let mut r = Rig::new();
    let mut chart = crate::chart::ChordChart::sample();
    chart.key = "D".into();
    r.app.doc.chart = Some(super::chartui::ChartState::new(chart));
    r.app.browse.show = false;
    // It opens on the chart's key.
    r.app.open_circle();
    r.frames(3);
    assert_eq!(
        (r.app.tools.circle.key, r.app.tools.circle.minor),
        (2, false)
    );
    let window = r
        .ctx
        .memory(|m| m.area_rect(egui::Id::new(Some("Circle of Fifths"))))
        .expect("the window shows");
    let content = window.left_bottom()
        + Vec2::new(
            (window.width() - 968.0) * 0.5,
            -(window.width() - 968.0) * 0.5 - 584.0,
        );
    let click = |r: &mut Rig, x: f32, y: f32| {
        r.click(content.x + 564.0 + x, content.y + y);
        r.frames(2);
    };
    // The Progressions view, then the + beside the second one (Pop).
    click(&mut r, 346.0, 59.0);
    assert!(r.app.tools.circle.progressions);
    click(&mut r, 389.0, 166.0);
    let before = r.app.doc.chart.as_ref().unwrap().doc.clone();
    // Add to chart.
    click(&mut r, 253.0, 563.0);
    let st = r.app.doc.chart.as_ref().unwrap();
    let text = &st.doc.sections[st.sel].text;
    assert!(
        text.ends_with(
            "
| D | A | Bm | G |"
        ),
        "{text}"
    );
    assert!(r.app.doc.dirty);
    // One undo step.
    assert_eq!(st.undo.len(), 1);
    assert!(st.undo[0] == before);
}

#[test]
fn a_progression_names_the_bars_of_the_score_from_the_circle() {
    let mut r = on_the_demo();
    let bars = r.app.doc.song.bar_count();
    // Start on the last bar, so the song has to grow.
    r.app.doc.cursor.bar = bars - 1;
    r.app.open_circle();
    r.app.tools.circle.key = 2;
    r.app.tools.circle.minor = false;
    r.app.tools.circle.progressions = true;
    r.frames(3);
    let window = r
        .ctx
        .memory(|m| m.area_rect(egui::Id::new(Some("Circle of Fifths"))))
        .expect("the window shows");
    let content = window.left_bottom()
        + Vec2::new(
            (window.width() - 968.0) * 0.5,
            -(window.width() - 968.0) * 0.5 - 584.0,
        );
    let click = |r: &mut Rig, x: f32, y: f32| {
        r.click(content.x + 564.0 + x, content.y + y);
        r.frames(2);
    };
    // The + beside the second preset (Pop): D, A, Bm, G.
    click(&mut r, 389.0, 166.0);
    let song = r.app.doc.song.clone();
    // Add to score opens the choices; the default is names only, then Add.
    click(&mut r, 253.0, 563.0);
    assert!(r.app.tools.circle.add_open);
    // A click anywhere outside the choices puts them away; the button brings them back.
    click(&mut r, 150.0, 120.0);
    assert!(!r.app.tools.circle.add_open);
    click(&mut r, 253.0, 563.0);
    assert!(r.app.tools.circle.add_open);
    click(&mut r, 71.0, 528.0);
    assert!(!r.app.tools.circle.add_open);
    let s = &r.app.doc.song;
    assert_eq!(s.bar_count(), bars + 3);
    for (i, name) in ["D", "A", "Bm", "G"].into_iter().enumerate() {
        assert_eq!(
            s.tracks[r.app.doc.cursor.track].bars[bars - 1 + i].beats[0]
                .chord
                .as_deref(),
            Some(name)
        );
    }
    // One undo step.
    r.app.do_undo();
    assert!(r.app.doc.song == song);
}

#[test]
fn a_progression_is_strummed_into_the_score_from_the_circle() {
    let mut r = on_the_demo();
    let (bars, track) = (r.app.doc.song.bar_count(), r.app.doc.cursor.track);
    r.app.doc.cursor.bar = bars - 1;
    r.app.open_circle();
    r.app.tools.circle.key = 2;
    r.app.tools.circle.minor = false;
    r.app.tools.circle.progressions = true;
    r.frames(3);
    let (m, tuning) = (
        r.app.doc.song.master[bars - 1].clone(),
        r.app.doc.song.tracks[track].strings(),
    );
    assert_eq!(
        (m.num, m.den, tuning),
        (4, 4, 6),
        "the demo's last bar is 4/4 on six strings"
    );
    let window = r
        .ctx
        .memory(|m| m.area_rect(egui::Id::new(Some("Circle of Fifths"))))
        .expect("the window shows");
    let content = window.left_bottom()
        + Vec2::new(
            (window.width() - 968.0) * 0.5,
            -(window.width() - 968.0) * 0.5 - 584.0,
        );
    let click = |r: &mut Rig, x: f32, y: f32| {
        r.click(content.x + 564.0 + x, content.y + y);
        r.frames(2);
    };
    // Pop: D, A, Bm, G.
    click(&mut r, 389.0, 166.0);
    let song = r.app.doc.song.clone();
    click(&mut r, 253.0, 563.0);
    // "Down-up eighths" is the second pattern, top right; the chords last half a bar each.
    click(&mut r, 300.0, 332.0);
    click(&mut r, 8.0 + 12.0, 490.0 + 12.0);
    click(&mut r, 71.0, 528.0);
    let s = &r.app.doc.song;
    assert_eq!(
        s.bar_count(),
        bars + 1,
        "four chords, two to a bar: two bars from the last"
    );
    let first = &s.tracks[track].bars[bars - 1].beats;
    assert_eq!(first.len(), 8);
    assert_eq!(
        (first[0].chord.as_deref(), first[4].chord.as_deref()),
        (Some("D"), Some("A"))
    );
    assert_eq!(first[0].stroke, crate::model::Stroke::Down);
    assert_eq!(first[1].stroke, crate::model::Stroke::Up);
    assert_eq!(
        s.tracks[track].bars[bars].beats[0].chord.as_deref(),
        Some("Bm")
    );
    assert_eq!(
        s.tracks[track].bars[bars].beats[4].chord.as_deref(),
        Some("G")
    );
    for i in [bars - 1, bars] {
        assert_eq!(
            s.tracks[track].bars[i].ticks(),
            s.master[i].ticks(),
            "bar {i} fills its time signature"
        );
    }
    // One undo step.
    r.app.do_undo();
    assert!(r.app.doc.song == song);
}

#[test]
fn key_and_capo_rewrites_a_chart_and_closes_the_microphone() {
    let mut r = Rig::new();
    let mut chart = crate::chart::ChordChart::sample();
    chart.transpose(-1, crate::chart::Spelling::Auto, None);
    chart.tuning.clear();
    r.app.doc.chart = Some(super::chartui::ChartState::new(chart));
    r.app.browse.show = false;
    r.app.open_keyfit();
    r.frames(3);
    let before = r.app.doc.chart.as_ref().unwrap().doc.clone();
    assert_eq!((before.key.as_str(), before.capo.as_str()), ("Eb", "None"));
    // The first row's Use this: a capo on the third fret.
    r.click(760.0, 411.0);
    r.frames(2);
    let st = r.app.doc.chart.as_ref().unwrap();
    assert_eq!((st.doc.key.as_str(), st.doc.capo.as_str()), ("C", "3"));
    assert_eq!(st.doc.sounding_key().as_deref(), Some("Eb"));
    assert!(r.app.doc.dirty);
    // One undo step.
    assert_eq!(st.undo.len(), 1);
    assert!(st.undo[0] == before);
    // Escape closes the window.
    r.key(Key::Escape, Modifiers::NONE);
    assert!(!r.app.tools.keyfit.open);
    // Fit my voice, then Sing: tests have no microphone, and it says so.
    r.app.doc.chart = Some(super::chartui::ChartState::new(before));
    r.app.show_keyfit();
    r.frames(3);
    assert!(!r.app.tools.keyfit.listening());
    r.click(665.0, 417.0);
    r.frames(2);
    assert!(r.app.tools.keyfit.listening());
    // Leaving the chart stops listening.
    r.app.browse.show = true;
    r.frames(3);
    assert!(!r.app.tools.keyfit.listening());
}

#[test]
fn a_harmony_track_goes_in_under_the_track_and_undoes() {
    let mut r = on_the_demo();
    let before = r.app.doc.song.clone();
    r.app.doc.cursor.track = 0;
    r.app.open_harmony();
    r.frames(3);
    assert!(r.app.dialog_open());
    // Escape adds nothing.
    r.key(Key::Escape, Modifiers::NONE);
    assert!(r.app.harm.open.is_none() && r.app.doc.song == before);
    // Bars 5 to 8 selected: the window offers them.
    r.app.doc.cursor.sel_anchor = Some((4, 0));
    r.app.doc.cursor.bar = 7;
    r.app.doc.cursor.beat = 0;
    r.app.open_harmony();
    assert!(r.app.harm.open.as_ref().is_some_and(|d| d.selected));
    let dlg = r.app.harm.open.take().unwrap();
    r.app.add_harmony(&dlg);
    r.frames(3);
    assert_eq!(
        (r.app.doc.song.tracks.len(), r.app.doc.cursor.track),
        (before.tracks.len() + 1, 1)
    );
    let part = &r.app.doc.song.tracks[1];
    assert_eq!(part.name, format!("{} harmony", before.tracks[0].name));
    assert!(part.bars[..4].iter().all(|b| b.is_empty()) && !part.bars[4].is_empty());
    assert!(part.bars[8..].iter().all(|b| b.is_empty()));
    assert!(
        r.app.doc.song.tracks[0] == before.tracks[0],
        "the part itself stays as it is"
    );
    r.app.do_undo();
    assert!(r.app.doc.song == before);
}

#[test]
fn transposing_by_steps_of_the_key_counts_the_capo() {
    use crate::model::{Beat, Dur, Note};
    let mut r = on_the_demo();
    r.app.doc.cursor.track = 0;
    for m in &mut r.app.doc.song.master {
        m.key = 0;
    }
    r.app.doc.song.tracks[0].capo = 2;
    // With the capo on 2, the low string's fifth fret sounds B.
    r.app.doc.song.tracks[0].bars[0].beats[0] = Beat {
        notes: vec![Note::new(5, 5)],
        ..Beat::rest(Dur::Quarter)
    };
    r.app.xpose.diatonic = true;
    r.app.xpose.sel_only = false;
    r.app.transpose_song(1, false);
    // A step up the C scale is C, a half step: the sixth fret.
    let t = &r.app.doc.song.tracks[0];
    let n = &t.bars[0].beats[0].notes[0];
    assert_eq!((n.string, n.fret, t.pitch(n)), (5, 6, 48));
    // By half steps the fret moves as far as the note, capo or not.
    r.app.xpose.diatonic = false;
    r.app.transpose_song(-2, false);
    assert_eq!(r.app.doc.song.tracks[0].bars[0].beats[0].notes[0].fret, 4);
    // A partial capo raises only its own strings. On the A string with it on 2, the open
    // string sounds B; three half steps down is G sharp, the low string's fourth fret.
    let t = &mut r.app.doc.song.tracks[0];
    (t.capo, t.partial_capo, t.partial_capo_strings) = (0, 2, 1 << 4);
    t.bars[0].beats[0].notes = vec![Note::new(4, 0)];
    r.app.transpose_song(-3, false);
    let t = &r.app.doc.song.tracks[0];
    let n = &t.bars[0].beats[0].notes[0];
    assert_eq!((n.string, n.fret, t.pitch(n)), (5, 4, 44));
}

#[test]
fn moving_a_note_to_another_string_counts_a_partial_capo() {
    use crate::model::{Beat, Dur, Note};
    let mut r = on_the_demo();
    (
        r.app.doc.cursor.track,
        r.app.doc.cursor.bar,
        r.app.doc.cursor.beat,
        r.app.doc.cursor.string,
    ) = (0, 0, 0, 4);
    // A capo on the second fret of the A string only: its third fret sounds D.
    let t = &mut r.app.doc.song.tracks[0];
    (t.partial_capo, t.partial_capo_strings) = (2, 1 << 4);
    t.bars[0].beats[0] = Beat {
        notes: vec![Note::new(4, 3)],
        ..Beat::rest(Dur::Quarter)
    };
    // To the low string, which has none: the tenth fret.
    r.app.move_note_string(1);
    let t = &r.app.doc.song.tracks[0];
    let n = &t.bars[0].beats[0].notes[0];
    assert_eq!((n.string, n.fret, t.pitch(n)), (5, 10, 50));
    r.app.move_note_string(-1);
    let n = &r.app.doc.song.tracks[0].bars[0].beats[0].notes[0];
    assert_eq!((n.string, n.fret), (4, 3));
}

#[test]
fn moving_a_drum_note_changes_its_line_of_the_drum_tab_and_not_its_sound() {
    use crate::model::{Bar, Beat, Dur, Instrument, Note, Track};
    let mut r = on_the_demo();
    let bars = r.app.doc.song.bar_count();
    let mut drums = Track::of_instrument(Instrument::Drums, "Drums");
    drums.bars = (0..bars)
        .map(|_| Bar::new(vec![Beat::rest(Dur::Whole)]))
        .collect();
    // A snare, which sits on line 3 of the strip.
    drums.bars[0].beats[0] = Beat {
        notes: vec![Note::new(0, 38)],
        ..Beat::rest(Dur::Quarter)
    };
    r.app.doc.song.tracks.push(drums);
    let last = r.app.doc.song.tracks.len() - 1;
    (
        r.app.doc.cursor.track,
        r.app.doc.cursor.bar,
        r.app.doc.cursor.beat,
        r.app.doc.cursor.string,
    ) = (last, 0, 0, 0);
    let line = |r: &Rig| {
        let t = &r.app.doc.song.tracks[last];
        let n = &t.bars[0].beats[0].notes[0];
        (t.drum_line(n), n.fx.drum_line, t.pitch(n), n.string)
    };
    assert_eq!(line(&r), (3, 0, 38, 0));
    // The string above is the line above; the sound and its place in the beat stay.
    r.app.move_note_string(-1);
    r.app.move_note_string(-1);
    assert_eq!(line(&r), (5, 6, 38, 0));
    // The top line is the last.
    r.app.move_note_string(-1);
    assert_eq!(line(&r), (5, 6, 38, 0));
    // Back on the line its sound usually has, it keeps none of its own.
    r.app.move_note_string(1);
    r.app.move_note_string(1);
    assert_eq!(line(&r), (3, 0, 38, 0));
}

#[test]
fn transposing_with_the_key_signature_is_one_undo_step() {
    let mut r = on_the_demo();
    let before = r.app.doc.song.clone();
    r.app.xpose.diatonic = false;
    r.app.xpose.sel_only = false;
    r.app.xpose.key = true;
    r.app.transpose_song(2, true);
    assert!(
        r.app.doc.song.master[0].key != before.master[0].key
            && r.app.doc.song.tracks != before.tracks
    );
    r.app.do_undo();
    assert!(r.app.doc.song == before);
}

#[test]
fn a_harmony_goes_into_a_voice_of_a_track_and_undoes() {
    let mut r = on_the_demo();
    let before = r.app.doc.song.clone();
    r.app.doc.cursor.track = 0;
    // Into voice 2 of the same track.
    r.app.open_harmony();
    let dlg = r.app.harm.open.as_mut().unwrap();
    (dlg.into, dlg.voice) = (Some(0), 1);
    r.frames(3);
    let dlg = r.app.harm.open.take().unwrap();
    r.app.add_harmony(&dlg);
    r.frames(3);
    let t = &r.app.doc.song.tracks[0];
    assert_eq!(
        (
            r.app.doc.song.tracks.len(),
            r.app.doc.cursor.track,
            r.app.doc.cursor.voice
        ),
        (before.tracks.len(), 0, 1)
    );
    assert!(t.swapped == 0 && t.bars.iter().any(|b| b.voice_used(1)));
    assert!(
        t.bars
            .iter()
            .zip(&before.tracks[0].bars)
            .all(|(a, b)| a.beats == b.beats)
    );
    // Into voice 3 while the cursor is in voice 2.
    r.app.open_harmony();
    let dlg = r.app.harm.open.as_mut().unwrap();
    (dlg.into, dlg.voice) = (Some(0), 2);
    let dlg = r.app.harm.open.take().unwrap();
    r.app.add_harmony(&dlg);
    let t = &r.app.doc.song.tracks[0];
    assert!(t.swapped == 0 && t.bars.iter().any(|b| b.voice_used(2)));
    assert!(
        t.bars
            .iter()
            .zip(&before.tracks[0].bars)
            .all(|(a, b)| a.beats == b.beats)
    );
    r.app.do_undo();
    r.app.do_undo();
    assert!(r.app.doc.song == before);
}

#[test]
fn unsaved_work_comes_back_after_a_run_that_ended_unexpectedly() {
    let root = std::env::temp_dir().join(format!("adua-recover-flow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut r = on_the_demo();
    r.app.start_recovery(&root);
    r.app.ensure_tab();
    r.app.doc.song.title = "Not saved yet".into();
    r.app.doc.dirty = true;
    // A chart in a second tab.
    r.app.new_chart();
    r.app.doc.chart.as_mut().unwrap().doc.title = "Chart not saved".into();
    r.app.doc.dirty = true;
    assert!(r.app.keep_unsaved());
    // The run is lost without finishing.
    drop(r);
    let mut next = Rig::new();
    next.app.start_recovery(&root);
    next.frames(3);
    assert_eq!(next.app.open.tabs.len(), 2);
    assert!(
        next.app.status.contains("2 unsaved files"),
        "{}",
        next.app.status
    );
    assert_eq!(next.app.dirty_count(), 2);
    assert!(next.app.doc.path.is_none());
    let mut titles: Vec<String> = next.app.tab_labels().into_iter().map(|t| t.0).collect();
    titles.sort();
    assert_eq!(titles, ["Chart not saved", "Not saved yet"]);
    // Closing in the usual way leaves nothing behind.
    next.app.finish_recovery();
    assert!(crate::recovery::left_behind(&root).is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn escape_closes_chords_and_scales() {
    let mut r = on_the_demo();
    r.app.open_chord_scales(chordscales::Mode::Chords);
    r.frames(3);
    r.key(Key::Escape, Modifiers::NONE);
    assert!(!r.app.tools.chord_scales.open);
}

/// Put on beat names the beat and shows the chord's diagram on a track of any string count, the
/// strings the window counts from the lowest going to the score's, counted from the highest.
#[test]
fn put_on_beat_works_on_a_mandolin_a_banjo_and_a_guitar_and_refuses_the_wrong_strings() {
    for (instrument, frets, strings) in [
        (Instrument::Mandolin, vec![0, 0, 2, 3], 4),
        // The banjo's short string comes first in the window and is the score's last.
        (Instrument::Banjo, vec![0, 2, 0, 1, 2], 5),
        (Instrument::SteelGuitar, vec![-1, 3, 2, 0, 1, 0], 6),
    ] {
        let mut r = on_the_demo();
        let mut t = Track::of_instrument(instrument, "Strings");
        t.bars = vec![];
        r.app.doc.song.tracks = vec![t];
        r.app.doc.song.normalize();
        r.app.doc.cursor.track = 0;
        r.app.doc.cursor.bar = 0;
        r.app.doc.cursor.beat = 0;
        r.frames(3);
        assert_eq!(r.app.tr().strings(), strings);
        assert!(r.app.cur_beat().is_rest());
        r.app.put_chord("C".into(), &frets, None);
        r.frames(3);
        let beat = r.app.cur_beat().clone();
        assert_eq!(
            (beat.chord.as_deref(), beat.chord_diagram),
            (Some("C"), true),
            "{instrument:?}"
        );
        // One note on each string played, on the score's string for it: window string s is the
        // score's strings - 1 - s.
        let mut want: Vec<(u8, u8)> = (0..strings)
            .filter(|&s| frets[s] >= 0)
            .map(|s| (u8::try_from(strings - 1 - s).unwrap(), frets[s] as u8))
            .collect();
        want.sort();
        let mut got: Vec<(u8, u8)> = beat.notes.iter().map(|n| (n.string, n.fret)).collect();
        got.sort();
        assert_eq!(got, want, "{instrument:?}");
        // The diagram is made from those notes, one entry for every string of the track.
        let shown = beat.diagram_frets(strings);
        assert_eq!(shown.len(), strings);
        assert_eq!(shown.iter().flatten().count(), want.len(), "{instrument:?}");
        assert!(beat.has_diagram());
        // A chord for another number of strings is refused, and changes nothing.
        let before = r.app.cur_beat().clone();
        r.app.put_chord("D".into(), &[0, 0, 0], None);
        assert_eq!(r.app.cur_beat().chord, before.chord, "{instrument:?}");
        assert!(
            r.app.status.contains("3 strings") && r.app.status.contains(&format!("has {strings}")),
            "{}",
            r.app.status
        );
    }
}

/// A file to look at: a banjo, a mandolin, a bass and a guitar, each with chords put on its beats
/// the way Put on beat does (cargo test make_the_chord_diagram_file -- --ignored). Written to
/// shots/chord-diagrams.gp.
#[test]
#[ignore]
fn make_the_chord_diagram_file() {
    let mut r = on_the_demo();
    let instruments = [
        Instrument::Banjo,
        Instrument::Mandolin,
        Instrument::Bass,
        Instrument::SteelGuitar,
    ];
    r.app.doc.song.tracks = instruments
        .iter()
        .map(|&i| Track::of_instrument(i, &format!("{i:?}")))
        .collect();
    for t in &mut r.app.doc.song.tracks {
        t.bars = vec![];
    }
    r.app.doc.song.normalize();
    r.frames(3);
    for (ti, _) in instruments.iter().enumerate() {
        let tr = r.app.doc.song.tracks[ti].clone();
        let n = tr.strings();
        let banjo = tr.instrument == Instrument::Banjo;
        let neck: Vec<i32> = (0..n).map(|s| tr.tuning[n - 1 - s] as i32).collect();
        for (bar, (root, quality, name)) in
            [(7, "", "G"), (0, "", "C"), (2, "", "D"), (4, "m", "Em")]
                .into_iter()
                .enumerate()
        {
            let list =
                crate::chordshape::voicings_n(&neck, banjo.then_some(0), root, quality, None, 12);
            r.app.doc.cursor.track = ti;
            r.app.doc.cursor.bar = bar;
            r.app.doc.cursor.beat = 0;
            r.app.put_chord(name.into(), &list[0], None);
        }
    }
    r.frames(3);
    std::fs::create_dir_all("shots").unwrap();
    crate::fileio::export_song(
        &r.app.doc.song,
        std::path::Path::new("shots/chord-diagrams.gp"),
    )
    .unwrap();
}

#[test]
#[ignore]
fn which_sound_does_each_track_of_the_file_get() {
    for path in ["shots/chord-diagrams.gp"] {
        let song = crate::fileio::load_song(std::path::Path::new(path)).unwrap();
        for t in &song.tracks {
            println!(
                "{}: instrument {:?}, program {}, midi_program {}, patch {:?}, sound {:?}",
                t.name,
                t.instrument,
                t.program(),
                t.instrument.midi_program(),
                t.patch,
                adua_audio::audio::Timbre::of_track(t)
            );
        }
    }
    let fresh = Track::of_instrument(Instrument::Banjo, "fresh");
    println!(
        "fresh banjo: program {} sound {:?}",
        fresh.program(),
        adua_audio::audio::Timbre::of_track(&fresh)
    );
    let blue = crate::app::samples::by_key("bluegrass").unwrap();
    for t in &blue.tracks {
        println!(
            "bluegrass {}: {:?} program {} sound {:?}",
            t.name,
            t.instrument,
            t.program(),
            adua_audio::audio::Timbre::of_track(t)
        );
    }
}

#[test]
fn the_caged_tab_draws_and_the_other_tabs_leave_it() {
    let mut r = on_the_demo();
    r.app.open_caged();
    r.frames(3);
    let cs = &r.app.tools.chord_scales;
    assert!(cs.open && cs.caged && cs.mode == chordscales::Mode::Chords);
    // Opening the tool another way, or jumping to a chord, is the ordinary Chords tab again.
    r.app.open_chord_scales(chordscales::Mode::Chords);
    assert!(!r.app.tools.chord_scales.caged);
    r.app.open_caged();
    r.app.tools.chord_scales.goto_chord(7, 0);
    assert!(!r.app.tools.chord_scales.caged);
}

/// The window goes to the selected track's instrument and tuning, and a choice made by hand
/// stays until the track changes.
#[test]
fn chords_and_scales_follows_the_selected_track() {
    let mut r = on_the_demo();
    let mut tracks: Vec<Track> = [
        Instrument::SteelGuitar,
        Instrument::Banjo,
        Instrument::Mandolin,
        Instrument::Piano,
    ]
    .iter()
    .map(|&i| Track::of_instrument(i, "T"))
    .collect();
    // A guitar in Drop D is none of the window's rows but its own.
    tracks[0].tuning[5] = 38;
    tracks.push(Track::of_instrument(Instrument::Bass, "B"));
    for t in &mut tracks {
        t.bars = vec![];
    }
    r.app.doc.song.tracks = tracks;
    r.app.doc.song.normalize();
    r.app.doc.cursor.bar = 0;
    r.app.doc.cursor.beat = 0;
    r.app.open_chord_scales(chordscales::Mode::Chords);
    let on = |r: &mut Rig, track: usize| {
        r.app.doc.cursor.track = track;
        r.frames(3);
        chordscales::choice_names(r.app.tools.chord_scales.tuning, &r.app)
    };
    // The guitar is in Drop D, which the window knows by name.
    assert_eq!(on(&mut r, 0), ("Guitar".to_string(), "Drop D".to_string()));
    assert_eq!(on(&mut r, 1), ("Banjo".to_string(), "Open G".to_string()));
    assert_eq!(
        on(&mut r, 2),
        ("Mandolin".to_string(), "Standard".to_string())
    );
    // A choice made by hand stays while the track stays...
    r.app.tools.chord_scales.tuning = 9;
    r.frames(3);
    assert_ne!(
        chordscales::choice_names(r.app.tools.chord_scales.tuning, &r.app),
        ("Mandolin".to_string(), "Standard".to_string())
    );
    let chosen = r.app.tools.chord_scales.tuning;
    r.frames(3);
    assert_eq!(r.app.tools.chord_scales.tuning, chosen);
    // ...a track with no neck (the piano) leaves it alone, and the next track with one takes over.
    r.app.doc.cursor.track = 3;
    r.frames(3);
    assert_eq!(r.app.tools.chord_scales.tuning, chosen);
    assert_eq!(on(&mut r, 4), ("Bass".to_string(), "Standard".to_string()));
    // A guitar tuned in a way the window has no row for gets the "Current track" row.
    r.app.doc.song.tracks[0].tuning = vec![64, 59, 55, 50, 45, 41];
    r.app.doc.cursor.track = 3;
    r.frames(3);
    assert_eq!(on(&mut r, 0).0, "Current track");
}

/// Put on beat refuses a fingering made for another tuning, even with the same number of strings.
#[test]
fn put_on_beat_refuses_another_tuning_with_the_same_strings() {
    let mut r = on_the_demo();
    let mut t = Track::of_instrument(Instrument::Mandolin, "Mandolin");
    t.bars = vec![];
    r.app.doc.song.tracks = vec![t];
    r.app.doc.song.normalize();
    r.app.doc.cursor.track = 0;
    r.app.doc.cursor.bar = 0;
    r.app.doc.cursor.beat = 0;
    r.frames(3);
    let (mandolin, bass) = (vec![55, 62, 69, 76], vec![28, 33, 38, 43]);
    r.app.put_chord("G".into(), &[0, 0, 2, 3], Some(&bass));
    assert!(
        r.app.cur_beat().chord.is_none(),
        "put on a mandolin from the bass's neck"
    );
    assert!(
        r.app.status.contains("EADG") && r.app.status.contains("GDAE"),
        "{}",
        r.app.status
    );
    r.app.put_chord("G".into(), &[0, 0, 2, 3], Some(&mandolin));
    assert_eq!(r.app.cur_beat().chord.as_deref(), Some("G"));
}

/// Markup is ink over the pages only: drawn with the mouse anywhere (nothing is selected), not the
/// music, not its undo steps, not "modified", and gone when another score is opened.
#[test]
fn markup_ink_never_touches_the_score() {
    use crate::markup::Tool;
    let mut r = on_the_demo();
    let steps = r.app.doc.history.undo.len();
    let song = r.app.doc.song.clone();
    r.frames(3);
    // With no tool the mouse works as before: a drag on the page selects, not draws.
    let drag = |r: &mut Rig, from: Pos2, to: Pos2| {
        r.frame(vec![Event::PointerMoved(from)]);
        r.frame(vec![Event::PointerButton {
            pos: from,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        for k in 1..=6 {
            let at = from + (to - from) * (k as f32 / 6.0);
            r.frame(vec![Event::PointerMoved(at)]);
        }
        r.frame(vec![Event::PointerButton {
            pos: to,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        r.frames(2);
    };
    drag(&mut r, Pos2::new(600.0, 420.0), Pos2::new(760.0, 470.0));
    assert!(r.app.doc.markup.strokes.is_empty());
    // With the pen, the same drag draws a line of ink and leaves the cursor and the selection alone.
    r.app.doc.cursor.sel_anchor = None;
    let cursor = (
        r.app.doc.cursor.track,
        r.app.doc.cursor.bar,
        r.app.doc.cursor.beat,
    );
    r.app.doc.markup.pick(Tool::Pen(1));
    drag(&mut r, Pos2::new(600.0, 420.0), Pos2::new(760.0, 470.0));
    assert_eq!(r.app.doc.markup.strokes.len(), 1, "one line drawn");
    assert!(r.app.doc.markup.strokes[0].pts.len() >= 3);
    assert_eq!(
        (
            r.app.doc.cursor.track,
            r.app.doc.cursor.bar,
            r.app.doc.cursor.beat
        ),
        cursor
    );
    assert!(r.app.doc.cursor.sel_anchor.is_none());
    assert!(!r.app.doc.dirty, "drawing made the score modified");
    assert_eq!(r.app.doc.history.undo.len(), steps);
    assert!(r.app.doc.song == song);
    // A second line, then the eraser over the first takes just that one.
    drag(&mut r, Pos2::new(600.0, 380.0), Pos2::new(760.0, 395.0));
    assert_eq!(r.app.doc.markup.strokes.len(), 2);
    r.app.doc.markup.pick(Tool::Eraser);
    drag(&mut r, Pos2::new(600.0, 420.0), Pos2::new(760.0, 470.0));
    assert_eq!(r.app.doc.markup.strokes.len(), 1);
    r.app.doc.markup.undo();
    assert_eq!(r.app.doc.markup.strokes.len(), 2);
    // With the markup hidden the mouse is the score's again: a drag draws nothing (and is not
    // taken by the eraser either), even with a tool in hand.
    r.app.doc.markup.shown = false;
    assert!(!r.app.doc.markup.drawing());
    drag(&mut r, Pos2::new(600.0, 420.0), Pos2::new(760.0, 540.0));
    assert_eq!(r.app.doc.markup.strokes.len(), 2);
    r.app.doc.markup.pick(Tool::Pen(1));
    assert!(
        r.app.doc.markup.shown && r.app.doc.markup.drawing(),
        "picking a tool shows the markup and draws"
    );
    // A new score has none, and no tool in hand.
    r.app.new_song();
    r.frames(3);
    assert!(
        r.app.doc.markup.strokes.is_empty()
            && !r.app.doc.markup.can_undo()
            && r.app.doc.markup.tool == Tool::Off
    );
}

/// In markup mode the keyboard doesn't edit the score: Esc leaves the mode, Ctrl+Z undoes the markup.
#[test]
fn markup_mode_keeps_the_keyboard_off_the_score() {
    use crate::markup::Tool;
    let mut r = on_the_demo();
    r.frames(3);
    let song = r.app.doc.song.clone();
    assert!(!r.app.marking());
    r.app.doc.markup.pick(Tool::Pen(0));
    r.frames(3);
    assert!(r.app.marking());
    // The Markup tab is the one showing.
    assert_eq!(r.app.ribbon.tab_name(), "Markup");
    type_digit(&mut r, Key::Num5, "5");
    r.key(Key::Delete, Modifiers::NONE);
    r.key(Key::ArrowRight, Modifiers::NONE);
    assert!(
        r.app.doc.song == song,
        "a key edited the score in markup mode"
    );
    // Ctrl+Z undoes the markup, not the score.
    r.app.doc.markup.touch(0, [10.0, 10.0]);
    r.app.doc.markup.touch(0, [40.0, 30.0]);
    r.app.doc.markup.lift();
    assert_eq!(r.app.doc.markup.strokes.len(), 1);
    r.key(Key::Z, Modifiers::COMMAND);
    assert!(r.app.doc.markup.strokes.is_empty());
    r.key(Key::Y, Modifiers::COMMAND);
    assert_eq!(r.app.doc.markup.strokes.len(), 1);
    // Esc ends the mode, and the keyboard is the score's again.
    r.key(Key::Escape, Modifiers::NONE);
    r.frames(3);
    assert!(!r.app.marking() && r.app.doc.markup.tool == Tool::Off);
    assert_eq!(r.app.doc.markup.strokes.len(), 1, "the ink stays");
}

#[test]
fn the_user_guide_shows_over_a_chord_chart() {
    let mut r = Rig::new();
    r.app.request(Pending::NewChart);
    r.frames(3);
    assert!(r.app.doc.chart.is_some() && !r.app.browse.show);
    // Help > User Guide.
    r.app.help.guide_open = true;
    r.frames(3);
    assert!(
        r.ctx
            .memory(|m| m.area_rect(egui::Id::new(Some("Adua user guide"))))
            .is_some()
    );
}

/// Moving, copying and removing tracks while the song plays leaves each one's mixer with it.
#[test]
fn the_mixer_follows_its_track_when_tracks_move_during_playback() {
    let mut r = song_with_a_note();
    r.app.doc.song = Song::demo();
    r.app.doc.cursor.track = 0;
    r.app.doc.song.tracks[0].volume = 0.9;
    r.app.doc.song.tracks[1].volume = 0.4;
    r.app.play.sound_allowed = false;
    r.app.play();
    // The player is silent, so mark it playing as a device would have it.
    r.app.play.playing = true;
    let tracks = r.app.doc.song.tracks.len();
    r.app.play.slots = r
        .app
        .new_slots(&crate::audio::levels(&r.app.doc.song.tracks));
    let volumes = |r: &Rig| {
        r.app
            .mixer
            .sent_levels
            .0
            .iter()
            .map(|l| l.volume)
            .collect::<Vec<_>>()
    };
    r.app.move_track(1);
    r.app.doc.song.tracks[0].volume = 0.2; // The track that was second.
    r.app.sync_track_mix();
    assert_eq!(volumes(&r)[..2], [0.9, 0.2]);
    assert_eq!(r.app.places()[..2], [Some(1), Some(0)]);
    // A copy is a track of its own, not heard until the next Play.
    r.app.duplicate_track();
    r.app.doc.song.tracks[2].volume = 0.1;
    r.app.sync_track_mix();
    assert_eq!(volumes(&r).len(), tracks);
    assert_eq!(volumes(&r)[..2], [0.9, 0.2]);
    // A removed track keeps what it had; undo brings it back to its slot.
    r.app.doc.cursor.track = 0;
    r.app.remove_track();
    r.app.sync_track_mix();
    assert_eq!(volumes(&r)[..2], [0.9, 0.2]);
    assert_eq!(r.app.places()[1], None);
    r.app.do_undo();
    assert_eq!(r.app.places()[1], Some(0));
}

#[test]
fn ctrl_alt_d_turns_design_mode_on_and_off_and_widths_reset_with_undo() {
    let mut r = song_with_a_note();
    assert!(!r.app.view.design);
    press(&mut r, Key::D, CA);
    assert!(r.app.view.design, "Ctrl+Alt+D turns design mode on");
    // The controls draw over a few frames of the score without trouble.
    r.frames(3);
    press(&mut r, Key::D, CA);
    assert!(!r.app.view.design, "and off again");
    // Spacing Tools > Reset Bar Widths puts every width back, and one undo brings them back.
    r.app.doc.song.master[0].stretch = 1.5;
    r.app.reset_design_spacing();
    assert_eq!(r.app.doc.song.master[0].stretch, 1.0);
    r.app.do_undo();
    assert_eq!(r.app.doc.song.master[0].stretch, 1.5);
}

#[test]
fn an_update_waits_for_the_unsaved_question_and_cancelling_it_cancels_the_update() {
    let mut r = Rig::new();
    r.app.request(Pending::Demo);
    r.frames(2);
    r.app.doc.dirty = true;
    super::notice::answer_next(&[super::notice::Unsaved::Cancel]);
    r.app.finish_a_download();
    r.frames(3);
    assert_eq!(r.app.update_state(), (false, None), "{}", r.app.status);
    assert!(!r.app.win.quitting && r.app.doc.dirty);
    assert!(
        r.app.status.contains("update was cancelled"),
        "{}",
        r.app.status
    );
    // Discarding the changes goes on to quit, with the update waiting for the window to close.
    super::notice::answer_next(&[super::notice::Unsaved::DontSave]);
    r.app.finish_a_download();
    r.frames(3);
    assert!(r.app.win.quitting);
    assert!(r.app.update_state().0);
    // An update that can't be started keeps Adua open and says why.
    assert!(!r.app.install_waiting_update());
    let (waiting, why) = r.app.update_state();
    assert!(
        !waiting && why.is_some_and(|w| w.contains("couldn't be started")),
        "{why:?}"
    );
    assert!(!r.app.win.quitting);
}

#[test]
fn a_group_folded_in_a_narrow_window_opens_and_works() {
    use crate::model::PickStroke;
    let mut r = Rig::new();
    r.width = 900.0;
    r.app.request(Pending::Demo);
    r.frames(3);
    // The Note tab; at this width its groups after Beats fold into one button each.
    r.click(216.0, 17.0);
    r.frames(3);
    assert_eq!(r.app.cur_beat().pick, PickStroke::None);
    // Pick opens a row of buttons under it; the first is Down.
    r.click(648.0, 80.0);
    r.click(640.0, 130.0);
    assert_ne!(
        r.app.cur_beat().pick,
        PickStroke::None,
        "Down in the folded Pick group worked"
    );
    // Duration holds dropdowns of its own: open it, then Duration, then choose a length.
    let before = r.app.cur_beat().dur;
    r.click(408.0, 80.0);
    r.click(465.0, 105.0);
    r.click(455.0, 136.0);
    assert_ne!(
        r.app.cur_beat().dur,
        before,
        "a dropdown inside a folded group can be used"
    );
}

#[test]
fn falling_notes_are_set_for_one_track_at_a_time_and_start_off() {
    let mut r = Rig::new();
    r.app.request(Pending::Demo);
    r.frames(3);
    r.app.doc.song = super::home::band_song();
    r.app.doc.cursor.track = 1;
    r.frames(2);
    // Every track starts on the score.
    assert!(!r.app.falling_on() && !r.app.falling_shown());
    // The button changes the piano's view, and only the piano's.
    r.app.set_falling(true);
    r.frames(3);
    assert!(r.app.falling_unusable().is_none() && r.app.falling_shown());
    r.app.doc.cursor.bar = 1;
    r.frames(3);
    assert!(r.app.falling_shown());
    r.app.doc.cursor.track = 2;
    r.frames(2);
    assert!(
        !r.app.falling_on() && !r.app.falling_shown(),
        "the guitar is still on the score"
    );
    r.app.doc.cursor.track = 1;
    r.frames(2);
    assert!(r.app.falling_shown(), "the piano is as it was left");
    // Vocals can't be drawn: the score stays, whatever is asked.
    r.app.doc.cursor.track = 0;
    r.app.set_falling(true);
    r.frames(2);
    assert!(r.app.falling_unusable().is_some() && !r.app.falling_shown());
    // Back to the score for the piano.
    r.app.doc.cursor.track = 1;
    r.app.set_falling(false);
    r.frames(2);
    assert!(!r.app.falling_shown());
}

#[test]
fn falling_notes_draw_fretted_and_drum_tracks_too() {
    let mut r = Rig::new();
    r.app.request(Pending::Demo);
    r.frames(3);
    r.app.doc.song = super::home::band_song();
    // Guitar, bass, then drums: each is drawn, with its own lanes, and with the song stopped.
    for track in [2, 3, 4] {
        r.app.doc.cursor.track = track;
        r.app.set_falling(true);
        r.app.doc.cursor.bar = 0;
        r.app.doc.cursor.beat = 0;
        r.frames(3);
        assert!(r.app.falling_shown(), "track {track}");
        r.app.doc.cursor.bar = 1;
        r.frames(3);
    }
}

#[test]
fn a_previewed_song_plays_from_the_start_screen_alone_or_one_track_at_a_time() {
    let mut r = Rig::new();
    r.app.browse.preview = Some((
        "example".into(),
        home::Preview::Song(Box::new(Song::demo())),
    ));
    // One track alone: the others are turned down.
    let song = Song::demo();
    let (live, _) = App::listening_song(&song, Some(1));
    let heard: Vec<bool> = audio::levels(&live.tracks)
        .iter()
        .map(|l| l.volume > 0.0)
        .collect();
    assert_eq!(heard, vec![false, true]);
    let (all, _) = App::listening_song(&song, None);
    assert!(audio::levels(&all.tracks).iter().all(|l| l.volume > 0.0));
    // The play button starts it without opening anything, and leaving the start screen stops it.
    r.app.listen();
    assert!(r.app.browse.listening);
    assert!(r.app.browse.show, "the start screen is still there");
    r.app.browse.show = false;
    r.frame(vec![]);
    assert!(!r.app.browse.listening);
    // A stop of its own.
    r.app.browse.show = true;
    r.app.listen();
    r.app.stop_listening();
    assert!(!r.app.browse.listening);
}

#[test]
fn refingering_keeps_the_pitches_and_undoes() {
    let mut r = on_the_demo();
    // A note far up the neck to start the demo with.
    let far = crate::model::Note::new(2, 19);
    r.app.doc.song.tracks[0].bars[0].beats[0].notes = vec![far];
    let before = r.app.doc.song.clone();
    r.app.open_refinger();
    r.frames(3);
    assert!(r.app.dialog_open());
    // Escape changes nothing.
    r.key(Key::Escape, Modifiers::NONE);
    assert!(r.app.refinger.is_none() && r.app.doc.song == before);
    r.app.open_refinger();
    r.frames(3);
    let dlg = r.app.refinger.take().unwrap();
    let made = r.app.refingered(&dlg);
    assert!(made.moved > 0);
    r.app.apply_refinger(made);
    r.frames(3);
    let pitches = |s: &Song| -> Vec<Vec<u8>> {
        let t = &s.tracks[0];
        t.bars
            .iter()
            .flat_map(|b| &b.beats)
            .map(|b| {
                let mut p: Vec<u8> = b.notes.iter().map(|n| t.pitch(n)).collect();
                p.sort_unstable();
                p
            })
            .collect()
    };
    assert!(r.app.doc.song != before);
    assert_eq!(pitches(&r.app.doc.song), pitches(&before));
    r.app.do_undo();
    assert!(r.app.doc.song == before);
}

#[test]
fn a_click_outside_the_command_palette_closes_it() {
    let mut r = on_the_demo();
    let before = r.app.doc.song.clone();
    for prefix in ["@", ">"] {
        r.app.open_palette_with(prefix);
        r.frames(3);
        // A click inside it (on its text box) leaves it open.
        r.click(r.width / 2.0, 105.0);
        assert!(r.app.cmdbar.open, "{prefix}");
        r.click(30.0, 500.0);
        assert!(!r.app.cmdbar.open, "{prefix}");
    }
    assert!(r.app.doc.song == before);
}

#[test]
fn unsaved_work_is_copied_as_time_passes() {
    let root = std::env::temp_dir().join(format!("adua-autosave-flow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut r = on_the_demo();
    r.app.start_recovery(&root);
    r.app.ensure_tab();
    r.app.doc.dirty = true;
    r.time = 100.0;
    r.frames(1);
    // Lost right afterwards: the copy asked for is still written.
    drop(r);
    let left = crate::recovery::left_behind(&root);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].files.len(), 1);
    drop(left);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_recent_file_is_previewed_once_a_thread_has_read_it() {
    let mut r = Rig::new();
    r.app.recent = vec!["samples/Morning Walk.gp".into()];
    r.app.browse.tab = 0;
    r.app.browse.show = true;
    r.frames(1);
    let waiting = std::time::Instant::now();
    while matches!(r.app.browse.preview, Some((_, home::Preview::Reading(..)))) {
        assert!(waiting.elapsed().as_secs() < 20, "still reading");
        std::thread::sleep(std::time::Duration::from_millis(5));
        r.frames(1);
    }
    assert!(matches!(
        r.app.browse.preview,
        Some((_, home::Preview::Song(_)))
    ));
}

#[test]
fn every_preferences_page_draws_and_restores_only_its_own_settings() {
    use super::prefs::Page;
    let mut r = Rig::new();
    r.app.open_prefs();
    for page in Page::ALL {
        r.app.tools.prefs_dlg.as_mut().unwrap().page = page;
        r.frames(2);
        assert!(r.app.tools.prefs_dlg.is_some(), "{page:?}");
    }
    r.app.prefs.ollama_on = true;
    r.app.prefs.claude_code_on = true;
    r.app.prefs.mcp_on = true;
    r.app.prefs.buffer = Some(512);
    r.app.prefs.midi_builtin_too = true;
    r.app.restore_page(Page::Ollama);
    r.app.restore_page(Page::Audio);
    assert!(!r.app.prefs.ollama_on && r.app.prefs.buffer.is_none());
    assert!(r.app.prefs.claude_code_on && r.app.prefs.mcp_on && r.app.prefs.midi_builtin_too);
    // The AI panel's button opens the page of the AI that answers.
    r.app.open_prefs_ai();
    let page = r.app.tools.prefs_dlg.as_ref().unwrap().page;
    assert_eq!(page, Page::ClaudeCode);
}

/// Puts a request from an AI app to the window; the reply is then in the file returned.
fn ai_asks(r: &mut Rig, tool: &str, arguments: serde_json::Value) -> std::path::PathBuf {
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let answer = std::env::temp_dir().join(format!("adua-asked-{}-{n}.answer", std::process::id()));
    let _ = std::fs::remove_file(&answer);
    let request = crate::mcp::link::Request::new(tool, arguments, answer.clone());
    let ctx = r.ctx.clone();
    r.app.take_request(&ctx, request);
    r.frames(2);
    answer
}

/// The reply, if one has been sent: whether it was done, and what it says.
fn reply(answer: &std::path::Path) -> Option<(bool, String)> {
    let data = std::fs::read(answer).ok()?;
    let _ = std::fs::remove_file(answer);
    let said: serde_json::Value = serde_json::from_slice(&data).ok()?;
    Some((said["ok"] == true, said["text"].as_str()?.to_string()))
}

#[test]
fn an_ai_apps_change_to_the_open_score_waits_for_apply() {
    use serde_json::json;
    let mut r = Rig::new();
    let bass = || {
        json!({ "path": "open", "instrument": "Electric Bass",
            "bars": [{ "bar": 2, "beats": [{ "length": 1, "notes": ["G1"] }] }] })
    };
    // On the start screen with nothing open there is no score to ask about.
    let answer = ai_asks(&mut r, "score_overview", json!({ "path": "open" }));
    let (ok, said) = reply(&answer).unwrap();
    assert!(!ok && said.contains("Nothing is open"), "{said}");

    r.app.browse.show = false;
    r.frames(2);
    let tracks = r.app.doc.song.tracks.len();
    let answer = ai_asks(&mut r, "score_overview", json!({ "path": "open" }));
    let (ok, said) = reply(&answer).unwrap();
    assert!(ok && said.contains("open in Adua"), "{said}");

    // Nothing changes, and nothing is answered, until the person presses a button.
    let first = ai_asks(&mut r, "add_track", bass());
    assert!(reply(&first).is_none());
    assert_eq!(r.app.doc.song.tracks.len(), tracks);
    let second = ai_asks(&mut r, "add_track", bass());
    assert!(reply(&second).unwrap().1.contains("earlier change"));
    // What the mixer is set to meanwhile is kept.
    r.app.doc.song.tracks[0].volume = 0.25;
    r.app.apply_asked();
    r.frames(2);
    let (ok, said) = reply(&first).unwrap();
    assert!(ok && said.contains("pressed Apply"), "{said}");
    assert_eq!(r.app.doc.song.tracks.len(), tracks + 1);
    assert_eq!(r.app.doc.song.tracks[0].volume, 0.25);
    assert_eq!((r.app.doc.cursor.track, r.app.doc.cursor.bar), (tracks, 1));
    assert!(r.app.doc.dirty && r.app.doc.undo());
    assert_eq!(r.app.doc.song.tracks.len(), tracks);

    let answer = ai_asks(&mut r, "add_track", bass());
    r.app.refuse_asked();
    assert!(reply(&answer).unwrap().1.contains("Cancel"));
    assert_eq!(r.app.doc.song.tracks.len(), tracks);

    // Edited since it was asked for: refused, and the edit stays.
    let answer = ai_asks(&mut r, "add_track", bass());
    r.app.edit(|song, _, _, _, _| song.title = "Mine".into());
    r.app.apply_asked();
    let (ok, said) = reply(&answer).unwrap();
    assert!(!ok && said.contains("changed or closed"), "{said}");
    assert_eq!(r.app.doc.song.tracks.len(), tracks);
    assert_eq!(r.app.doc.song.title, "Mine");

    // Another tab chosen meanwhile: the change goes to the score it was asked about.
    let answer = ai_asks(&mut r, "add_track", bass());
    r.app.begin_new_doc();
    r.app.doc.song = crate::model::Song::new_blank();
    r.app.reset_after_load();
    r.frames(2);
    r.app.apply_asked();
    assert!(reply(&answer).unwrap().0);
    assert_eq!(r.app.open.active, 0);
    assert_eq!(r.app.doc.song.tracks.len(), tracks + 1);

    // A change that wouldn't be right is refused at once, without asking.
    let answer = ai_asks(
        &mut r,
        "transpose",
        json!({ "path": "open", "semitones": -24 }),
    );
    let (ok, said) = reply(&answer).unwrap();
    assert!(!ok && said.contains("Nothing was changed"), "{said}");
}

#[test]
fn an_ai_app_makes_and_changes_a_chord_chart() {
    use serde_json::json;
    let mut r = Rig::new();
    let new = json!({ "path": "open", "new": true, "title": "River Road",
        "sections": [{ "name": "Verse 1", "text": "[G]Down by the [C]river" }] });
    // A new chart needs nothing open, and waits to be applied.
    let answer = ai_asks(&mut r, "write_chart", new);
    assert!(reply(&answer).is_none() && r.app.doc.chart.is_none());
    r.app.apply_asked();
    r.frames(2);
    assert!(reply(&answer).unwrap().0);
    let chart = |r: &Rig| r.app.doc.chart.as_ref().unwrap().doc.clone();
    assert_eq!(chart(&r).title, "River Road");
    assert!(r.app.doc.dirty && !r.app.browse.show);

    let answer = ai_asks(&mut r, "read_chart", json!({ "path": "open" }));
    assert!(reply(&answer).unwrap().1.contains("[G]Down by"));
    let answer = ai_asks(
        &mut r,
        "transpose",
        json!({ "path": "open", "semitones": 2 }),
    );
    assert!(reply(&answer).is_none());
    r.app.apply_asked();
    r.frames(2);
    assert!(reply(&answer).unwrap().0);
    assert!(chart(&r).sections[0].text.starts_with("[A]Down"));
    r.app.chart_undo();
    assert!(chart(&r).sections[0].text.starts_with("[G]Down"));

    // Edited since it was asked for: refused.
    let answer = ai_asks(
        &mut r,
        "write_chart",
        json!({ "path": "open", "tempo": 100 }),
    );
    r.app.doc.chart.as_mut().unwrap().doc.title = "Mine".into();
    r.app.apply_asked();
    assert!(!reply(&answer).unwrap().0);
    assert_eq!((chart(&r).title.as_str(), chart(&r).bpm), ("Mine", 90));
    let answer = ai_asks(&mut r, "read_bars", json!({ "path": "open" }));
    assert!(reply(&answer).unwrap().1.contains("work on scores"));
}
