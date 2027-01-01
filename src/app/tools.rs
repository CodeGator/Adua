//! Tool windows: directions, add track, chords, scales, lyrics, command palette,
//! speed trainer and the built-in user guide.

use super::App;
use crate::model::*;
use crate::num;
use egui::{Align2, RichText, Vec2};
use std::collections::HashMap;

pub const NOTE_NAMES: [&str; 12] = [
    "C",
    "C\u{266F}",
    "D",
    "E\u{266D}",
    "E",
    "F",
    "F\u{266F}",
    "G",
    "A\u{266D}",
    "A",
    "B\u{266D}",
    "B",
];

/// Chord types: name suffix and intervals from the root.
pub const CHORD_TYPES: [(&str, &[u8]); 16] = [
    ("", &[0, 4, 7]),
    ("m", &[0, 3, 7]),
    ("7", &[0, 4, 7, 10]),
    ("maj7", &[0, 4, 7, 11]),
    ("m7", &[0, 3, 7, 10]),
    ("5", &[0, 7]),
    ("sus2", &[0, 2, 7]),
    ("sus4", &[0, 5, 7]),
    ("dim", &[0, 3, 6]),
    ("aug", &[0, 4, 8]),
    ("6", &[0, 4, 7, 9]),
    ("m6", &[0, 3, 7, 9]),
    ("add9", &[0, 2, 4, 7]),
    ("9", &[0, 2, 4, 7, 10]),
    ("m7b5", &[0, 3, 6, 10]),
    ("dim7", &[0, 3, 6, 9]),
];

/// Names the chord formed by a set of pitches, if it matches a known shape.
pub fn detect_chord(pitches: &[u8]) -> Option<String> {
    if pitches.len() < 2 {
        return None;
    }
    let bass = *pitches.iter().min()? % 12;
    let mut pcs: Vec<u8> = pitches.iter().map(|p| p % 12).collect();
    pcs.sort();
    pcs.dedup();
    let mut best: Option<(i32, String)> = None;
    for root in 0..12u8 {
        for (suffix, iv) in CHORD_TYPES {
            let shape: Vec<u8> = iv.iter().map(|i| (root + i) % 12).collect();
            if !pcs.iter().all(|p| shape.contains(p)) {
                continue;
            }
            let missing = num::fit::<i32>(shape.iter().filter(|s| !pcs.contains(s)).count());
            // Prefer complete chords, root in the bass, simple shapes.
            let score = missing * 10 + if root == bass { 0 } else { 3 } + num::fit::<i32>(iv.len());
            if missing <= 1 && best.as_ref().map(|b| score < b.0).unwrap_or(true) {
                let mut name = format!("{}{}", NOTE_NAMES[root as usize], suffix);
                if root != bass {
                    name = format!("{}/{}", name, NOTE_NAMES[bass as usize]);
                }
                best = Some((score, name));
            }
        }
    }
    best.map(|b| b.1)
}

/// The commands offered by the command palette.
pub type Cmd = fn(&mut App);

pub fn commands() -> Vec<(&'static str, Cmd)> {
    vec![
        ("tour: Take the tour of the window", |a| a.start_tour()),
        ("ai: Show or hide the AI assistant", |a| {
            a.toggle_panel(super::dock::Pane::Ai)
        }),
        ("add-bar: Insert a bar after this one", |a| {
            a.insert_bar(a.doc.cursor.bar + 1)
        }),
        ("delete-bar: Delete this bar", |a| {
            a.delete_bar(a.doc.cursor.bar)
        }),
        ("palm-mute: Palm mute", |a| {
            a.toggle_note_flag("Palm mute", |n| &mut n.palm_mute)
        }),
        ("let-ring: Let ring", |a| {
            a.toggle_note_flag("Let ring", |n| &mut n.let_ring)
        }),
        ("dead-note: Dead note", |a| {
            a.toggle_note_flag("Dead note", |n| &mut n.dead)
        }),
        ("hammer-on-pull-off: Hammer-on / pull-off", |a| {
            a.toggle_note_flag("Hammer-on / pull-off", |n| &mut n.hammer)
        }),
        ("slide: Legato slide", |a| {
            a.toggle_note_flag("Slide", |n| &mut n.slide)
        }),
        ("vibrato: Vibrato", |a| {
            a.toggle_note_flag("Vibrato", |n| &mut n.vibrato)
        }),
        ("bend: Bend (cycles full, half...)", |a| a.cycle_bend()),
        ("harmonic: Natural harmonic", |a| {
            a.toggle_note_flag("Natural harmonic", |n| &mut n.harmonic)
        }),
        ("tie-note: Tie note", |a| {
            a.toggle_note_flag("Tie", |n| &mut n.tie)
        }),
        ("rest: Make a rest", |a| {
            a.edit(|s, t, b, j, _| s.tracks[t].bars[b].beats[j].notes.clear())
        }),
        ("fermata: Fermata", |a| {
            a.beat_edit(|b| b.fermata = !b.fermata)
        }),
        ("crescendo: Crescendo", |a| {
            a.beat_edit(|b| {
                b.hairpin = if b.hairpin == Hairpin::Crescendo {
                    Hairpin::None
                } else {
                    Hairpin::Crescendo
                }
            })
        }),
        ("decrescendo: Decrescendo", |a| {
            a.beat_edit(|b| {
                b.hairpin = if b.hairpin == Hairpin::Diminuendo {
                    Hairpin::None
                } else {
                    Hairpin::Diminuendo
                }
            })
        }),
        ("fade-in: Fade in", |a| {
            a.beat_edit(|b| b.fade_in = !b.fade_in)
        }),
        ("tremolo-picking: Tremolo picking", |a| {
            a.beat_edit(|b| b.tremolo = !b.tremolo)
        }),
        ("double-barline: Double bar line", |a| {
            a.bar_edit(|m| m.double_bar = !m.double_bar)
        }),
        ("repeat-open: Start repeat", |a| {
            a.bar_edit(|m| m.repeat_open = !m.repeat_open)
        }),
        ("repeat-close: End repeat", |a| {
            a.bar_edit(|m| m.repeat_close = if m.repeat_close > 0 { 0 } else { 2 })
        }),
        ("force-break-line: New line after this bar", |a| {
            a.toggle_line_break()
        }),
        ("triplet-feel: Triplet feel", |a| {
            a.bar_edit(|m| m.triplet_feel = !m.triplet_feel)
        }),
        ("direction: Directions (Segno, Coda, D.C., D.S.)", |a| {
            a.tools.directions_open = true
        }),
        ("chord: Chord name and diagram", |a| a.open_chord_tool()),
        ("lyrics: Lyrics editor", |a| a.lyrics.open = true),
        ("transpose: Transpose", |a| a.xpose.open = true),
        ("harmony: Add harmony", |a| a.open_harmony()),
        ("refinger: Re-finger", |a| a.open_refinger()),
        ("scales: Chords & Scales", |a| {
            a.open_chord_scales(super::chordscales::Mode::Scales)
        }),
        ("caged: CAGED shapes", |a| a.open_caged()),
        ("circle: Circle of Fifths", |a| a.open_circle()),
        ("section: Name this section", |a| a.edit_section()),
        ("go-to: Go to a bar", |a| a.goto.open = true),
        ("check-bars: Check bar duration", |a| a.check_bar_duration()),
        ("complete-bars: Complete bars with rests", |a| {
            a.complete_bars()
        }),
        ("add-track: Add a track", |a| a.open_add_track(false)),
        ("tempo: Edit the tempo (automations)", |a| {
            a.open_automations(a.doc.cursor.bar)
        }),
        ("move-voice: Move the note(s) to voice 2", |a| {
            a.move_to_voice(1)
        }),
        ("swap-voices: Move, copy or swap voices", |a| {
            a.voice_ui.open = true
        }),
        ("duplicate-track: Duplicate this track", |a| {
            a.duplicate_track()
        }),
        ("multitrack: Show all tracks / one track", |a| {
            a.single_track = !a.single_track
        }),
        ("fretboard: Show or hide the fretboard", |a| {
            a.toggle_panel(super::dock::Pane::Fretboard)
        }),
        ("bass: Show or hide the bass view", |a| {
            let pane = super::dock::Pane::Bass;
            match a.view_unusable(pane) {
                None => a.toggle_panel(pane),
                Some(why) => a.refuse(why),
            }
        }),
        ("mandolin: Show or hide the mandolin view", |a| {
            let pane = super::dock::Pane::Mandolin;
            match a.view_unusable(pane) {
                None => a.toggle_panel(pane),
                Some(why) => a.refuse(why),
            }
        }),
        ("banjo: Show or hide the banjo view", |a| {
            let pane = super::dock::Pane::Banjo;
            match a.view_unusable(pane) {
                None => a.toggle_panel(pane),
                Some(why) => a.refuse(why),
            }
        }),
        ("violin: Show or hide the violin view", |a| {
            let pane = super::dock::Pane::Violin;
            match a.view_unusable(pane) {
                None => a.toggle_panel(pane),
                Some(why) => a.refuse(why),
            }
        }),
        ("keyboard: Show or hide the keyboard", |a| {
            a.toggle_panel(super::dock::Pane::Keyboard)
        }),
        ("drumkit: Show or hide the drum kit view", |a| {
            let pane = super::dock::Pane::Kit;
            match a.view_unusable(pane) {
                None => a.toggle_panel(pane),
                Some(why) => a.refuse(why),
            }
        }),
        ("drumstaff: Show or hide the drum staff view", |a| {
            let pane = super::dock::Pane::Drums;
            match a.view_unusable(pane) {
                None => a.toggle_panel(pane),
                Some(why) => a.refuse(why),
            }
        }),
        ("loop: Loop playback", |a| a.play.looping = !a.play.looping),
        ("metronome: Metronome", |a| {
            a.play.metronome = !a.play.metronome
        }),
        ("count-in: Count-in", |a| a.play.count_in = !a.play.count_in),
        ("play: Play / pause", |a| a.toggle_play()),
        ("play-from-start: Play from the beginning", |a| {
            a.play_from_start()
        }),
        ("zoom-in: Zoom in", |a| a.zoom_step(1)),
        ("zoom-out: Zoom out", |a| a.zoom_step(-1)),
        ("export-midi: Export MIDI", |a| a.export_midi()),
        ("export-ascii: Export ASCII tab", |a| a.export_ascii()),
        ("export-audio: Export audio (WAV)", |a| a.export_wav()),
        ("import-ascii: Import ASCII tab into a new track", |a| {
            a.import_ascii_dialog()
        }),
        ("save: Save", |a| a.save(false)),
        ("undo: Undo", |a| a.do_undo()),
        ("redo: Redo", |a| a.do_redo()),
        ("user-guide: Open the user guide", |a| {
            a.help.guide_open = true
        }),
    ]
}

