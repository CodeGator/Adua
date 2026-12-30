//! The groups of fields that make up `App`, so that the window's state is not one list of
//! two hundred names.

use super::*;

/// Where playback is, and how it is set.
pub(super) struct Playback {
    pub(super) audio: Option<Audio>,
    pub(super) sound_allowed: bool,
    pub(super) playing: bool,
    pub(super) timeline: Vec<TimelineBar>,
    pub(super) start_offset: u64,
    pub(super) start_bar: usize,
    pub(super) beat: Option<(usize, usize)>,
    /// Where playback is: the bar and the exact tick within it.
    pub(super) tick: Option<(usize, f32)>,
    pub(super) secs: f32,
    pub(super) total_secs: f32,
    pub(super) metronome: bool,
    pub(super) count_in: bool,
    pub(super) looping: bool,
    pub(super) speed: f32,
    pub(super) master_volume: f32,
    /// The notes sounding now, for the fretboard and keyboard.
    pub(super) sounding: Vec<(usize, u8, u8)>,
    pub(super) last_pos: u64,
    pub(super) metro_flash: bool,
    /// During playback: the line of music the view last followed.
    pub(super) follow_sys: Option<usize>,
    pub(super) while_editing: bool,
    /// The tracks as they were when Play was last pressed: the player numbers its notes by
    /// their places then.
    pub(super) slots: Vec<Slot>,
}

/// One track of the song being played, in the player's order.
pub(super) struct Slot {
    pub(super) id: crate::model::TrackId,
    /// The MIDI channels its notes were given.
    pub(super) channels: Vec<u8>,
    /// What the player was told of it last, which stays if the track is taken away.
    pub(super) level: crate::audio::Level,
    pub(super) eq: crate::model::Equalizer,
    pub(super) gain: f32,
    pub(super) effects: crate::audio::TrackEffects,
}

/// The mixer: the equalizer window, the Focus knob, what the player was last sent.
pub(super) struct Mixer {
    /// The track whose equalizer window is open.
    pub(super) eq_track: Option<usize>,
    /// The mixer's Focus knob, -1..1: above 0 the selected track stands out (the others
    /// are turned down), below 0 it is pushed back.
    pub(super) focus: f32,
    /// The equalizers and track gains last sent to the player.
    pub(super) sent: (Vec<crate::model::Equalizer>, Vec<f32>),
    /// And the effect pedals.
    pub(super) sent_effects: Vec<crate::audio::TrackEffects>,
    /// The tracks' levels and the master volume last sent to the player.
    pub(super) sent_levels: (Vec<crate::audio::Level>, f32),
}

/// The speed trainer.
pub(super) struct Trainer {
    pub(super) open: bool,
    pub(super) on: bool,
    pub(super) start: f32,
    pub(super) end: f32,
    pub(super) step: f32,
}

/// What the MIDI input has played, between frames.
pub(super) struct MidiInput {
    /// Why a chosen MIDI port could not be opened.
    pub(super) error: Option<String>,
    /// Notes played on the MIDI input that are waiting for the rest of their chord.
    pub(super) pending: Vec<(u8, std::time::Instant)>,
    /// The page turns asked for by the MIDI input in this frame (true: on).
    pub(super) turns: Vec<bool>,
    /// The value each MIDI control sent last, to tell a press from the rest.
    pub(super) last: std::collections::HashMap<crate::midi::Control, u8>,
}

/// Help, About, updates and the user guide.
pub(super) struct HelpState {
    pub(super) show_help: bool,
    pub(super) show_about: bool,
    /// The About window's tab and the Open Source list.
    pub(super) about: about::AboutState,
    /// Help > Check for Updates.
    pub(super) update: update::UpdateState,
    pub(super) guide_open: bool,
    /// The section of the user guide asked for from its contents, until it is shown.
    pub(super) guide_goto: Option<&'static str>,
    /// The section of the user guide being read.
    pub(super) guide_at: &'static str,
    /// The user guide's pictures, as they are first shown.
    pub(super) guide_pictures: std::collections::HashMap<&'static str, egui::TextureHandle>,
}

/// The start screen (File > Browse).
pub(super) struct Browse {
    pub(super) show: bool,
    pub(super) tab: usize,
    pub(super) sel: usize,
    pub(super) search: String,
    pub(super) preview: Option<(String, home::Preview)>,
    /// The track of the previewed song to listen to alone (None: all of them).
    pub(super) track: Option<usize>,
    /// The previewed song is playing, from its play button.
    pub(super) listening: bool,
}

/// The Transpose window and its choices.
pub(super) struct TransposeWindow {
    pub(super) open: bool,
    pub(super) amt: i32,
    pub(super) all: bool,
    pub(super) sel_only: bool,
    pub(super) key: bool,
    pub(super) diatonic: bool,
}

/// The Voices window.
pub(super) struct VoiceWindow {
    pub(super) open: bool,
    pub(super) action: voices::VoiceAction,
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) range: voices::VoiceRange,
}

/// The Automation window.
pub(super) struct AutomationWindow {
    pub(super) open: bool,
    pub(super) sel: usize,
    pub(super) snap: bool,
    pub(super) drag: bool,
}

/// The window itself: full screen, a request to focus, closing.
pub(super) struct WindowState {
    pub(super) fullscreen: bool,
    pub(super) fullscreen_changed: bool,
    pub(super) focus_request: Option<String>,
    /// The window is closing for good (every question about unsaved changes is answered).
    pub(super) quitting: bool,
}

/// Where each panel is.
pub(super) struct Layout {
    /// Where each panel is: docked, tabbed or floating in the window (see `dock.rs`).
    pub(super) dock: egui_dock::DockState<dock::Pane>,
    /// The panels popped out into windows of their own (see `float.rs`).
    pub(super) popped: Vec<dock::Pane>,
    /// Where each panel's window was last, to open it there again (see `float.rs`).
    pub(super) places: Vec<(dock::Pane, [f32; 4])>,
    /// The panels whose window was drawn last frame (a window not drawn for a frame is gone).
    pub(super) live: Vec<dock::Pane>,
    /// The frame `live` was made in: if windows weren't drawn in the frame before this one (the
    /// start screen was up, say), they are gone and open afresh.
    pub(super) live_frame: u64,
    /// While the dock is being drawn it is out of `dock`; panel changes asked for then wait here
    /// (the panel, and whether to show it).
    pub(super) busy: bool,
    pub(super) cmds: Vec<(dock::Pane, bool)>,
    /// The layout as last saved, to save again only when it changed; `None` for pictures and
    /// tests, which never touch the person's file.
    pub(super) saved: Option<String>,
}

/// The command box (Ctrl+K).
pub(super) struct CommandBar {
    pub(super) open: bool,
    pub(super) text: String,
    pub(super) sel: usize,
    /// Drawn since it was opened, so a click outside it closes it (the click that
    /// opened it doesn't).
    pub(super) shown: bool,
}

/// How the score is shown: zoom, layout, scrolling.
pub(super) struct ViewState {
    pub(super) zoom: f32,
    /// The zoom follows the window's size (Fit to Width or Fit to Page).
    pub(super) zoom_fit: Option<zoom::ZoomFit>,
    /// Zoom > Custom: the percentage being typed, while its window is open.
    pub(super) zoom_custom: Option<u32>,
    /// 0 page vertical, 1 page horizontal, 2 page grid, 3 screen vertical, 4 screen horizontal.
    pub(super) mode: u8,
    /// The split view: which of the two score views (0 top, 1 bottom) was last clicked, and how
    /// much of the height the top one takes.
    pub(super) score_active: usize,
    pub(super) split_frac: f32,
    pub(super) follow: bool,
    /// Design mode: bar widths and bars per line can be changed on the score.
    pub(super) design: bool,
    pub(super) scroll_to_cursor: bool,
    /// Where the score was drawn last frame (toasts sit in it).
    pub(super) score_rect: egui::Rect,
    /// Where the Tracks panel was drawn last frame (none when it isn't showing).
    pub(super) tracks_rect: Option<egui::Rect>,
}

/// The Add Harmony window and the choices last made.
pub(super) struct HarmonyState {
    /// The Add Harmony window, when open, and the interval chosen last.
    pub(super) open: Option<harmonyui::HarmonyDlg>,
    pub(super) last: crate::harmony::Interval,
    pub(super) key_only: bool,
}

/// The small editing windows (time signature, key, clef, text...) and what they edit.
pub(super) struct PopupState {
    pub(super) which: Option<popups::Popup>,
    pub(super) bar: MasterBar,
    pub(super) beat: Beat,
    pub(super) note: Note,
    /// The clef window: the clef chosen, and whether the notes keep their pitch.
    pub(super) clef: BarClef,
    pub(super) transpose: bool,
    pub(super) text: String,
    pub(super) until_next: bool,
    /// The Bend and Whammy Bar windows: the curve being drawn.
    pub(super) curve: Vec<(u8, i16)>,
}