/// Help > User Guide. Shortcuts are written as `({Act})`, the name of an action in
/// the shortcut list: the guide shows the person's key for it, and leaves the
/// brackets out when it has none (see `shortcuts::fill_keys`). Keys that can't be
/// changed (arrows, digits, Tab) are written as they are.
/// The user guide as (title, text) with the shortcuts filled in from the keymap, for the AI
/// assistant to answer questions about Adua from.
pub(super) fn guide_sections() -> Vec<(String, String)> {
    GUIDE
        .iter()
        .map(|(t, b)| (t.to_string(), super::shortcuts::fill_keys(b)))
        .collect()
}

const GUIDE: [(&str, &str); 43] = [
    (
        "The main screen",
        "At the top is the ribbon. File opens a page with the file commands (new, open, save, import, export, print, the stylesheet and Preferences), and the other tabs (Edit, Track, Bar, Note, Effects, Section, Tools, Sound, View, Markup, Window and Help) hold the rest as groups of buttons: Undo and Redo are on the Edit tab. Click the open tab again to fold the ribbon up, and click it once more to open it. When the window is narrow, the last groups fold into a button of their own that opens them. Under the ribbon is the toolbar: the start screen button, the three panel buttons (palette, tracks, settings), zoom and page layout, the transport buttons, a display with the track, bar, time signature, time and tempo, then loop, metronome, count-in and playback speed, and on the right the notation choice. The instrument views and the tuner are on the ribbon (View \u{25B8} Instruments, Tools \u{25B8} Tuner). The toolbar's icons are the same as the ribbon's. Under it is a tab for each open file. The editing palette is on the left, the score in the middle, the SONG and TRACK settings on the right, and the tracks list with the mixer and bar overview at the bottom. The start screen ({Browse}) offers new and recent files, templates and examples. Select a song and press the play button over its preview to hear it without opening it; the list under the preview picks one track to hear alone. While it shows, the ribbon is cut down to File, Tools and Help. With a score or chord chart open, Back at its top left ({Browse} again) returns to it. A short tour of the window is shown the first time Adua starts; Help \u{25B8} Take the Tour shows it again, and Preferences \u{25B8} General can show it at the next start.",
    ),
    (
        "Moving around",
        "Click anywhere in the score to place the cursor, or use the arrow keys: left and right move between beats, up and down between strings. Next bar ({NextBar}), previous bar ({PrevBar}), first bar ({FirstBar}) and last bar ({LastBar}) jump through the song, Go to a bar ({GoTo}) asks for a bar number, and next track ({NextTrack}) and previous track ({PrevTrack}) change track. Tab goes between standard notation and tablature and then on to the next track. {StepForward} and {StepBack} move a beat and play it. Click a square in the bar overview, a bar number or a section name to jump there. Drag across the score, or hold Shift with the arrow keys, to select beats; Select All is {SelectAll}.",
    ),
    (
        "Writing notes",
        "Put the cursor on a string in the tablature and type the fret number (type two digits quickly for frets above 9). In standard notation, 1 to 9 picks the string and 0 the best one. Shorter ({Shorter}) and longer ({Longer}) change the note's length; Rest ({Rest}) makes a rest, Dotted ({Dotted}) dots it, Triplet ({Triplet}) makes a triplet and Tie ({TieNote}) ties it. Insert a beat ({InsertBeat}) and delete the beats ({DeleteBeats}) are also on the Note tab, and {DeleteNote} deletes the note. Undo ({Undo}) and Redo ({Redo}) take changes back and forth. Moving right past the last beat adds a new beat with the same length, and a new bar when the bar is full. The instrument views (the View tab's Instruments list: fretboard, bass, mandolin, banjo, keyboard, drum kit and drum staff) also add notes when clicked.",
    ),
    (
        "Fretboard, bass, mandolin and banjo",
        "Each of these views shows the neck of an instrument. Open them from View \u{25B8} Instruments or View \u{25B8} Panels. Fretboard follows whichever stringed track you are on; Bass, Mandolin and Banjo are for tracks of those instruments, and are greyed out until the song has one (Track \u{25B8} Add Track). With the cursor on another kind of track, the view offers to go to the right one. The notes of the cursor's beat are shown on the strings, and during playback the notes that are sounding. Click a string at a fret to put that note on the beat, and click it again to take it off. A mandolin's strings are drawn in their pairs, and a banjo's short fifth string starts part way up the neck: its fret numbers count from its own open note. Violin is for violin tracks and works the same way on a neck with no frets showing, tuned G, D, A, E. Its dots show a suggested finger (0 an open string, 1 the first finger to 4 the little one) and the top right names the hand's position. The fingering is worked out from the notes, keeping the hand low and still; a finger number written on a note in the score comes first. It is a suggestion only, takes no account of bowing and isn't saved. Lines across the neck mark finger places, as tape does on a learner's violin. The gear button at the view's top left turns them off and sets their width, transparency and color, and which places are marked; to begin with they are the 1st, high 2nd, 3rd and 4th fingers.",
    ),
    (
        "Drums",
        "A song with a drum track has two drum views, in View \u{25B8} Instruments and View \u{25B8} Panels. Drum Kit is a picture of the kit from the player's seat: pieces flash as they are played, and a click puts a piece on the cursor's beat or takes it off (the snare's rim is a rim shot, the ride's middle its bell). A piece struck some other way says so (open, pedal, choke and so on), and percussion that isn't part of a kit is named in the top left corner. With the song stopped, the pieces of the cursor's beat stay lit. With the cursor on the drum track {KeyboardView} opens the other, Drum Staff. The staff at the top shows the kit and the list below it every percussion sound by its MIDI number. Click a sound to put it on the cursor's beat, click it again to take it off, and use < and > to move to the previous or next beat. In the score, move the cursor up and down to a line and press 1 to 9 to choose among the sounds written there; the view shows those numbers in boxes. The gear button chooses what the view shows, which names are written, which notes are marked and the text size.",
    ),
    (
        "Effects and symbols",
        "Use the palette, the Note and Effects tabs or the shortcuts: hammer-on ({Hammer}), slide ({Slide}), bend ({Bend}), vibrato ({Vibrato}), palm mute ({PalmMuteNote}), let ring ({LetRing}), dead note ({DeadNote}), ghost note ({Ghost}), harmonic ({NaturalHarmonic}), trill ({Trill}), fermata ({Fermata}; the Note tab's Fermata Length makes it short, medium or long, which changes how long it holds) and text above the beat ({Text}). The Note tab also has durations, dynamics, accidentals, semitone and octave moves, pickstrokes and octave signs; grace notes, tremolo, tapping, slap, pop, brush strokes and fade in are on the Effects tab. Bend (palette, Effects tab or {Bend}) and Whammy Bar (palette or Effects tab) open a window with a graph of the curve along the note or beat: choose a shape and a size to start from, then drag a point to move it, click an empty place to add one and right-click a point to remove it. The curve is drawn on the score, played and saved as you shaped it; .gc, .gp5 and .gp files keep it, though Guitar Pro itself holds only three values of a .gp curve. {TremoloBar} turns the usual whammy dip on or off.",
    ),
    (
        "Audio note settings",
        "Note \u{25B8} Audio Note Settings ({AudioNoteSettings}) changes how a note sounds without changing what is written. Duration is how long it lasts, as a percentage of its written length; Offset makes it start early (below 0) or late, in ticks, 480 to a quarter note; Relative Velocity makes it louder or softer in decibels. The window stays open while you move the cursor, and while it is open the notes with settings of their own have a blue circle. With several notes selected it shows the first one's values and a change applies to all of them. Click the arrows, or click in a box, type a number and press Return; Esc leaves the box as it was. Reset puts the notes back to normal. Playback and MIDI export use the settings and .gp files keep them; Guitar Pro 5 files can't. Notes of an arpeggio have no settings.",
    ),
    (
        "Lyrics and chords",
        "Track \u{25B8} Show Lyrics Editor: choose the bar the lyrics start at and type the words. Each syllable goes on the next beat with notes; separate syllables with a space or a hyphen, leave two spaces to skip a beat, join words with + to keep them together, and put [brackets] round text that isn't to be shown. Note \u{25B8} Chord ({Chord}) opens the chord window: build a chord by name, type and extension or type its name, pick a fingering, and show its diagram above the staff. The palette's Chords button lists the chords the track uses: click one to put it on the beat. A diagram from a Guitar Pro 4 or 5 file keeps the fret it starts at, and its barres are drawn across the strings.",
    ),
    (
        "Bars, repeats and directions",
        "Insert a bar ({InsertBar}) and delete a bar ({DeleteBar}), on the Bar tab, change every track at once. The Bar tab also sets the key signature ({KeySig}), time signature ({TimeSig}), triplet feel and double barline. A click on a clef, or the palette's clef button, sets this track's clef from here to the next change: treble, bass, alto or tenor, with an octave sign if wanted. Transpose on keeps each pitch; off keeps each place on the staff. Expression text takes a clef too (bass clef, C3). Repeat open ({RepeatOpen}) and repeat close ({RepeatClose}) mark repeats; alternate endings choose which pass plays a bar. Repeat the previous bar ({RepeatBar}) writes the repeat sign in one track. Multirest ({Multirest}) shows a run of empty bars as one when the track is shown alone. The Bar tab's Directions adds Segno, Coda and Fine signs and D.C. and D.S. jumps; playback follows them. Force Break Line ({ForceBreak}) starts a new line after the bar. Bars that are too short or too long are shaded red; the Tools tab's Check Bars ({CheckBars}) finds them, and its Complete Bars fills the short ones in the current track.",
    ),
    (
        "Sections",
        "Section \u{25B8} Edit ({Section}) names the bar's section; names written in [brackets] get a frame. Next section ({NextSection}) and previous section ({PrevSection}) move between sections. Click a section under the bar overview to jump to it, and double-click it to select it.",
    ),
    (
        "Tempo and automations",
        "Open the automations window with {Automations}, Bar \u{25B8} Tempo, Edit \u{25B8} Automations or by clicking a tempo. It is a graph of the tempo along the song: click to add a point, drag a point to change its tempo or bar, and press Delete to remove the selected one. Each point either holds until the next one or changes gradually towards it. Tempo is the only automation that can be edited.",
    ),
    (
        "Tracks and the mixer",
        "Add a track with {AddTrack}, the Track tab's Add or the + in the tracks list: stringed instruments, keyboards, vocals, orchestra instruments or drums. The Track tab duplicates, moves and deletes tracks, and right-clicking a track does too. Each row has show or hide (the eye, in multitrack view), mute, solo, volume, pan and an equalizer (EQ), with a master row below. The equalizer has presets, grouped by instrument, with the one that suits the track marked. All of these are heard at once while the song plays. With a MIDI output, volume, mute and solo apply from the next note, and the master volume sets the volume of all the device\u{2019}s channels. The TRACK settings set the colour, icon, names, notation (standard, tablature, numbered with the 2 button, one staff or a grand staff; switch the others off to show numbered notation alone, where 1 to 7 types that note of the key and 0 a rest, and chord names and text are not drawn; .gc and .gp files keep the choice), tuning and capo, the transposition (under More: what a written C sounds as, and in which octave; it changes the notation, not the sound), the sound (any General MIDI sound, with its score label in its card, opened by Effects under its name; the Instrument list under the name changes the instrument itself), the interpretation (playing style, palm mute, accentuation, auto let ring, auto brush and Stringed: on, a note stops when another starts on its string; off, it rings on) and, under SOUNDS, what plays the track: Built-in or MIDI. A Built-in track has the EQ button and effects. A MIDI track is one for a MIDI device: it has instead the MIDI settings (port, a first channel, a second channel for bends, slides and vibrato, and Force 11-16 for a channel per string) and, under Label and bank in its sound\u{2019}s card, the sound\u{2019}s bank (MSB and LSB). With a MIDI output chosen only the device plays it; with none the built-in sound does, without equalizer or effects, which are kept for when you switch back. .gp files keep the choice as Guitar Pro 8\u{2019}s RSE and MIDI buttons.",
    ),
    (
        "Changing instruments during a song",
        "A track can change its sound partway through, such as a guitar that becomes a trombone for a verse. In the TRACK settings, under SOUNDS, press + and choose the sound from its list; the \u{2715} beside it takes it off again. Then press A: the Sound Automations window lists the sound at the start and each change by its bar and its position in ticks. Click a note in the score and choose Add an automation at the cursor, choose the sound for each row, drag or type a bar or position to move a change, or press ✕ to take it away; OK keeps what you did and Cancel drops it. A change lasts until the next one, and the score names the new sound under the track's staff at that bar. Playback, MIDI output and MIDI export follow the changes, and .gp files keep them as Guitar Pro 8 does. Older .gp5 files and MusicXML can't hold a change inside a beat or between beats. A drum track changes between kits the same way: its + menu offers Jazz kit and Metal kit, our own voicings of the built-in drums (a higher, softer kit with a loose snare and a long dark ride; a deep clicking kick, a tight high snare and long bright cymbals). A kit that a file names Jazz or Metal (or Jazz(1)) plays as ours, but Guitar Pro 8 plays all its kits named Jazz or Metal as its one standard kit, so they sound alike there; any other kit plays as the standard one. A MIDI device plays the one kit on channel 10. Each sound can have effect pedals of its own: a graphic EQ, its tone; a compressor, which evens out loud and soft; a reverb, the sound of a room around the instrument; and a delay, its echoes. The first pedal added to a steel guitar brings Guitar Pro 8\u{2019}s usual two with it, the graphic EQ and the compressor, which you can take off. Under SOUNDS, press Effects under the sound\u{2019}s name, press + Add effect and choose one. The small pedal picture beside it opens the pedal, whose knobs turn as you drag them (a double click puts one back), and its name changes it for another. The graphic EQ has seven bands, 100 Hz to 6.4 kHz, and Level, each flat in its middle. The compressor has Gain (how hard it is driven), Ratio (how much it evens out) and Level. The reverb has Dry and Wet (how much of the instrument and of the room you hear), Time (how long the room rings), Colour (dull to bright) and Decay (how long the high notes ring on). The delay has Time (how long before an echo), Repeats (how many follow), Tape (how much duller each one is) and Mix (how much echo you hear in place of the instrument). The power button beside a pedal switches it off, and the three dots move it up or down or take it off; the pedals are played in that order. Only a Built-in track has them. .gp files keep them as Guitar Pro 8\u{2019}s G-EQ, Classic compressor, Ambience reverb and Tape Delay, so a file from Guitar Pro 8 that has one plays with it. In a .gp file a Built-in electric guitar is also given the pedals and amp of Guitar Pro 8\u{2019}s clean, overdrive or distortion guitar, so that it sounds there as it should; Adua\u{2019}s own sound needs none. The other effects Guitar Pro has on a sound are listed there too, marked (not played): Adua keeps them in the file but doesn\u{2019}t play them.",
    ),
    (
        "Tuning and the tuner",
        "The gear button beside a track's tuning opens the Tuning window: pick a tuning from the library or set each string, and set a capo or partial capo and the tuning's label. Adjust the Fingering keeps every note's pitch and moves the frets; Keep the Fingering keeps the frets and changes the pitch. Tools \u{25B8} Tuner tunes your instrument through a microphone or line input: all strings of the track from one strum, or one string at a time. It listens only while its window is open.",
    ),
    (
        "Harmony",
        "Tools \u{25B8} Add Harmony writes a harmony to one part of the score. From is the part harmonized (the one at the cursor to begin with), and Into is where the harmony goes: a new track under it, or a track you already have, the same one included. Choose a third, sixth or octave, above or below, and whether it is for the whole of it or the selected beats. The harmony has the same rhythm, ties, dynamics and effects. A new track gets every voice and the lyrics, is rests wherever you didn't ask for harmony, and starts a little quieter, so balance it in the mixer. Into a track you have, choose the voice to write, and the voice to harmonize if there is more than one; the first free voice is offered, which on the same track keeps the melody and puts the harmony with it. Only the bars with something to harmonize change, and with beats selected only those beats, with rests filling any note they cut into. A warning says how many notes would be written over; chord names and text there stay. Words go with the harmony only into voice 1. It moves along the scale of each bar's key signature, so a third is major or minor as the key has it; a note outside the key gets a major or minor third or sixth too. Follow chooses what it fits. The key signature only gives parallel notes. The key and the chord names, offered when the score names chords, also moves a harmony note that isn't in the chord to a nearby one that is, wherever the melody's note is in the chord, is longer than a quarter, or falls at the start of the bar or its second half; short notes passing between keep to the key, and octaves aren't changed. A chord lasts until the next one named anywhere in the score, and after a name that can't be read, such as N.C., only the key counts. Where there is a capo, the notes under a chord's name show whether it names the shape or the sound. In a minor key the signature's notes are used unless a chord says otherwise. It is a first draft, so listen through and change what you don't like. On stringed instruments the notes keep their string where they fit, which may not be the easiest fingering, and any that don't fit are left out and counted. The harmony doesn't copy chord names or text, and drums can't be harmonized. Edit \u{25B8} Undo takes the harmony away.",
    ),
    (
        "Re-fingering",
        "Tools \u{25B8} Re-finger chooses new strings and frets for notes already written, so the fretting hand moves less. The pitches and rhythm stay the same. It works on the whole of the part at the cursor, in the voice you are editing, or on the selected beats, and it looks at the whole phrase at once, with the notes just before and after it. It allows for how far a hand reaches on the instrument: farther on a mandolin or ukulele, less far on a bass. Stay around fret keeps the hand near the fret you give. Untick Use open strings freely to avoid open strings where a fretted note will do. Keep alternating notes apart is for a line that keeps coming back to one note: it puts that note and the others on different strings, so both can ring. It is ticked to begin with on a mandolin. The window shows each bar that changes, before and after, and nothing changes until you press Re-finger. Notes with slides, hammer-ons, pull-offs, bends, harmonics, trills, grace notes, a fingering number or a shown string number stay where they are, as do dead notes and chords whose diagram you chose yourself. The easiest place isn't always the one you want, for the sound of a string or your own habits, so look through the result. Edit \u{25B8} Undo takes it back.",
    ),
    (
        "Voices",
        "Each track has four voices, for parts with their own rhythm on one staff. Pick the voice to edit with the 1\u{2013}4 buttons at the top of the palette or Voice 1 ({Voice1}) to Voice 4 ({Voice4}). Move to Voice 1 ({MoveToVoice1}) to Voice 4 ({MoveToVoice4}) moves the note under the cursor, or every note you've selected, into another voice at the same place in the bar. Tools \u{25B8} Move/Swap Voices ({MoveVoices}) moves, copies or swaps voices for the selection, the bar or the whole track. A piano part from Guitar Pro can have four voices on each of its two staves: any past four are shown in grey, played and saved, but can\u{2019}t be picked for editing.",
    ),
    (
        "Copy and paste",
        "Copy ({Copy}), Cut ({Cut}) and Paste ({Paste}) work on beats of the current track; pasting goes in at the cursor. All-Track Copy ({AllTrackCopy}) and All-Track Cut ({AllTrackCut}) take whole bars of every track, and the next paste inserts those bars. Special Paste ({SpecialPaste}) pastes several times over and lets you choose which extras come along: chord diagrams, texts, timers, and after an all-track copy, sections and tempo changes. Right-click the score for these and for the Bar, Note and Effects submenus.",
    ),
    (
        "Playing back",
        "Play ({PlayPause}) plays from the cursor and pauses, Play from the Beginning ({PlayFromStart}) starts at the top, and Stop ({Stop}) stops. Click the score while playing to jump there. Loop ({Loop}) repeats the selection or the whole song. The percentage button in the toolbar sets a slower or faster speed and turns on the speed trainer, which raises the speed on each loop. The metronome and a one-bar count-in are on the Sound tab, whose Relative Speed list also has the overall volume, and so does Play While Editing. The View tab's Follow Playback scrolls the score with the music. Preferences (File \u{25B8} Preferences) \u{25B8} Interface chooses how playback shows: the playing cursor style (the line: none, smooth, note by note or on each beat), the playing note highlight (a glow on each note or rest, a box, arrows above and below, a shaded column, or none) whether the bar being played is shaded, and the playback colour used for all of these.",
    ),
    (
        "Falling notes",
        "Falling notes show a track's notes dropping onto its instrument as they play, in place of the score, so you can follow along. Select a track and press Falling Notes on the View tab; press it again to go back to that track's score. Every track starts on the score, and the button changes one track at a time. A keyboard track gets a piano; a fretted track (guitar, bass, mandolin, banjo, ukulele) gets a column for each string, the lowest on the left, with the fret number on each note and its neck below; a drum track gets a column for each sound it uses, with the drum kit below. Vocals and orchestral instruments have no falling notes, and the button is greyed for them. The keys, strings and drum sounds light up as their notes sound, and a line with its number crosses the notes at each bar. Chord names written on the beats of any track run down the left, the one sounding now in orange. About three seconds of music show above the instrument. With the song stopped, the view shows the notes that come next from the cursor, and the cursor's own notes are blue.",
    ),
    (
        "MIDI",
        "Preferences (File \u{25B8} Preferences) \u{25B8} MIDI chooses a MIDI output and input. With an output, playback and clicked notes also go to that device, using each track's sound, MIDI channels, volume, pan and bends; the built-in sound is silent unless you turn on both, and a track switched to MIDI in its TRACK settings is left to the device even then. With an input, notes you play on a MIDI keyboard are entered at the cursor and the cursor moves on; notes played together become one chord. A footswitch or other control on the input can also turn pages (see Stage mode).Playback on a MIDI output doesn't follow volume or pan changes made while it plays.",
    ),
    (
        "Files, tabs and templates",
        "New song is {New}. Open ({Open}) takes Guitar Pro files (.gp, .gpx, .gp5, .gp4, .gp3), Power Tab files (.ptb), TablEdit files (.tef), chord charts, ChordPro files and set lists; File \u{25B8} Open Recent lists the latest. Save ({Save}) and Save As ({SaveAs}) write a .gp file, which Guitar Pro 8 opens, or a .gp5 file; the older .gp5 format can't keep everything, and Adua says what was left out, after saving, exporting or batch converting. Saving a .gp file keeps most of the Guitar Pro settings that Adua doesn't use itself. Each open file has a tab: {NextTab} goes to the next one and {Close} closes it. The start screen's Examples list has a few short songs in different styles, ready to play: a quick way to try the views, the mixer and falling notes. They open as new, unsaved songs, so you can change them freely. File \u{25B8} New from Template starts with ready-made tracks, and File \u{25B8} Save As Template keeps your song's tracks, tunings and styles, with empty bars, for new songs. A file is saved whole or not at all, so a crash or a full disk during Save leaves the old one. While you have unsaved changes Adua also keeps a copy of them, about twice a minute. If it ends unexpectedly, the next start opens them in tabs of their own as unsaved files: save what you want to keep. The copies are removed when you close Adua in the usual way, so changes you choose not to save are gone then. After an unexpected end, the next start also says so and names a small text file, last-crash.txt in Adua's settings folder, that notes the version and where in the program it happened; it holds nothing of your songs or files, and is what to send when reporting the problem.",
    ),
    (
        "Import and export",
        "File \u{25B8} Import opens a Power Tab file (.ptb, version 1.5 or 1.7), a TablEdit file (.tef, from TablEdit 2.x on), a MIDI file or a MusicXML file (.musicxml, .xml or .mxl) as a song, and ASCII (text tab) adds a new track to the song, or opens as a song if none is showing. ChordPro opens as a new chord chart, and a chord chart's own File page exports ChordPro, PDF and PNG. Protected TablEdit files and Power Tab files older than 1.5 are refused. File \u{25B8} Export writes GPX (Guitar Pro 6), GP5, MIDI, ASCII tab of the selected track, MusicXML, PDF, SVG, PNG or Audio (a WAV recording). For PDF, SVG and PNG choose the file name and folder, and all pages, some pages or the selected beats; PDF and PNG also have a resolution, and PNG a transparent background. If a file of that name is there, the window says so and its button reads Replace. File \u{25B8} Batch Converter converts many files, or a whole folder, to .gp, GPX, GP5, MIDI, MusicXML, ASCII tab or PDF, saved beside each file or in one folder. A file already there is left alone unless you tick Replace files that are already there, and the files being converted are never replaced. While a song opens or a file is written here, the window takes no clicks or keys until it is done, and a message shows if it takes a moment. Closing Adua waits for an export to finish. A very long song may be too large for a .gpx file; save it as .gp.",
    ),
    (
        "Printing and the stylesheet",
        "Print ({Print}) shows a preview: fit the page or its width, zoom and turn the pages, then press Print to choose the printer (markup you have drawn prints while it shows; see Markup). The window waits while the pages go to the printer. File \u{25B8} Stylesheet ({Stylesheet}) sets how the score looks: page format, systems and staves, header and footer, texts and styles, and notation, with ready-made Rock, Classic and Jazz styles, and you can save and load your own. Changes reach the song when you press Apply or OK.",
    ),
    (
        "Views",
        "View \u{25B8} Notation shows standard notation with tablature, tablature only or standard only. View \u{25B8} Score \u{25B8} Page - Vertical, Page - Horizontal, Page - Grid, Screen - Vertical and Screen - Horizontal change how the music is laid out; the layout button next to Zoom in the toolbar does the same. View \u{25B8} Score \u{25B8} Split Score View, in the two vertical layouts, shows the score in two views one above the other, each scrolling on its own, with a bar between them to drag; the view you last clicked follows the cursor and playback. Ctrl + mouse wheel, Zoom In ({ZoomIn}) and Zoom Out ({ZoomOut}) zoom. The zoom box in the toolbar offers Fit to Width and Fit to Page (both follow the window's size), sizes from 25% to 800%, and Custom. Multitrack ({Multitrack}) switches between all tracks and one track, and Full Screen is {FullScreen}.",
    ),
    (
        "Markup",
        "The Markup tab draws on the score like a pen on paper, without changing it, to mark a passage for practice or to talk about. Choose a pen (Red, Blue, Green or Orange), the Highlighter or the Eraser, then drag on the page: there is nothing to select, and it works anywhere on a page, over the music, the title, the copyright or the blank paper. The mouse pointer becomes the tool while it draws. Pen Width chooses how thick the pens draw (Fine, Medium, Thick or Extra thick). The Highlighter draws a wide see-through line that leaves the music readable, and its Colour button chooses its colour. While the markup shows and a tool is in hand you are in markup mode: the mouse only draws, and so that nobody mistakes it for editing, the panels are hidden (docked or in windows of their own) and the other ribbon tabs are out of reach (the toolbar's playback buttons, zoom and layout, and the Tracks panel with the mixer, still work, so you can play and mix while you mark), the score has a border in the tool's colour, a note on it says which tool you hold, and the keyboard does not edit the score (Esc, or Done in the note, ends the mode; Ctrl+Z and Ctrl+Y undo and redo the markup; the file commands and play and pause still work). Hide the markup with Show Markup, or put the tool down by choosing it again, and the mouse and the keyboard work on the score as usual: placing the cursor, selecting and editing. The Eraser takes away any line you drag across. Clear Markup removes all of it. Undo Markup and Redo Markup step through the markup only: the score's own Undo ({Undo}) never touches it. Markup is never saved: it is not in the score or any file, it does not make the score modified, and it is gone when the score is closed. It prints and exports (PDF, PNG and SVG) while it shows, and not when it is hidden. Each open score keeps its own markup while you move between tabs. Ink stays where it was drawn on the page: if the score changes afterwards it does not move with the music.",
    ),
    (
        "Panels",
        "View \u{25B8} Panels shows or hides the editing palette ({ShowPalette}), the inspector with the song ({SongInspector}) and track ({TrackInspector}) settings, the tracks list ({ShowGlobalView}), the instrument views (fretboard, bass, mandolin, banjo, keyboard, drum kit and drum staff; {KeyboardView} opens the keyboard or drum staff) and the AI Assistant. View \u{25B8} Instruments shows and hides the instrument views too. Drag a panel by its tab to another edge of the window, stack it with others or float it. Right-click a panel's tab to pop it out into a window of its own (it opens where you left it last time), Dock All Panels brings them back, and Reset Panel Layout restores the original arrangement. The arrangement is remembered.",
    ),
    (
        "Command palette",
        "Command palette ({CommandPalette}) searches for a command and runs it. Type @, or press {ActionList}, for the action list of commands with their shortcuts. Type >, or press {ExpressionText}, for expression text: type a dynamic (ff), a chord (Am7), a key (E min), an octave sign (8va), a direction (Coda) or any other text, and it goes on the score at the cursor.",
    ),
    (
        "Chords and scales",
        "Tools \u{25B8} Chords & Scales builds and identifies chords, scales and arpeggios on a fretboard, for the instrument chosen in the Instrument list, set up as chosen in the list beside it. The instruments are the guitar (Standard, Drop D, DADGAD, the open ones and others), the seven-string guitar, bass (four and five strings), ukulele, mandolin and the five-string banjo in open G, whose short fifth string is drawn from the fifth fret and played open; the mandolin also has cross-tuning (A E A E) and Sawmill (G D G D), the banjo Double C, Sawmill and G minor, and the rest have just the one, so that second list is greyed for them. Current track, last in the Instrument list, takes the strings of the track you are on, and when you select another track in the score the window goes to that track's instrument and strings (a choice of your own stays until the track changes). Playing sounds like the instrument chosen (a guitar keeps the sound of the guitar track you are on). On the Scales, Arpeggios, Chords and CAGED tabs choose a root and a type (click the chosen root again for its other spelling, F\u{266F} or G\u{266D}; one opened from the circle of fifths is spelled as the key is): the notes show as names or intervals, over the whole neck or one position (Play sounds the position chosen, going up); chords list playable fingerings with finger numbers. Matching Chords lists the chords built on a scale, Matching Scales the scales that fit a chord, and Scales in the bar the scales holding every note you have selected. Put on beat names the beat under the cursor and shows the chord's diagram (an empty beat gets the notes too) on a six-string track. On main fretboard shows the notes under the score. With Identify, click one note on each string you play to name the chord. The CAGED tab shows the chosen chord in the five places up the neck that the shapes of the open C, A, G, E and D chords give it: each shape is a colour, the roots have a white ring, and the five join end to end and begin again at the 12th fret. Click a shape in the list to look at it alone (the others fade and its open and muted strings show), or All to see them together; Play, Put on beat and Auto-strum work on the chosen shape. Notes switches the discs between note names, intervals and finger numbers. In standard tuning, and the same tuning lowered a step or two, these are the true CAGED shapes. In any other six-string tuning (Drop D, DADGAD, the open tunings) the shapes are that tuning's own open chords moved up the neck, and any that come out the same are shown once, so there may be fewer than five; a chord with no playable open chord in the tuning leaves a shape out too. On the other instruments they are the instrument's own open shapes moved up the neck; a banjo's short string can't be barred, so a moved shape plays it open only when its note fits, and leaves it out if not. Put on beat works on a track whose strings are the ones shown, same count and same notes, and says so if they differ.",
    ),
    (
        "Circle of fifths",
        "Tools \u{25B8} Circle of Fifths shows every key on a wheel: major keys on the outer ring and their relative minors on the inner one, each a fifth above its neighbour going clockwise. Click a key to see its signature, scale and seven chords; the shaded block around it holds the chords that belong to it, numbered from the key's own. Where two keys sound the same (F\u{266F} and G\u{266D} major), click the chosen one again for the other spelling. Play hears the scale, and clicking a chord strums it (with Auto-strum off, click it twice). Rest the pointer on a chord to see its diagram: the fingering that is played and put on the beat. Nearby keys lists the keys a fifth up and down and the parallel major or minor. The scale and the chosen chord open in Chords & Scales. With a score showing, an orange outline marks the key at the cursor; Put on beat adds the chord to the beat under the cursor on a six-string track, and Set bar changes the key signature from that bar to the next change, leaving the notes as they are. To try out chords one after another, see Progressions.",
    ),
    (
        "Progressions",
        "In Tools \u{25B8} Circle of Fifths, the Progressions button beside the key's name shows progressions in that key; Key goes back. Click one of the common ones to hear it, and click it again to stop. As each step sounds it lights up on the wheel and in the list (a diminished one has no place on the wheel). Choose another key on the wheel and they all move to it; a minor key has its own set. Triads and 7ths change how full they are. To make your own, up to eight long, click the buttons along the bottom, or press + beside a common one to add all of it. The second row is borrowed from outside the key. Rest the pointer on one of those buttons to see its diagram, and click a step of yours to take it out. Play and Clear act on your progression. Add to chart puts it at the end of the chosen section of the chart on show as a line of bars, one to a bar, and Edit \u{25B8} Undo takes it back; Copy puts the same line on the clipboard. Your progression is kept, apart for major and minor keys, until you close Adua.",
    ),
    (
        "Ear training",
        "Tools \u{25B8} Ear Training plays an interval or a chord for you to name. Drag the window's edge or corner to resize it: its buttons, lettering and fretboard grow with it. Choose the Intervals or Chords tab (the Pitch tab names single notes: see Pitch trainer), pick at least two to practise, and press Start. Answer with its button; for an interval you can instead click the second note on the fretboard, where the first note is shown in blue. The right answer turns green and a wrong one red, and Next plays another. Play Again repeats the question, and One Note at a Time spreads a chord out. An interval's notes can go up, go down or sound together. The score, which Intervals and Chords share, counts how many were right; Start Over clears it. What you practise is remembered, the score isn't.",
    ),
    (
        "Pitch trainer",
        "The Pitch tab of Tools \u{25B8} Ear Training plays one note for you to name. Pick at least two notes to practise (at first those without a sharp or flat) and press Start. The note comes from the octave below middle C or the one starting on it. Answer with its button, or click the note anywhere on the fretboard: any octave counts. The right answer turns green and a wrong one red, the fretboard then shows where the note you heard can be played, and Next plays another. Play Again repeats the note. The Pitch tab keeps its own score of how many were right; Start Over clears it. What you practise is remembered, the score isn't.",
    ),
    (
        "Chord charts",
        "A chord chart is lyrics with chords above them. Start one with {NewChart}. The sections and the map (the order they are played) are on the left, the page in the middle, and the CHART and SECTION settings on the right. In a section's text put a chord in [brackets] just before its syllable, as in [E]Out along the [B]river; a line starting with | is a line of bars, as in | E /// | B //// |. Add, duplicate and delete sections on the Section tab; in the map move entries, set how many times each plays or take them out. The Edit tab's Transpose ({ChartTranspose}) or the flat and sharp buttons move the whole chart, and a section's own Transpose button moves just that section. Set the key, time, tempo, columns and which chords get diagrams in the CHART tab and on the View tab. File \u{25B8} Stylesheet ({Stylesheet}) sets fonts, colours and columns. Charts are saved as .gcx files, and print and export to PDF and PNG, and as ChordPro text. The pages can show numbers in the key instead of chord names (see Number charts), and \u{25B6} Stage shows the chart full screen to play from (see Stage mode).",
    ),
    (
        "Key and capo",
        "Key & Capo, in a chord chart's toolbar and on its Edit tab, finds an easier or a more singable way to play the song. Its chords are read as the shapes you play with the capo on. Easier shapes keeps the sound and lists capo frets 0 to 7, those leaving the most chords with a common open shape first; the others are in gold. Fit my voice also changes the key: give your lowest and highest comfortable notes and the melody's lowest and highest as the song sounds now, with middle C as C4. Choose each note from its list, with \u{25B6} beside it to hear it, or press Sing, hold the note into the microphone until it can be taken, and press Use. The input is the one chosen in the tuner, and Adua listens only while it is asking for a note. The gear at the bottom right opens the sound settings of Windows. If the microphone can't be used or nothing comes from it, buttons there open those settings or the privacy ones, and Try again listens once more. Each key that puts the melody inside your range, in whichever octave, is listed with its capo and the room left below and above. Use this rewrites the chords as the shapes to play and fills in the chart's capo; Undo (on the Edit tab) takes it back. The chart's key stays the one the shapes are in, and with a capo the page and stage mode also say what key it sounds in. A tuning note isn't counted. Your range is remembered; the melody's is kept until you close the chart.",
    ),
    (
        "Number charts",
        "A chord chart can show its chords by their place in the key, so that players can follow in any key. In the CHART tab set the key, then choose Chords shown as (or View \u{25B8} Chords Shown As): Chord names, Nashville numbers (1, 4, 5(7), 6m) or Roman numerals (I, IV, V7, vi). It changes what the page, printing and PDF or PNG export show; the section text keeps chord names, and so do chord diagrams and ChordPro export. Transposing moves the key and chords together, so the numbers stay the same. In a minor key Nashville numbers count from the relative major (A minor's own chord is 6m), while Roman numerals count from the minor key's tonic (i). A chord outside the key is marked with a sharp or flat, written # or b.",
    ),
    (
        "ChordPro files",
        "ChordPro is the text format many song books and apps use for words with chords. Open a .cho, .chordpro, .chopro, .crd or .pro file as any other, or use File \u{25B8} Import \u{25B8} ChordPro: it opens as a new chord chart with its title, artist, key, capo, tempo, time and sections, and a section that comes again is played again from the map. Save keeps it as a .gcx chart and leaves the ChordPro file as it was. Tabs inside a ChordPro file are left out, and of a file with several songs only the first is read. In a chord chart, File \u{25B8} Export \u{25B8} ChordPro writes the song in playing order. ChordPro doesn't keep the stylesheet, colours, chosen chord diagrams, tempo changes, your own repeat headings or sections that aren't in the map, so keep the .gcx file too.",
    ),
    (
        "Stage mode",
        "Stage mode shows a chord chart on the whole screen in large type on a dark background, to play from. Start it from a chart with \u{25B6} Stage in the toolbar or View \u{25B8} Stage Mode; the chart shows as it is now, saved or not. The top gives the title, artist, key, capo, tempo and time. Turn pages with the arrow keys, Space, Return or Page Up and Page Down (foot pedals that send these keys work too), or click: the left third of the screen goes back, the rest goes on. Backspace goes back too. + and \u{2212} change the text size, which is remembered, Home returns to the first page, and Esc leaves. A MIDI footswitch, pad or button can turn pages too: in Preferences \u{25B8} MIDI choose the MIDI input, then under Page turning press Learn beside Previous or Next and press the switch. It can send a controller, a program change or a note. If only every other press works, turn on Toggle switch beside it.A wide screen shows two columns. A section played again is written out again, so you only ever turn forward, and chords show as names or numbers as the chart is set. Chord diagrams and the chart's own colours aren't shown. On Windows the screen stays on and the computer doesn't go to sleep while you are on stage; a screen saver, if you use one, still starts.",
    ),
    (
        "Set lists",
        "A set list holds charts in the order you play them. Open it with Tools \u{25B8} Set List. A list from someone else may name songs on another computer on a network. Adua doesn't open or look for those until you press Allow, because doing so signs in to that computer; songs you add yourself, and songs beside the list, need no leave. Add Songs takes chord charts and ChordPro files, and Add Open Chart adds the saved chart you are looking at. Select an entry and use Up, Down or Remove (its file stays). The MIDI switches chosen for turning pages (see Stage mode) move the selection to the previous or next entry.Start Stage Mode, or a double-click, plays from the selected entry; after the last page of one chart the next one starts, and the foot of the screen names it. Changes to a list are saved at once. New names an empty list and Save As keeps a list under a new name, both as .setlist files; Open, or File \u{25B8} Open, brings one back, and the window returns to the list shown last. A list names its files rather than holding them: keep them in the list's folder, or below it, to move or copy them all together. An entry whose file has gone is marked, and playing doesn't start until every file from the selected one on can be read.",
    ),
    (
        "Suggest chords for a chord chart",
        "In a chord chart, select a section that has words and press Suggest Chords in the Section panel, or choose Section \u{25B8} Suggest Chords. Type a style if you like, such as simple folk or jazzy, and press Suggest. The section as it is shows beside the suggestion: Use These puts the new chords on your words in place of the old ones (one Undo takes them back), Try Again asks for another, and Cancel changes nothing. Your words and lines of bars stay as they are. It needs Claude Code or Claude switched on in Preferences (the Claude Code or Claude API Key page); only that section's words, the key and your style are sent, over the internet to Anthropic.",
    ),
    (
        "Preferences and keyboard shortcuts",
        "Preferences ({Prefs}) take effect straight away. A list down the left side chooses the page. Under Program, General has the default template, forced zoom, layout, stylesheet and notation, reopening your last files and checking for new versions; Interface, how the playing cursor and bar look; Notation Errors, which mistakes are shown in red; and Your Details, your details for new songs. Under Sound, Audio has the sound device and buffer, and MIDI the MIDI devices and page turning. Under AI are a page for each provider (Ollama, Claude Code and Claude API Key) and Other AI Apps, for reading by other AI apps. Under Keys, Shortcuts changes the keys. Restore defaults puts back only the page you are on. Help \u{25B8} Keyboard Shortcuts lists them all, and Help \u{25B8} Check for Updates looks for a newer version. On Windows, a copy put there by the installer can then update itself: Update now downloads the new version, asks about unsaved changes, installs it and starts Adua again with your files.",
    ),
    (
        "The AI assistant",
        "The View tab's AI Assistant button opens a panel where you can ask a question about your music or about Adua. Turn on one provider on its page under AI in Preferences: Ollama (a model on your computer), Claude Code (Claude through the Claude Code program you have installed and signed in to, with no API key; questions count against your plan) or Claude with an API key. If more than one is on, the first in that order answers. Claude Code and Claude send what you ask over the internet to Anthropic, and Claude Code adds your account's email address, your operating system, the date and the top folder of your system drive. Nothing is sent until you press Return. There is nothing to tick: with each question it sends an outline of your song (the track and section names), a summary of the track (its key, every note used and the scales that fit best) and the bars you have selected, or the one the cursor is on, as tablature. Questions about using Adua are also answered from this guide. It answers questions only: it doesn't change your score. To change something, use the ribbon and tools (ask the assistant how). New chat clears the conversation.",
    ),
    (
        "Using Adua from other AI apps",
        "An AI app on your computer that speaks MCP (the Model Context Protocol), such as Claude Code or Claude Desktop, can read your scores through Adua and, if you allow it, save changed copies of them. It is off until you switch on Let them read scores in Preferences \u{25B8} Other AI Apps; that page then shows the command that adds Adua to Claude Code, with a button to copy it. Other apps need the path of adua.exe and the one argument --mcp. Then ask in that app, giving it the full path of a file: which key a song is in, what is hard in a solo, where a capo would help. It can read a score's title, artist, sections, signatures and tracks, what an older .gp5 file would lose, the bars of a track note by note (with lyrics, chord names and text), and what Adua works out from them: notes, scales, chords and capo frets. It opens Guitar Pro, MusicXML, MIDI, Power Tab, TablEdit and text tab files, and reads chord charts (their key, the order of the sections, and the words with their chords); files on network paths are not opened. It reads the file as last saved, so save before asking about a score you are working on. Reading changes nothing. Switch on Let them make changed copies as well and it can do four things to a score: set chord names over beats, transpose (notes, chord names and key signatures; a single track keeps the key signatures), add a new track such as a bass line, a piano part or drums, and rewrite bars of a track that is there already. The notes it writes can have marks, such as accents, palm muting, hammer-ons, slides, bends and vibrato. Rewriting a bar keeps its chord names, lyrics and text, and a bar with a second voice is refused. Each change is saved as a new Guitar Pro (.gp) file beside the original, named with (edited), and your own file is never written; open the new file to hear and check it. A change that would not be right is refused and nothing is saved: a note that does not fit on its instrument, a bar that does not add up to its time signature, notes that cannot be held together, a mark a note cannot have, a tie, hammer-on or slide that leads nowhere, or a repeat sign cut by the part being transposed. It can also write chord charts: make a new one from a title and its sections, change one (details, sections and the order they play) or transpose it. A change to a chart is saved as a new .gcx file beside it, and a chord that doesn't read as one is refused. Saving a score again doesn't keep everything in it, so compare the two before replacing the original. To have it work on the score you have open instead, switch on Let them use the open score on the same page, and ask about \"the open score\". It then reads what is showing in Adua, a score or a chord chart, unsaved changes included. A new chart it makes this way opens in a new tab. When it wants to change something, Adua shows a window saying what would change: Apply makes the change in what is open as one step, which Undo takes back, and Cancel leaves it as it is. Nothing is saved until you save. Only a click on one of the buttons answers it. If you edit it while the window waits, Apply changes nothing and you ask again (turning the mixer's knobs doesn't count). With several Adua windows open, the one you used last is asked. Without that switch, a change is never made in the song you have open. What it reads goes to that app and to whoever provides its model. Adua need not be open to work on files. Update now ends the connection so that the installer can replace the program; before installing a new version by hand, close the AI app.",
    ),
];

impl App {
    pub(super) fn export_wav(&mut self) {
        let Some(p) = self.export_path("WAV audio", "wav") else {
            return;
        };
        let samples = crate::audio::render_song(&self.doc.song, 44100.0, self.play.speed / 100.0);
        self.write_export(&p, crate::fileio::wav_bytes(&samples, 44100));
    }

    /// Adds a text tab file as a new track.
    pub(super) fn import_ascii_dialog(&mut self) {
        if self.demo.screenshot.is_some() {
            return;
        }
        let Some(p) = self
            .file_dialog()
            .add_filter("Text tab", &["txt", "tab"])
            .pick_file()
        else {
            return;
        };
        self.import_ascii_file(p);
    }

    /// Adds a text tab to the song as a new track. With no song showing (the start screen, or a
    /// chord chart) it opens as a song of its own, as the other imports do.
    pub(super) fn import_ascii_file(&mut self, p: std::path::PathBuf) {
        if self.browse.show || self.doc.chart.is_some() {
            self.open_path(p);
            return;
        }
        let text = match std::fs::read(&p) {
            Ok(d) => String::from_utf8_lossy(&d).to_string(),
            Err(e) => {
                self.status = super::notice::failed(format!("Couldn't read the file: {e}"));
                return;
            }
        };
        match crate::textmidi::import_ascii(&text) {
            Ok(mut t) => {
                t.name = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or(t.name);
                t.color = TRACK_COLORS[self.doc.song.tracks.len() % TRACK_COLORS.len()];
                let n = t.bars.len();
                self.edit(move |s, _, _, _, _| {
                    while s.master.len() < n {
                        s.master.push(MasterBar::default());
                    }
                    s.tracks.push(t);
                });
                self.doc.cursor.track = self.doc.song.tracks.len() - 1;
                self.clamp_cursor();
                self.status = "Imported the tab. Tools \u{25B8} Check Bar Duration finds bars whose rhythm needs fixing.".into();
            }
            Err(e) => self.status = super::notice::failed(e.to_string()),
        }
    }