/// The Go To Bar window.
pub(super) struct GotoWindow {
    pub(super) open: bool,
    pub(super) text: String,
}

/// What only the picture and check runs use.
pub(super) struct PictureState {
    pub(super) screenshot: Option<PathBuf>,
    pub(super) frame: u64,
    pub(super) shot_requested: bool,
    /// Pictures for checks: the score's right-click menu shown by the cursor.
    pub(super) ctx_menu: bool,
    /// Pictures for checks: a bar number shown as if the mouse were over it.
    pub(super) bar_hover: Option<usize>,
    /// The icon list beside the track name is open (for checking pictures).
    pub(super) icon_menu_open: bool,
}

/// The lyrics view.
pub(super) struct LyricsView {
    pub(super) open: bool,
    pub(super) snap: bool,
}

/// What was cut or copied.
pub(super) struct Clipboards {
    pub(super) beats: Vec<Beat>,
    pub(super) bars: Vec<(MasterBar, Vec<Bar>)>,
    pub(super) last_copy_all: bool,
    /// Something was copied this frame: mark the system clipboard so pasting is offered.
    pub(super) mark: bool,
}

/// Undo and redo.
pub(super) struct History {
    pub(super) undo: Vec<Song>,
    pub(super) redo: Vec<Song>,
}

/// The song showing, and the file it belongs to.
pub(super) struct OpenFile {
    pub(super) song: Song,
    pub(super) path: Option<PathBuf>,
    pub(super) dirty: bool,
    /// Where to suggest saving a Guitar Pro file opened in another format.
    pub(super) save_hint: Option<PathBuf>,
}

/// Where editing happens.
pub(super) struct Cursor {
    pub(super) track: usize,
    pub(super) bar: usize,
    pub(super) beat: usize,
    pub(super) string: usize,
    /// The voice being edited (0 = voice 1).
    pub(super) voice: usize,
    pub(super) sel_anchor: Option<(usize, usize)>,
    /// Staff position of the cursor when it is in the notation staff (None = in the tab).
    pub(super) std: Option<i32>,
}

/// The open files.
pub(super) struct Tabs {
    /// The open files, one per tab. The showing tab's data is in the fields above
    /// (its entry here is None); the others are kept here.
    pub(super) tabs: Vec<Option<tabs::Doc>>,
    pub(super) active: usize,
}

/// The tools and the windows that open over the score.
pub(super) struct ToolWindows {
    pub(super) tuner: tuner::TunerDlg,
    /// The Batch Converter window, when open.
    pub(super) batch: Option<batch::BatchDlg>,
    pub(super) directions_open: bool,
    /// The Audio Note Settings window, while it is open.
    pub(super) audio_notes: Option<audionotes::AudioNotes>,
    /// The Add Track window.
    pub(super) add_track: addtrack::AddTrack,
    pub(super) tuning_dlg: Option<tuning::TuningDlg>,
    pub(super) chord_open: bool,
    pub(super) chord_ed: chordedit::ChordEd,
    /// The chord diagram library window (Chords button of the palette).
    pub(super) chord_lib_open: bool,
    /// The Chords & Scales tool.
    pub(super) chord_scales: chordscales::ChordScales,
    pub(super) circle: circle::Circle,
    pub(super) keyfit: keyfitui::KeyFit,
    /// The Stylesheet window, while open.
    pub(super) style_dlg: Option<stylesheet::StyleDlg>,
    /// The PDF / PNG export window, while open.
    pub(super) export_dlg: Option<printing::ExportDlg>,
    /// The print preview window, while open.
    pub(super) print_preview: Option<printing::PrintPreview>,
    /// The Special Paste window, while open.
    pub(super) special_paste: Option<clipmenu::SpecialPaste>,
    /// The Preferences window, while open.
    pub(super) prefs_dlg: Option<prefs::PrefsDlg>,
    /// The Sound Automations window is open.
    pub(super) sound_changes_open: bool,
    /// What the Sound Automations window has changed so far, until OK.
    pub(super) sound_draft: Option<super::soundchanges::Draft>,
    /// The Ear Training tool.
    pub(super) ear: earui::Ear,
    /// The pitch trainer, on Ear Training's Pitch tab.
    pub(super) pitch: pitchui::PitchTrainer,
    /// The Set List window, while open.
    pub(super) set_list: Option<setlistui::SetListWindow>,
}