    /// File > Import > MusicXML: .musicxml, .xml or compressed .mxl.
    pub(super) fn import_musicxml_dialog(&mut self) {
        if self.demo.screenshot.is_some() {
            return;
        }
        if let Some(p) = self
            .file_dialog()
            .add_filter("MusicXML", &["musicxml", "xml", "mxl"])
            .pick_file()
        {
            self.open_path(p);
        }
    }

    /// File > Import > PowerTab: a Power Tab file, opened as a song.
    pub(super) fn import_powertab_dialog(&mut self) {
        if self.demo.screenshot.is_some() {
            return;
        }
        if let Some(p) = self
            .file_dialog()
            .add_filter("Power Tab", &["ptb"])
            .pick_file()
        {
            self.open_path(p);
        }
    }

    /// File > Import > TablEdit: a TablEdit file, opened as a song.
    pub(super) fn import_tabledit_dialog(&mut self) {
        if self.demo.screenshot.is_some() {
            return;
        }
        if let Some(p) = self
            .file_dialog()
            .add_filter("TablEdit", &["tef"])
            .pick_file()
        {
            self.open_path(p);
        }
    }

    pub(super) fn import_midi_dialog(&mut self) {
        if self.demo.screenshot.is_some() {
            return;
        }
        if let Some(p) = self
            .file_dialog()
            .add_filter("MIDI", &["mid", "midi"])
            .pick_file()
        {
            self.open_path(p);
        }
    }

    pub(super) fn tool_windows(&mut self, ctx: &egui::Context) {
        self.directions_window(ctx);
        self.audio_notes_window(ctx);
        self.add_track_window(ctx);
        self.tuning_window(ctx);
        self.chord_window(ctx);
        self.chord_library_window(ctx);
        self.export_window(ctx);
        self.print_preview_window(ctx);
        self.special_paste_window(ctx);
        self.chord_scales_window(ctx);
        self.lyrics_window(ctx);
        self.command_palette(ctx);
        self.trainer_window(ctx);
        self.stylesheet_window(ctx);
        self.prefs_window(ctx);
    }

    fn directions_window(&mut self, ctx: &egui::Context) {
        if !self.tools.directions_open {
            return;
        }
        let mut open = true;
        let b = self.doc.cursor.bar;
        let mut mb = self.doc.song.master[b].clone();
        egui::Window::new(format!("Directions \u{2013} bar {}", b + 1)).open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
            ui.set_min_width(super::widgets::DIALOG_W);
            ui.label(RichText::new("Target at the start of the bar").strong());
            ui.horizontal_wrapped(|ui| {
                for (k, name) in TARGET_NAMES.iter().enumerate() {
                    ui.radio_value(&mut mb.direction_target, DirTarget::ALL[k], *name);
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new("Jump at the end of the bar").strong());
            egui::Grid::new("jumps").num_columns(2).show(ui, |ui| {
                for (k, name) in JUMP_NAMES.iter().enumerate() {
                    ui.radio_value(&mut mb.direction_jump, DirJump::ALL[k], *name);
                    if k % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new("D.C. goes back to the start, D.S. to the Segno; \u{201C}al Fine\u{201D} stops at Fine, \u{201C}al Coda\u{201D} jumps from To Coda to the Coda.").small().weak());
        });
        if mb != self.doc.song.master[b] {
            self.bar_edit(move |m| *m = mb);
        }
        self.tools.directions_open = open;
    }

    fn lyrics_window(&mut self, ctx: &egui::Context) {
        if !self.lyrics.open {
            return;
        }
        let mut open = true;
        let ti = self.doc.cursor.track;
        let mut text = self.doc.song.tracks[ti].lyrics.clone();
        let mut start = self.doc.song.tracks[ti].lyrics_bar + 1;
        egui::Window::new(format!("Lyrics \u{2013} {}", self.doc.song.tracks[ti].name)).open(&mut open).default_width(420.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Starts at bar");
                ui.add(egui::DragValue::new(&mut start).range(1..=self.doc.song.bar_count()));
            });
            ui.add(egui::TextEdit::multiline(&mut text).desired_rows(8).desired_width(f32::INFINITY).hint_text("Hel-lo ev-ery-bo-dy"));
            ui.label(RichText::new("Each syllable goes on the next beat with notes. Separate syllables with a space or a hyphen; two spaces leave a beat empty; + keeps words together; [text in brackets] isn't shown.").small().weak());
        });
        let t = &self.doc.song.tracks[ti];
        if text != t.lyrics || start - 1 != t.lyrics_bar {
            // One undo step for the whole time the editor is open.
            if !self.lyrics.snap {
                self.snapshot();
                self.lyrics.snap = true;
            }
            self.doc.song.tracks[ti].lyrics = text;
            self.doc.song.tracks[ti].lyrics_bar = start - 1;
            self.doc.dirty = true;
        }
        if !open {
            self.lyrics.snap = false;
        }
        self.lyrics.open = open;
    }

    /// Opens the command palette in a mode, which is a first character: "@" is the action list
    /// (the commands), ">" is expression text. Asking again for the mode it is in closes it.
    pub(super) fn open_palette_with(&mut self, prefix: &str) {
        if self.cmdbar.open && self.cmdbar.text.starts_with(prefix) {
            self.cmdbar.open = false;
        } else {
            self.cmdbar.open = true;
            self.cmdbar.text = prefix.to_string();
        }
        self.cmdbar.sel = 0;
        self.cmdbar.shown = false;
    }

    fn command_palette(&mut self, ctx: &egui::Context) {
        if !self.cmdbar.open {
            return;
        }
        /// What a row of the palette does.
        enum Run {
            Cmd(Cmd),
            Act(super::shortcuts::Act),
            Expr(super::expression::Entry),
        }
        let mode = self
            .cmdbar
            .text
            .chars()
            .next()
            .filter(|c| matches!(c, '@' | '>'));
        let q = self
            .cmdbar
            .text
            .trim_start_matches(['@', '>'])
            .to_lowercase();
        let words_match = |name: &str| {
            q.trim().is_empty()
                || q.trim() == "?"
                || q.split_whitespace()
                    .all(|w| name.to_lowercase().contains(w))
        };
        let rows: Vec<(String, Run)> = match mode {
            Some('@') => {
                use super::shortcuts::{ACTIONS, Act, Ctx, sc};
                ACTIONS
                    .iter()
                    .filter(|x| x.ctx != Ctx::Chart)
                    .filter(|x| {
                        !matches!(
                            x.act,
                            Act::Digits
                                | Act::Quit
                                | Act::CommandPalette
                                | Act::ActionList
                                | Act::ExpressionText
                        )
                    })
                    .filter(|x| words_match(&format!("{} {}", x.name, x.group.title())))
                    .map(|x| {
                        let keys = sc(x.act);
                        let keys = if keys.is_empty() {
                            String::new()
                        } else {
                            format!("   [{keys}]")
                        };
                        (
                            format!("{}   \u{2014} {}{keys}", x.name, x.group.title()),
                            Run::Act(x.act),
                        )
                    })
                    .collect()
            }
            Some(_) => super::expression::entries(&q)
                .into_iter()
                .map(|e| (e.name(), Run::Expr(e)))
                .collect(),
            None => commands()
                .into_iter()
                .filter(|(n, _)| words_match(n))
                .map(|(n, f)| {
                    let (pre, desc) = n.split_once(": ").unwrap_or((n, ""));
                    (format!("{pre}   \u{2014} {desc}"), Run::Cmd(f))
                })
                .collect(),
        };
        let hint = match mode {
            Some('@') => "Type a command, e.g. fretboard, multitrack, save\u{2026}",
            Some(_) => "Type an expression, e.g. ff, G maj, 8va, coda, or any text\u{2026}",
            None => "Type a command, e.g. palm, fermata, add-bar (@ actions, > expression)\u{2026}",
        };
        // Room for about a dozen rows (egui's own minimum is two), less on a short window.
        let list_h = (ctx.content_rect().height() - 220.0).clamp(150.0, 400.0);
        let mut run: Option<usize> = None;
        let mut close = false;
        let window = egui::Window::new("Command palette")
            .title_bar(false)
            .resizable(false)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 90.0))
            .fixed_size(Vec2::new(460.0, 0.0))
            .show(ctx, |ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.cmdbar.text)
                        .hint_text(hint)
                        .desired_width(f32::INFINITY),
                );
                r.request_focus();
                if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                    self.cmdbar.sel = (self.cmdbar.sel + 1).min(rows.len().saturating_sub(1));
                }
                if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                    self.cmdbar.sel = self.cmdbar.sel.saturating_sub(1);
                }
                if r.changed() {
                    self.cmdbar.sel = 0;
                }
                egui::ScrollArea::vertical()
                    .min_scrolled_height(list_h)
                    .max_height(list_h)
                    .show(ui, |ui| {
                        for (k, (label, _)) in rows.iter().enumerate() {
                            let resp =
                                ui.selectable_label(k == self.cmdbar.sel, RichText::new(label));
                            if k == self.cmdbar.sel {
                                resp.scroll_to_me(None);
                            }
                            if resp.clicked() {
                                run = Some(k);
                            }
                        }
                    });
                // The highlighted expression says what it does, as in Guitar Pro 8.
                if let Some((_, Run::Expr(e))) = rows.get(self.cmdbar.sel) {
                    ui.separator();
                    ui.label(RichText::new(e.describe()).weak());
                }
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !rows.is_empty() {
                    run = Some(self.cmdbar.sel.min(rows.len() - 1));
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
            });
        if self.cmdbar.shown && window.is_some_and(|w| w.response.clicked_elsewhere()) {
            close = true;
        }
        self.cmdbar.shown = true;
        if let Some(k) = run {
            self.cmdbar.open = false;
            self.cmdbar.text.clear();
            match &rows[k].1 {
                Run::Cmd(f) => f(self),
                Run::Act(a) => {
                    self.run_act(*a);
                    self.clamp_cursor();
                }
                Run::Expr(e) => e.apply(self),
            }
        }
        if close {
            self.cmdbar.open = false;
        }
    }

    fn trainer_window(&mut self, ctx: &egui::Context) {
        if !self.trainer.open {
            return;
        }
        let mut open = true;
        egui::Window::new("Speed trainer").open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
            ui.set_min_width(super::widgets::DIALOG_W);
            ui.checkbox(&mut self.trainer.on, "Raise the speed each time the loop repeats");
            egui::Grid::new("trainer").num_columns(2).show(ui, |ui| {
                ui.label("Start at");
                ui.add(egui::DragValue::new(&mut self.trainer.start).range(10.0..=300.0).suffix("%"));
                ui.end_row();
                ui.label("End at");
                ui.add(egui::DragValue::new(&mut self.trainer.end).range(10.0..=300.0).suffix("%"));
                ui.end_row();
                ui.label("Step");
                ui.add(egui::DragValue::new(&mut self.trainer.step).range(1.0..=50.0).suffix("%"));
                ui.end_row();
            });
            ui.label(RichText::new("Select the bars to practise, then press Play: Loop turns on automatically.").small().weak());
        });
        self.trainer.open = open;
    }

    pub(super) fn guide_window(&mut self, ctx: &egui::Context) {
        if !self.help.guide_open {
            return;
        }
        let pictures = &mut self.help.guide_pictures;
        let (goto, at) = (&mut self.help.guide_goto, &mut self.help.guide_at);
        let mut open = true;
        // Wide and tall, in the middle: it is for reading. It can be resized and moved.
        let screen = ctx.content_rect();
        let size = Vec2::new(
            (screen.width() - 80.0).clamp(320.0, 1120.0),
            (screen.height() - 140.0).max(240.0),
        );
        egui::Window::new("Adua user guide")
            .open(&mut open)
            .default_size(size)
            .pivot(Align2::CENTER_TOP)
            .default_pos(screen.center_top() + Vec2::new(0.0, 40.0))
            .show(ctx, |ui| {
                let height = ui.available_height();
                ui.horizontal_top(|ui| {
                    // The table of contents: a click goes to the section.
                    ui.allocate_ui_with_layout(
                        Vec2::new(CONTENTS_WIDTH, height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(CONTENTS_WIDTH);
                            ui.label(RichText::new("Contents").strong().size(16.0));
                            ui.add_space(4.0);
                            egui::ScrollArea::vertical()
                                .id_salt("guide-contents")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for title in GUIDE.iter().map(|s| s.0).chain([ALL_SHORTCUTS]) {
                                        if ui
                                            .selectable_label(
                                                *at == title,
                                                RichText::new(title).size(14.0),
                                            )
                                            .clicked()
                                        {
                                            *goto = Some(title);
                                        }
                                    }
                                });
                        },
                    );
                    ui.separator();
                    ui.vertical(|ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("guide-text")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                // The section being read: the last one whose title is at or above the top.
                                let top = ui.clip_rect().top() + 40.0;
                                let mut reading = GUIDE[0].0;
                                let mut heading = |ui: &mut egui::Ui, title: &'static str| {
                                    let r = ui.label(RichText::new(title).strong().size(15.0));
                                    if r.rect.top() <= top {
                                        reading = title;
                                    }
                                    if *goto == Some(title) {
                                        r.scroll_to_me(Some(egui::Align::TOP));
                                        *goto = None;
                                    }
                                };
                                for (title, body) in GUIDE {
                                    heading(ui, title);
                                    ui.label(super::shortcuts::fill_keys(body));
                                    for &(_, name, png) in
                                        GUIDE_PICTURES.iter().filter(|p| p.0 == title)
                                    {
                                        guide_picture(ui, pictures, name, png);
                                    }
                                    ui.add_space(12.0);
                                }
                                heading(ui, ALL_SHORTCUTS);
                                super::actions::shortcut_rows(ui);
                                *at = reading;
                            });
                    });
                });
            });
        self.help.guide_open = open;
    }
}

/// The width of the guide's table of contents.
const CONTENTS_WIDTH: f32 = 230.0;
/// The title of the guide's last part, the list of keys.
const ALL_SHORTCUTS: &str = "All keyboard shortcuts";

/// A picture under a section of the guide: the section's title, the file's name and the file.
macro_rules! picture {
    ($section:literal, $file:literal) => {
        (
            $section,
            $file,
            include_bytes!(concat!("../../docs/", $file)) as &[u8],
        )
    };
}

/// The guide's pictures, built into the app, in the order they show. Those in `readme` are
/// the README's too.
const GUIDE_PICTURES: &[(&str, &str, &[u8])] = &[
    picture!("The main screen", "readme/editing.png"),
    picture!("Writing notes", "guide/palette.png"),
    picture!("Fretboard, bass, mandolin and banjo", "readme/necks.png"),
    picture!("Drums", "readme/kit.png"),
    picture!("Drums", "readme/drums.png"),
    picture!("Effects and symbols", "guide/bend.png"),
    picture!("Effects and symbols", "guide/whammy.png"),
    picture!("Audio note settings", "guide/audio-note-settings.png"),
    picture!("Lyrics and chords", "guide/chord.png"),
    picture!("Bars, repeats and directions", "guide/directions.png"),
    picture!("Sections", "guide/section.png"),
    picture!("Tempo and automations", "guide/tempo.png"),
    picture!("Tracks and the mixer", "guide/mixer.png"),
    picture!("Tracks and the mixer", "guide/add-track.png"),
    picture!("Changing instruments during a song", "guide/sounds.png"),
    picture!(
        "Changing instruments during a song",
        "guide/sound-changes.png"
    ),
    picture!("Tuning and the tuner", "guide/tuner.png"),
    picture!("Harmony", "guide/harmony.png"),
    picture!("Voices", "guide/voices.png"),
    picture!("Copy and paste", "guide/special-paste.png"),
    picture!("Playing back", "guide/transport.png"),
    picture!("Falling notes", "readme/falling.png"),
    picture!("Files, tabs and templates", "guide/start-screen.png"),
    picture!("Import and export", "guide/batch.png"),
    picture!("Printing and the stylesheet", "guide/print-preview.png"),
    picture!("Panels", "guide/keyboard.png"),
    picture!("Command palette", "guide/command-palette.png"),
    picture!("Chords and scales", "readme/scales.png"),
    picture!("Chords and scales", "readme/chords.png"),
    picture!("Chords and scales", "readme/identify.png"),
    picture!("Chords and scales", "guide/caged.png"),
    picture!("Chords and scales", "guide/caged-banjo.png"),
    picture!("Circle of fifths", "readme/circle.png"),
    picture!("Progressions", "guide/progressions.png"),
    picture!("Ear training", "readme/ear.png"),
    picture!("Pitch trainer", "readme/pitch.png"),
    picture!("Chord charts", "readme/chart.png"),
    picture!("Key and capo", "guide/keyfit.png"),
    picture!("Number charts", "readme/numbers.png"),
    picture!("Stage mode", "readme/stage.png"),
    picture!("Set lists", "readme/setlist.png"),
    picture!(
        "Suggest chords for a chord chart",
        "guide/suggest-chords.png"
    ),
    picture!("The AI assistant", "guide/assistant.png"),
];

/// A PNG's width and height, from its header.
fn png_size(png: &[u8]) -> Option<Vec2> {
    let number = |at: usize| Some(u32::from_be_bytes(png.get(at..at + 4)?.try_into().ok()?) as f32);
    Some(Vec2::new(number(16)?, number(20)?))
}

/// A picture of the guide, no wider than its text or than itself. Its room is kept from
/// the start, so that the contents lead to the right place, and it is read when it first
/// comes into view.
fn guide_picture(
    ui: &mut egui::Ui,
    loaded: &mut HashMap<&'static str, egui::TextureHandle>,
    name: &'static str,
    png: &'static [u8],
) {
    let Some(full) = png_size(png) else { return };
    ui.add_space(6.0);
    let width = full.x.min(ui.available_width());
    let (rect, _) = ui.allocate_exact_size(full * (width / full.x), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let texture = loaded.entry(name).or_insert_with(|| {
        let image = image::load_from_memory(png)
            .map(|i| i.to_rgba8())
            .unwrap_or_default();
        let size = [image.width() as usize, image.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
        // Smoothed, as the pictures are shown smaller than they are.
        let smooth =
            egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
        ui.ctx().load_texture(name, pixels, smooth)
    });
    egui::Image::new((texture.id(), rect.size())).paint_at(ui, rect);
}

#[cfg(test)]
#[test]
fn every_guide_picture_has_its_section_and_can_be_read() {
    for &(title, name, png) in GUIDE_PICTURES {
        assert_eq!(
            GUIDE.iter().filter(|s| s.0 == title).count(),
            1,
            "{name}: {title}"
        );
        let image = image::load_from_memory(png).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            png_size(png),
            Some(Vec2::new(image.width() as f32, image.height() as f32)),
            "{name}"
        );
        assert_eq!(
            GUIDE_PICTURES.iter().filter(|p| p.1 == name).count(),
            1,
            "{name} is there once"
        );
    }
}

#[cfg(test)]
#[test]
fn every_guide_shortcut_names_an_action() {
    for (title, body) in GUIDE {
        let filled = super::shortcuts::fill_keys(body);
        assert!(
            !filled.contains('{') && !filled.contains('}'),
            "{title}: an unknown action in {{...}}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_names() {
        assert_eq!(
            detect_chord(&[43, 47, 50, 55, 59, 67]).as_deref(),
            Some("G")
        );
        assert_eq!(
            detect_chord(&[40, 47, 52, 55, 59, 64]).as_deref(),
            Some("Em")
        );
        assert_eq!(detect_chord(&[48, 52, 55, 58]).as_deref(), Some("C7"));
    }
}
