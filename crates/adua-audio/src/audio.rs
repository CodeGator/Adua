//! The sequencer: turns a song into timed notes and plays them with the built-in
//! instruments (see synth.rs), so songs can be heard without any sound bank.

use crate::effects::Chain;
use crate::model::*;
use crate::num;
use crate::synth::{Pool, TrackEq, Voice};
use adua_model::effects::Effect;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

/// The voice a note is synthesized with: one for each kind of instrument, and the click.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Timbre {
    /// A steel string acoustic guitar.
    Steel,
    /// A nylon string guitar.
    Nylon,
    /// A clean electric guitar.
    Clean,
    /// An overdriven electric guitar.
    Overdrive,
    /// A distorted electric guitar.
    Distortion,
    /// A bass guitar.
    Bass,
    /// A ukulele.
    Uke,
    /// A banjo.
    Banjo,
    /// A mandolin.
    Mandolin,
    /// An acoustic piano.
    Piano,
    /// An electric piano.
    EPiano,
    /// An organ.
    Organ,
    /// A synthesizer.
    Synth,
    /// A singing voice.
    Voice,
    /// Bowed strings.
    Bowed,
    /// Brass.
    Brass,
    /// Reed instruments.
    Reed,
    /// A flute.
    Flute,
    /// Drums and percussion.
    Drum,
    /// The metronome's click on the first beat of a bar.
    ClickHigh,
    /// The metronome's click on the other beats.
    ClickLow,
}

impl Timbre {
    /// The built-in sound of a track: its instrument's, or where another sound is chosen, that
    /// of the nearest instrument to it.
    pub fn of_track(t: &Track) -> Timbre {
        Timbre::of_program(t.instrument, t.program())
    }

    /// The built-in sound for a MIDI program chosen on an instrument's track.
    pub fn of_program(instrument: Instrument, program: u8) -> Timbre {
        if instrument != Instrument::Drums && program != instrument.midi_program() {
            Timbre::of(Instrument::from_midi_program(program))
        } else {
            Timbre::of(instrument)
        }
    }

    /// The voice an instrument is played with.
    pub fn of(i: Instrument) -> Timbre {
        match i {
            Instrument::SteelGuitar => Timbre::Steel,
            Instrument::NylonGuitar => Timbre::Nylon,
            Instrument::CleanGuitar => Timbre::Clean,
            Instrument::OverdriveGuitar => Timbre::Overdrive,
            Instrument::DistortionGuitar => Timbre::Distortion,
            Instrument::Bass => Timbre::Bass,
            Instrument::Ukulele => Timbre::Uke,
            Instrument::Banjo => Timbre::Banjo,
            Instrument::Mandolin => Timbre::Mandolin,
            Instrument::Piano => Timbre::Piano,
            Instrument::ElectricPiano => Timbre::EPiano,
            Instrument::Organ => Timbre::Organ,
            Instrument::Synth => Timbre::Synth,
            Instrument::LeadVocals | Instrument::Choir => Timbre::Voice,
            Instrument::Violin | Instrument::Cello | Instrument::Strings => Timbre::Bowed,
            Instrument::Trumpet => Timbre::Brass,
            Instrument::Saxophone => Timbre::Reed,
            Instrument::Flute => Timbre::Flute,
            Instrument::Drums => Timbre::Drum,
        }
    }
    /// Held notes (voices, bowed strings, winds, organ) keep sounding until released.
    pub fn sustained(self) -> bool {
        matches!(
            self,
            Timbre::Organ
                | Timbre::Synth
                | Timbre::Voice
                | Timbre::Bowed
                | Timbre::Brass
                | Timbre::Reed
                | Timbre::Flute
        )
    }
}

/// One note as the player is given it: when it starts, how long it lasts and how it sounds.
#[derive(Clone, Debug)]
pub struct NoteEvent {
    /// When it starts, in samples from the start of the song.
    pub start: u64,
    /// How long it lasts, in samples.
    pub len: u64,
    /// Its pitch in Hz.
    pub freq: f32,
    /// Pitch change in semitones reached at `bend_end` fraction of the note.
    pub bend: f32,
    /// Slide target in semitones, applied over the last part of the note.
    pub slide: f32,
    /// Whether it has vibrato.
    pub vibrato: bool,
    /// How hard it is played, 0 to 1.
    pub vel: f32,
    /// Where it sits, from -1 (left) to 1 (right).
    pub pan: f32,
    /// The voice that plays it.
    pub timbre: Timbre,
    /// Palm muted.
    pub muted: bool,
    /// A dead note.
    pub dead: bool,
    /// A harmonic.
    pub harmonic: bool,
    /// Entered softly, as after a hammer-on, rather than struck.
    pub soft_attack: bool,
    /// The track it belongs to, by place in the song.
    pub track: usize,
    /// Its string, 0 being the highest.
    pub string: u8,
    /// Its fret.
    pub fret: u8,
    /// Its track has "Stringed" off: it ends an earlier note of its pitch, not of its string.
    pub rings_over: bool,
    /// 0 bend up, 1 bend and release, 2 pre-bend, 3 pre-bend and release.
    pub bend_shape: u8,
    /// The exact shape of a bend that is none of those four.
    pub bend_curve: Option<BendCurve>,
    /// The whammy bar of its beat, spread over the beat's length.
    pub whammy: Option<WhammyBar>,
    /// Starting pitch offset (semitones) that glides to the note.
    pub slide_in: f32,
    /// Whether the vibrato is a wide one.
    pub wide_vibrato: bool,
    /// Whether it swells in from silence.
    pub fade_in: bool,
    /// The note as MIDI: pitch (as sounding), channel and General MIDI program. None for the
    /// metronome click, which is never sent to a MIDI device.
    pub midi: Option<MidiNote>,
    /// The kit a drum note is played on (the standard kit for any other note).
    pub kit: crate::drums::DrumKit,
    /// Which of its track's sounds it is played in (0 is the first), whose effects it goes through.
    pub sound: u8,
}

impl NoteEvent {
    /// Its pitch moves while it sounds (bend, slide or vibrato).
    fn moves(&self) -> bool {
        self.bend != 0.0
            || self.whammy.is_some()
            || self.slide != 0.0
            || self.slide_in != 0.0
            || self.vibrato
    }
}

/// What a MIDI device needs to play a `NoteEvent`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidiNote {
    /// The MIDI note number.
    pub pitch: u8,
    /// The MIDI channel, from 0.
    pub channel: u8,
    /// The General MIDI program, from 0.
    pub program: u8,
    /// The bank, for a track that changes sound: the device is then told the sound again
    /// when it differs. None: the track's sound as set when playing starts.
    pub bank: Option<(u8, u8)>,
}

impl MidiNote {
    /// The MIDI note of a track's pitch (in semitones, as sounding, with harmonics shifted).
    /// `build_schedule` gives it its channel.
    pub fn of(track: &Track, pitch: f32) -> Option<MidiNote> {
        Some(MidiNote {
            pitch: num::whole::<u8>(pitch.round().clamp(0.0, 127.0)),
            channel: 0,
            program: track.program(),
            bank: None,
        })
    }
}

/// What is played through the sound device is turned down by this (about 11 dB): as rendered it
/// is far louder than other programs. Set by the owner's ear against Guitar Pro 8 (2026-12-30).
const DEVICE_LEVEL: f32 = 0.27;

/// Room made ahead of time for sounding notes; more than this allocates.
const VOICE_ROOM: usize = 512;

/// What is playing and where it has got to. The sound callback owns it and renders from it.
pub struct PlayerState {
    /// Whether a song is playing.
    pub playing: bool,
    /// How far it has got, in samples.
    pub pos: u64,
    /// Where it ends, in samples.
    pub end: u64,
    events: Vec<NoteEvent>,
    /// The pitch curve each event sends to a MIDI device, worked out ahead of time.
    bends: Vec<Bend>,
    next_ev: usize,
    voices: Vec<Voice>,
    pool: Pool,
    sample_rate: f32,
    /// The master volume.
    pub master: f32,
    /// The samples played over and over, from the first up to the second.
    pub loop_range: Option<(u64, u64)>,
    /// Voices currently sounding (track, string, fret) for the fretboard.
    sounding: Vec<(usize, u8, u8)>,
    mix: Mix,
    /// The volume each track's events were scheduled at, and where its mixer is now; empty
    /// when the events are to be played as they are.
    scheduled_at: Vec<f32>,
    levels: Vec<Level>,
    /// Where notes go when a MIDI output is playing too.
    pub midi: MidiLink,
}

/// A track's place in the mixer while a song plays.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Level {
    /// Zero for a track that is muted, or not soloed while another is.
    pub volume: f32,
    /// Where it sits, from -1 (left) to 1 (right).
    pub pan: f32,
    /// A MIDI track: silent here while a MIDI output is open, which plays it.
    pub midi: bool,
}

/// Every track's level, in track order.
pub fn levels(tracks: &[Track]) -> Vec<Level> {
    let any_solo = tracks.iter().any(|t| t.solo);
    tracks
        .iter()
        .map(|t| {
            let heard = !t.mute && (!any_solo || t.solo);
            Level {
                volume: if heard { t.volume } else { 0.0 },
                pan: t.pan,
                midi: t.plays_midi,
            }
        })
        .collect()
}

/// The song as it is scheduled for playing with a mixer that can still be moved: every track
/// is there, muted or not, and one turned right down is scheduled at full volume, so that it
/// can be turned up. With it, the volume each track's notes were scheduled at, then (after one
/// for every track) the pan each track had, so that a pan the mixer hasn't moved leaves the notes
/// to the pan a mix change in the score gave them.
pub fn for_live_play(song: &Song) -> (Song, Vec<f32>) {
    let mut song = song.clone();
    for t in &mut song.tracks {
        (t.mute, t.solo) = (false, false);
        if t.volume < 0.05 {
            t.volume = 1.0;
        }
    }
    let at = song
        .tracks
        .iter()
        .map(|t| t.volume)
        .chain(song.tracks.iter().map(|t| t.pan))
        .collect();
    (song, at)
}

/// What to play, for `Audio::play`.
pub struct Playback {
    /// In order of start.
    pub events: Vec<NoteEvent>,
    /// Where to start, in samples.
    pub pos: u64,
    /// Where the song ends, in samples.
    pub end: u64,
    /// The samples to play over and over, from the first up to the second.
    pub loop_range: Option<(u64, u64)>,
    /// The master volume.
    pub master: f32,
    /// Where notes go when a MIDI output is playing too.
    pub midi: MidiLink,
    /// The volume each track's events were scheduled at (see `for_live_play`).
    pub scheduled_at: Vec<f32>,
    /// Each track's mixer settings, in the order of the tracks.
    pub levels: Vec<Level>,
}

/// A song ready to be played: its events, with what the MIDI output needs for them.
pub struct Program {
    events: Vec<NoteEvent>,
    bends: Vec<Bend>,
}

impl Program {
    /// `events` are in order of start.
    pub fn new(events: Vec<NoteEvent>, sr: f32) -> Program {
        let bends = (0..events.len())
            .map(|i| midi_bend(&events, i, sr))
            .collect();
        Program { events, bends }
    }
}

/// Each track's equalizer and extra gain (the mixer's Focus knob), and its mix bus;
/// all empty while no track needs them, so the plain mix costs nothing extra.
#[derive(Default)]
pub struct Mix {
    eq: Vec<TrackEq>,
    gain: Vec<f32>,
    bus: Vec<(f32, f32)>,
    /// The effects of each sound that has any.
    chains: Vec<Chain>,
}

impl Mix {
    /// Every track's equalizer and extra gain, in track order.
    pub fn new(eqs: &[Equalizer], gains: &[f32], sr: f32) -> Mix {
        let any_eq = eqs.iter().any(|e| e.audible());
        let any_gain = gains.iter().any(|g| (g - 1.0).abs() > 1e-4);
        let n = if any_eq || any_gain {
            eqs.len().max(gains.len())
        } else {
            0
        };
        let mut eq = vec![];
        if any_eq {
            eq.resize_with(eqs.len(), TrackEq::default);
            for (eq, e) in eq.iter_mut().zip(eqs) {
                eq.set(e, sr);
            }
        }
        Mix {
            eq,
            gain: if any_gain { gains.to_vec() } else { vec![] },
            bus: vec![(0.0, 0.0); n],
            chains: vec![],
        }
    }

    /// The same mix with the effect pedals of every sound of `tracks`, which are each track's
    /// sounds' chains, in order.
    pub fn with_effects(mut self, tracks: &[TrackEffects], sr: f32) -> Mix {
        self.chains = tracks
            .iter()
            .enumerate()
            .flat_map(|(t, sounds)| {
                sounds
                    .iter()
                    .enumerate()
                    .filter_map(move |(k, effects)| Chain::new(t, num::fit::<u8>(k), effects, sr))
            })
            .collect();
        self
    }
}

/// The effect pedals of each sound of a track, the first sound's first.
pub type TrackEffects = Vec<Vec<Effect>>;

/// The equalizer a track is heard through: none for a MIDI track.
pub fn heard_equalizer(t: &Track) -> Equalizer {
    if t.plays_midi {
        Equalizer::default()
    } else {
        t.equalizer
    }
}

/// Every track's effect pedals, in track order; a MIDI track's are not heard.
pub fn effects_of(tracks: &[Track]) -> Vec<TrackEffects> {
    tracks
        .iter()
        .map(|t| {
            (0..t.sound_count())
                .map(|k| {
                    if t.plays_midi {
                        vec![]
                    } else {
                        t.sound_effects(k).to_vec()
                    }
                })
                .collect()
        })
        .collect()
}

/// How much louder than scheduled a track's notes are played now, and its pan.
fn level_of(levels: &[Level], scheduled_at: &[f32], track: usize) -> (f32, Option<f32>) {
    match (levels.get(track), scheduled_at.get(track)) {
        (Some(l), Some(&at)) if at > 0.0 => {
            // The pan only takes over when the mixer has moved it from the track's own.
            let unmoved = scheduled_at
                .get(levels.len() + track)
                .is_some_and(|&p| (p - l.pan).abs() < 1e-4);
            (l.volume / at, if unmoved { None } else { Some(l.pan) })
        }
        _ => (1.0, None),
    }
}

/// A pitch curve for a MIDI device (see `MidiCmd::Note`). None for a note that doesn't bend.
type Bend = Option<Arc<[(f32, f32)]>>;

/// Another note of the same MIDI channel sounds at the same time as event `idx`.
fn midi_overlap(events: &[NoteEvent], idx: usize) -> bool {
    let Some(e) = events.get(idx) else {
        return false;
    };
    let ch = e.midi.map(|m| m.channel);
    let end = e.start + e.len;
    // Events are in order of start; earlier notes can still be sounding, so look back a
    // little way, and forward to the end of this note.
    let from = idx.saturating_sub(64);
    for (j, o) in events.iter().enumerate().skip(from) {
        if o.start >= end {
            break;
        }
        if j != idx && !o.dead && o.midi.map(|m| m.channel) == ch && o.start + o.len > e.start {
            return true;
        }
    }
    false
}

/// The pitch wheel belongs to the whole channel, so a bend, slide or vibrato is only sent when
/// no other note of the channel sounds with it.
fn midi_bend(events: &[NoteEvent], idx: usize, sr: f32) -> Bend {
    let e = &events[idx];
    if e.midi.is_none() || e.dead || !e.moves() || midi_overlap(events, idx) {
        return None;
    }
    let depth = if e.wide_vibrato { 0.9 } else { 0.35 };
    let curve = crate::midi::pitch_curve(
        e.bend,
        e.bend_shape,
        e.bend_curve.as_ref(),
        e.whammy.as_ref(),
        e.slide,
        e.slide_in,
        e.vibrato.then_some(depth),
        e.len as f32 / sr,
    );
    (!curve.is_empty()).then(|| curve.into())
}

/// A player's link to the MIDI output (empty when there is none).
#[derive(Default)]
pub struct MidiLink {
    /// The queue of the MIDI thread; None when no output is open.
    pub tx: Option<std::sync::mpsc::SyncSender<crate::midi::MidiCmd>>,
    /// The built-in sound is silent for the song: the MIDI device does the playing.
    pub mute_builtin: bool,
}

impl MidiLink {
    fn send(&self, c: crate::midi::MidiCmd) {
        if let Some(tx) = &self.tx {
            // Never wait: a full channel drops the message.
            let _ = tx.try_send(c);
        }
    }
}

impl PlayerState {
    /// A stopped player with nothing to play.
    pub fn new(sample_rate: f32) -> PlayerState {
        PlayerState {
            playing: false,
            pos: 0,
            end: 0,
            events: vec![],
            bends: vec![],
            next_ev: 0,
            voices: Vec::with_capacity(VOICE_ROOM),
            pool: Pool::new(sample_rate),
            sample_rate,
            master: 0.9,
            loop_range: None,
            sounding: Vec::with_capacity(VOICE_ROOM),
            mix: Mix::default(),
            scheduled_at: vec![],
            levels: vec![],
            midi: Default::default(),
        }
    }

    /// Takes a song to play from `pos`, and gives back the one it had.
    pub fn load(&mut self, mut program: Program, pos: u64) -> Program {
        std::mem::swap(&mut self.events, &mut program.events);
        std::mem::swap(&mut self.bends, &mut program.bends);
        self.pos = pos;
        self.next_ev = self.events.partition_point(|e| e.start < pos);
        program
    }

    /// Takes a new mix, and gives back the one it had.
    pub fn set_mix(&mut self, mut mix: Mix) -> Mix {
        for (new, old) in mix.eq.iter_mut().zip(&self.mix.eq) {
            new.carry_on_from(old);
        }
        for new in &mut mix.chains {
            let same = |old: &&mut Chain| (old.track, old.sound) == (new.track, new.sound);
            if let Some(old) = self.mix.chains.iter_mut().find(same) {
                new.carry_on_from(old);
            }
        }
        std::mem::swap(&mut self.mix, &mut mix);
        mix
    }

    /// Plays a note by itself (`start` samples from now), whether or not a song is playing.
    pub fn sound_now(&mut self, e: &NoteEvent) {
        let mut v = Voice::new(e, self.sample_rate, &mut self.pool);
        v.delay = e.start;
        v.preview = true;
        self.voices.push(v);
    }

    /// Takes the volumes the song's events were scheduled at, and gives back the old ones.
    pub fn set_scheduled_at(&mut self, volumes: Vec<f32>) -> Vec<f32> {
        std::mem::replace(&mut self.scheduled_at, volumes)
    }

    /// Moves the tracks' volume and pan, for sounding notes too, and gives back the old ones.
    pub fn set_levels(&mut self, levels: Vec<Level>) -> Vec<Level> {
        let old = std::mem::replace(&mut self.levels, levels);
        for v in &mut self.voices {
            if !v.preview && !v.click {
                let (gain, pan) = level_of(&self.levels, &self.scheduled_at, v.track);
                v.place(gain, pan);
            }
        }
        old
    }

    /// Fills `out` with the next stretch of sound. It neither waits nor asks for memory, so
    /// that the sound callback can call it.
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        let sr = self.sample_rate;
        let frames = out.len() / channels.max(1);
        for i in 0..frames {
            if self.playing {
                while self.next_ev < self.events.len()
                    && self.events[self.next_ev].start <= self.pos
                {
                    let e = self.events[self.next_ev].clone();
                    // Cut a previous note on the same string of the same track, or with
                    // "Stringed" off, of the same pitch.
                    if e.timbre != Timbre::ClickHigh && e.timbre != Timbre::ClickLow {
                        for v in &mut self.voices {
                            let same = if e.rings_over {
                                v.pitch() == e.freq
                            } else {
                                v.string == e.string
                            };
                            if v.track == e.track && same && !v.click && v.t < v.len {
                                v.len = v.t;
                            }
                        }
                    }
                    let (gain, pan) = level_of(&self.levels, &self.scheduled_at, e.track);
                    let mut voice = Voice::new(&e, sr, &mut self.pool);
                    voice.place(gain, pan);
                    voice.settle();
                    self.voices.push(voice);
                    if let Some(m) = e.midi
                        && !e.dead
                        && gain > 0.0
                    {
                        self.midi.send(crate::midi::MidiCmd::Note {
                            sound: m.bank.map(|(msb, lsb)| (msb, lsb, m.program)),
                            bend: self.bends.get(self.next_ev).cloned().flatten(),
                            ch: m.channel,
                            pitch: m.pitch,
                            vel: num::whole::<u8>((e.vel * gain).clamp(0.05, 1.0) * 127.0),
                            // Where in this buffer the note falls, so a run keeps its rhythm.
                            delay: i as f32 / sr,
                            dur: e.len as f32 / sr,
                        });
                    }
                    self.next_ev += 1;
                }
                self.pos += 1;
                if let Some((a, b)) = self.loop_range {
                    if self.pos >= b {
                        self.pos = a;
                        self.next_ev = self.events.partition_point(|e| e.start < a);
                        self.midi.send(crate::midi::MidiCmd::AllOff);
                        for v in &mut self.voices {
                            if v.len > v.t {
                                v.len = v.t;
                            }
                        }
                    }
                } else if self.pos >= self.end {
                    self.playing = false;
                }
            }
            let (mut l, mut r) = (0.0f32, 0.0f32);
            let bus = &mut self.mix.bus;
            let chains = &mut self.mix.chains;
            let pool = &mut self.pool;
            let mute_song = self.midi.mute_builtin;
            let output = self.midi.tx.is_some();
            let levels = &self.levels;
            self.voices.retain_mut(|v| {
                let (mut a, mut b, alive) = v.next(sr);
                let device = output && levels.get(v.track).is_some_and(|l| l.midi);
                if (mute_song || device) && !v.preview {
                    (a, b) = (0.0, 0.0);
                }
                // Through its sound's effects first, when it has any.
                let through = chains
                    .iter_mut()
                    .find(|c| !v.click && (c.track, c.sound) == (v.track, v.sound));
                match (through, bus.get_mut(v.track)) {
                    (Some(c), _) => {
                        c.input.0 += a;
                        c.input.1 += b;
                    }
                    (None, Some(t)) if !v.click => {
                        t.0 += a;
                        t.1 += b;
                    }
                    _ => {
                        l += a;
                        r += b;
                    }
                }
                if !alive {
                    v.recycle(pool);
                }
                alive
            });
            // Every chain runs, so that it rings on after its notes have ended.
            for c in &mut self.mix.chains {
                let (a, b) = c.run();
                match self.mix.bus.get_mut(c.track) {
                    Some(t) => {
                        t.0 += a;
                        t.1 += b;
                    }
                    None => {
                        l += a;
                        r += b;
                    }
                }
            }
            for (k, t) in self.mix.bus.iter_mut().enumerate() {
                let (mut a, mut b) = *t;
                if let Some(eq) = self.mix.eq.get_mut(k)
                    && eq.is_on()
                {
                    (a, b) = eq.run(a, b);
                }
                let g = self.mix.gain.get(k).copied().unwrap_or(1.0);
                l += a * g;
                r += b * g;
                *t = (0.0, 0.0);
            }
            l = (l * self.master).tanh();
            r = (r * self.master).tanh();
            let base = i * channels;
            if channels == 1 {
                out[base] = (l + r) * 0.5;
            } else {
                out[base] = l;
                out[base + 1] = r;
                for c in 2..channels {
                    out[base + c] = 0.0;
                }
            }
        }
        self.sounding.clear();
        let (levels, scheduled_at) = (&self.levels, &self.scheduled_at);
        self.sounding.extend(
            self.voices
                .iter()
                .filter(|v| !v.click && v.t < v.len)
                .filter(|v| v.preview || level_of(levels, scheduled_at, v.track).0 > 0.0)
                .map(|v| (v.track, v.string, v.fret)),
        );
    }

    /// Changes where the song's notes go, and gives back the old link.
    pub fn set_midi(&mut self, midi: MidiLink) -> MidiLink {
        // Nothing is left sounding on the device being left.
        self.midi.send(crate::midi::MidiCmd::AllOff);
        std::mem::replace(&mut self.midi, midi)
    }

    /// Stops playback, letting the notes that are sounding die away quickly.
    pub fn stop_all(&mut self) {
        self.playing = false;
        self.midi.send(crate::midi::MidiCmd::AllOff);
        for v in &mut self.voices {
            if v.len > v.t {
                v.len = v.t;
            }
        }
    }
}

/// How many sounding notes the window is told about.
const SHOWN: usize = 64;
/// Room for commands the player hasn't taken yet, and for old data not yet freed.
const QUEUE: usize = 256;

/// What the window asks of the player.
enum Command {
    /// `what.events` are in `program`.
    Play {
        program: Program,
        what: Playback,
        run: u16,
    },
    Stop,
    Master(f32),
    Midi(MidiLink),
    Mix(Mix),
    Levels(Vec<Level>),
    Preview(Vec<NoteEvent>),
}

/// What the player has finished with. The window's thread frees it, not the sound callback.
#[allow(dead_code)] // Only ever dropped.
enum Used {
    Program(Program),
    Midi(MidiLink),
    Mix(Mix),
    Volumes(Vec<f32>),
    Levels(Vec<Level>),
    Notes(Vec<NoteEvent>),
}

/// Where the player has got to, for the window to read without waiting.
struct Shared {
    /// `pack`ed: which `play` it belongs to, whether it is playing, and the position.
    status: AtomicU64,
    sounding: [AtomicU64; SHOWN],
    count: AtomicUsize,
    sample_rate: AtomicU32,
}

const PLAYING_BIT: u64 = 1 << 47;

fn pack(run: u16, playing: bool, pos: u64) -> u64 {
    (u64::from(run) << 48) | if playing { PLAYING_BIT } else { 0 } | (pos & (PLAYING_BIT - 1))
}

/// The player's end: it belongs to the sound callback, which never waits for the window.
struct Feed {
    state: PlayerState,
    commands: Receiver<Command>,
    used: SyncSender<Used>,
    shared: Arc<Shared>,
    run: u16,
}

impl Feed {
    fn give_back(&self, u: Used) {
        // The window empties this whenever it sends something, so it doesn't fill.
        let _ = self.used.try_send(u);
    }

    fn take_commands(&mut self) {
        while let Ok(c) = self.commands.try_recv() {
            match c {
                Command::Play { program, what, run } => {
                    let old = std::mem::replace(&mut self.state.midi, what.midi);
                    self.give_back(Used::Midi(old));
                    self.state.stop_all();
                    let old = self.state.load(program, what.pos);
                    self.give_back(Used::Program(old));
                    // The notes still dying away keep the level they have.
                    let old = self.state.set_scheduled_at(what.scheduled_at);
                    self.give_back(Used::Volumes(old));
                    let old = std::mem::replace(&mut self.state.levels, what.levels);
                    self.give_back(Used::Levels(old));
                    self.state.end = what.end;
                    self.state.master = what.master;
                    self.state.loop_range = what.loop_range;
                    self.state.playing = true;
                    self.run = run;
                    // The list the events came in, emptied into `program`.
                    self.give_back(Used::Notes(what.events));
                }
                Command::Stop => self.state.stop_all(),
                Command::Master(m) => self.state.master = m,
                Command::Midi(midi) => {
                    let old = self.state.set_midi(midi);
                    self.give_back(Used::Midi(old));
                }
                Command::Mix(mix) => {
                    let old = self.state.set_mix(mix);
                    self.give_back(Used::Mix(old));
                }
                Command::Levels(levels) => {
                    let old = self.state.set_levels(levels);
                    self.give_back(Used::Levels(old));
                }
                Command::Preview(notes) => {
                    for e in &notes {
                        self.state.sound_now(e);
                    }
                    self.give_back(Used::Notes(notes));
                }
            }
        }
    }

    fn publish(&self) {
        let s = &self.state;
        for (slot, &(track, string, fret)) in self.shared.sounding.iter().zip(&s.sounding) {
            let v = ((track as u64) << 16) | (u64::from(string) << 8) | u64::from(fret);
            slot.store(v, Ordering::Relaxed);
        }
        self.shared
            .count
            .store(s.sounding.len().min(SHOWN), Ordering::Release);
        self.shared
            .status
            .store(pack(self.run, s.playing, s.pos), Ordering::Release);
    }

    /// The next stretch of sound.
    fn fill(&mut self, out: &mut [f32], channels: usize) {
        self.take_commands();
        self.state.render(out, channels);
        for x in out.iter_mut() {
            *x *= DEVICE_LEVEL;
        }
        self.publish();
    }
}

/// The window's side of the player: sends it commands and reads how far it has got.
pub struct Audio {
    commands: SyncSender<Command>,
    used: Receiver<Used>,
    shared: Arc<Shared>,
    /// Counts the calls to `play`, so that a report from before the latest one is ignored.
    run: Cell<u16>,
    /// Where the latest `play` began.
    from: Cell<u64>,
    _stream: Option<cpal::Stream>,
    /// Why there is no sound, when the output couldn't be opened.
    pub error: Option<String>,
}

impl Audio {
    /// Sound through the named output device (the system's default when it is None
    /// or no longer connected), with a fixed buffer size in samples when one is given.
    pub fn with_output(device: Option<&str>, buffer: Option<u32>) -> Audio {
        let (mut a, feed) = Audio::unconnected();
        // Tests are silent: the player is there and takes notes, but no device is opened.
        if !crate::devices_allowed() {
            return a;
        }
        // A buffer size the device refuses falls back to the device's own.
        let tried = a.start(device, buffer, feed).or_else(|e| {
            if buffer.is_none() {
                return Err(e);
            }
            // The first try used up its player, so this one gets another.
            let (fresh, feed) = Audio::unconnected();
            a = fresh;
            a.start(device, None, feed)
        });
        match tried {
            Ok(s) => a._stream = Some(s),
            Err(e) => a.error = Some(e),
        }
        a
    }

    /// Without a sound device (used for screenshots and tests).
    pub fn silent() -> Audio {
        let (mut a, _) = Audio::unconnected();
        a.error = Some("Sound is off".into());
        a
    }

    /// The window's end and the player's, joined to each other but not to a device.
    fn unconnected() -> (Audio, Feed) {
        let (commands, inbox) = sync_channel(QUEUE);
        let (outbox, used) = sync_channel(QUEUE);
        let shared = Arc::new(Shared {
            status: AtomicU64::new(0),
            sounding: std::array::from_fn(|_| AtomicU64::new(0)),
            count: AtomicUsize::new(0),
            sample_rate: AtomicU32::new(44100.0f32.to_bits()),
        });
        let feed = Feed {
            state: PlayerState::new(44100.0),
            commands: inbox,
            used: outbox,
            shared: shared.clone(),
            run: 0,
        };
        let audio = Audio {
            commands,
            used,
            shared,
            run: Cell::new(0),
            from: Cell::new(0),
            _stream: None,
            error: None,
        };
        (audio, feed)
    }

    fn send(&self, c: Command) {
        while self.used.try_recv().is_ok() {}
        // Never wait. Without a device there is no one to take it.
        let _ = self.commands.try_send(c);
    }

    /// Plays a song, in place of whatever was playing.
    pub fn play(&self, mut what: Playback) {
        let run = self.run.get().wrapping_add(1);
        self.run.set(run);
        self.from.set(what.pos);
        let program = Program::new(std::mem::take(&mut what.events), self.sample_rate());
        self.send(Command::Play { program, what, run });
    }

    /// The tracks' volume, pan, mute and solo, for the song that is playing.
    pub fn set_levels(&self, levels: Vec<Level>) {
        self.send(Command::Levels(levels));
    }

    /// Stops playback.
    pub fn stop(&self) {
        self.send(Command::Stop);
    }

    /// Sets the master volume.
    pub fn set_master(&self, master: f32) {
        self.send(Command::Master(master));
    }

    /// For when the MIDI output or its settings change.
    pub fn set_midi(&self, midi: MidiLink) {
        self.send(Command::Midi(midi));
    }

    /// Sets every track's equalizer, extra gain and effect pedals, in track order.
    pub fn set_track_mix(&self, eqs: &[Equalizer], gains: &[f32], effects: &[TrackEffects]) {
        let sr = self.sample_rate();
        let mix = Mix::new(eqs, gains, sr).with_effects(effects, sr);
        self.send(Command::Mix(mix));
    }

    /// Plays notes by themselves, each `start` samples from now.
    pub fn preview(&self, notes: Vec<NoteEvent>) {
        self.send(Command::Preview(notes));
    }

    /// The position of the latest `play`, and whether it is still going.
    pub fn status(&self) -> (u64, bool) {
        let s = self.shared.status.load(Ordering::Acquire);
        if (s >> 48) as u16 != self.run.get() {
            // The player hasn't got to it yet.
            return (self.from.get(), true);
        }
        (s & (PLAYING_BIT - 1), s & PLAYING_BIT != 0)
    }

    /// The notes sounding now, as (track, string, fret).
    pub fn sounding(&self) -> Vec<(usize, u8, u8)> {
        let n = self.shared.count.load(Ordering::Acquire).min(SHOWN);
        self.shared.sounding[..n]
            .iter()
            .map(|slot| {
                let v = slot.load(Ordering::Relaxed);
                let [fret, string, ..] = v.to_le_bytes();
                ((v >> 16) as usize, string, fret)
            })
            .collect()
    }

    fn start(
        &self,
        name: Option<&str>,
        buffer: Option<u32>,
        mut feed: Feed,
    ) -> Result<cpal::Stream, String> {
        let host = cpal::default_host();
        let chosen = name.and_then(|n| {
            host.output_devices()
                .ok()?
                .find(|d| d.name().map(|x| x == n).unwrap_or(false))
        });
        let device = chosen
            .or_else(|| host.default_output_device())
            .ok_or_else(|| "No sound output device found".to_string())?;
        let cfg = device.default_output_config().map_err(|e| e.to_string())?;
        let channels = cfg.channels() as usize;
        let sr = cfg.sample_rate().0 as f32;
        feed.state = PlayerState::new(sr);
        self.shared
            .sample_rate
            .store(sr.to_bits(), Ordering::Relaxed);
        let mut config: cpal::StreamConfig = cfg.config();
        if let Some(b) = buffer {
            config.buffer_size = cpal::BufferSize::Fixed(b);
        }
        let err_fn = |e| eprintln!("audio error: {e}");
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => device.build_output_stream(
                &config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| feed.fill(data, channels),
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => {
                // Room for a second of sound, far more than a device asks for at once.
                let mut buf: Vec<f32> = Vec::with_capacity(num::whole::<usize>(sr) * channels);
                device.build_output_stream(
                    &config,
                    move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                        buf.resize(data.len(), 0.0);
                        feed.fill(&mut buf, channels);
                        for (d, x) in data.iter_mut().zip(buf.iter()) {
                            *d = num::whole::<i16>(x.clamp(-1.0, 1.0) * 32767.0);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            cpal::SampleFormat::U16 => {
                let mut buf: Vec<f32> = Vec::with_capacity(num::whole::<usize>(sr) * channels);
                device.build_output_stream(
                    &config,
                    move |data: &mut [u16], _: &cpal::OutputCallbackInfo| {
                        buf.resize(data.len(), 0.0);
                        feed.fill(&mut buf, channels);
                        for (d, x) in data.iter_mut().zip(buf.iter()) {
                            *d = num::whole::<u16>((x.clamp(-1.0, 1.0) * 0.5 + 0.5) * 65535.0);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            f => return Err(format!("Unsupported sample format {f:?}")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(stream)
    }

    /// The names of the sound output devices that are connected now.
    pub fn output_device_names() -> Vec<String> {
        cpal::default_host()
            .output_devices()
            .map(|it| it.filter_map(|d| d.name().ok()).collect())
            .unwrap_or_default()
    }

    /// The rate of the output device, in samples a second.
    pub fn sample_rate(&self) -> f32 {
        f32::from_bits(self.shared.sample_rate.load(Ordering::Relaxed))
    }
}

/// One played bar in the schedule, used to map the playing position back to the score.
#[derive(Clone, Debug)]
pub struct TimelineBar {
    /// Where the bar starts, in samples.
    pub start: u64,
    /// Which bar of the song it is, from 0.
    pub bar: usize,
    /// Its length in ticks.
    pub ticks: u32,
    /// How many samples a tick lasts in it.
    pub samples_per_tick: f64,
    /// Where each fermata's beat ends and for how many ticks the music waits there.
    pub pauses: Vec<(u32, f64)>,
}

impl TimelineBar {
    /// The sample a tick of the bar falls on, counting the fermata pauses before it.
    pub fn sample_of(&self, tick: u32) -> u64 {
        self.start
            + num::whole::<u64>(
                (f64::from(tick) + paused_before(&self.pauses, tick)) * self.samples_per_tick,
            )
    }

    /// The tick of the bar a sample falls on. While the music waits at a fermata it stays inside the
    /// fermata's beat.
    pub fn tick_at(&self, pos: u64) -> f64 {
        let elapsed = pos.saturating_sub(self.start) as f64 / self.samples_per_tick;
        let mut waited = 0.0;
        for &(end, extra) in &self.pauses {
            let from = f64::from(end) + waited;
            if elapsed < from {
                break;
            }
            if elapsed < from + extra {
                return f64::from(end) - 0.5;
            }
            waited += extra;
        }
        elapsed - waited
    }
}

/// A song turned into notes to play, with where in them each bar falls.
pub struct Schedule {
    /// The notes, in order of start.
    pub events: Vec<NoteEvent>,
    /// The bars in the order they are played, with repeats and jumps.
    pub timeline: Vec<TimelineBar>,
    /// Where the last of them ends, in samples.
    pub end: u64,
    /// Where the first bar starts, in samples: after the count-in, if there is one.
    pub start_offset: u64,
}

/// Where to start, how fast to play and which extras to add when a song is scheduled.
pub struct ScheduleOptions {
    /// The bar to start from, from 0.
    pub from_bar: usize,
    /// Whether the metronome clicks.
    pub metronome: bool,
    /// Whether a bar of clicks comes first.
    pub count_in: bool,
    /// The playing speed, 1 being the song's own.
    pub speed: f32,
    /// Play only these bars, first and last included, once through.
    pub only_bars: Option<(usize, usize)>,
}

fn freq_of(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

/// A short note for hearing what has just been entered on track `ti`.
pub fn note_preview(track: &Track, ti: usize, n: &Note, sr: f32) -> NoteEvent {
    let p = if n.harmonic {
        track.natural_harmonic_sound(n)
    } else {
        track.sound(n)
    } as f32;
    NoteEvent {
        start: 0,
        len: num::whole::<u64>(sr * 0.6),
        freq: freq_of(p),
        bend: 0.0,
        slide: 0.0,
        vibrato: false,
        vel: 0.8 * track.volume.max(0.3),
        pan: track.pan,
        timbre: Timbre::of_track(track),
        muted: n.palm_mute,
        dead: n.dead,
        harmonic: n.harmonic,
        soft_attack: false,
        track: ti,
        string: n.string,
        fret: n.fret,
        bend_shape: 0,
        bend_curve: None,
        whammy: None,
        slide_in: 0.0,
        rings_over: false,
        wide_vibrato: false,
        fade_in: false,
        midi: MidiNote::of(track, p),
        kit: track.kit_of(0),
        sound: 0,
    }
}

/// A note held for `secs` seconds to hear how its bend and the beat's whammy bar sound.
pub fn curve_preview(
    track: &Track,
    ti: usize,
    n: &Note,
    whammy: Option<BendCurve>,
    sr: f32,
    secs: f32,
) -> NoteEvent {
    NoteEvent {
        len: num::whole::<u64>(sr * secs),
        bend: n.bend as f32 / 2.0,
        bend_shape: n.bend_kind,
        bend_curve: n.bend_curve(),
        whammy: whammy.map(|c| WhammyBar::new(c, 0.0, secs)),
        ..note_preview(track, ti, n, sr)
    }
}

/// Turns the song into timed note events.
/// Turns the song into timed note events, for every voice of every track.
pub fn build_schedule(song: &Song, sr: f32, opt: &ScheduleOptions) -> Schedule {
    let mut sch = build_voice_schedule(song, sr, opt);
    let any_solo = song.tracks.iter().any(|t| t.solo);
    for ti in 0..song.tracks.len() {
        let tr = &song.tracks[ti];
        if tr.mute || (any_solo && !tr.solo) {
            continue;
        }
        for v in 1..STORED_VOICES {
            if !tr.bars.iter().any(|b| b.voice_used(v)) {
                continue;
            }
            // Schedule this voice on its own, as if it were voice 1 of a lone track.
            let mut s2 = song.clone();
            s2.swap_in(ti, v);
            for (k, t) in s2.tracks.iter_mut().enumerate() {
                t.mute = k != ti;
                t.solo = false;
            }
            let opt2 = ScheduleOptions {
                from_bar: opt.from_bar,
                metronome: false,
                count_in: opt.count_in,
                speed: opt.speed,
                only_bars: opt.only_bars,
            };
            let extra = build_voice_schedule(&s2, sr, &opt2);
            sch.events.extend(
                extra
                    .events
                    .into_iter()
                    .filter(|e| !matches!(e.timbre, Timbre::ClickHigh | Timbre::ClickLow)),
            );
        }
    }
    sch.events.sort_by_key(|e| e.start);
    end_at_the_next_on_the_string(song, &mut sch.events);
    let channels = crate::midi::playing(&song.tracks);
    for e in &mut sch.events {
        let moves = e.moves();
        if let (Some(m), Some(p)) = (&mut e.midi, channels.get(e.track)) {
            m.channel = p.of(e.string, moves);
        }
    }
    sch
}

/// On a stringed instrument with "Stringed" on, a note (let ring too) lasts no longer than to
/// the next one on its string. `events` are in order of start.
fn end_at_the_next_on_the_string(song: &Song, events: &mut [NoteEvent]) {
    let mut next = std::collections::HashMap::new();
    for e in events.iter_mut().rev() {
        let held = song
            .tracks
            .get(e.track)
            .is_some_and(|t| t.kind() == crate::model::InstrumentType::Stringed && t.stringed);
        // The metronome's clicks are on no string.
        if !held || matches!(e.timbre, Timbre::ClickHigh | Timbre::ClickLow) {
            continue;
        }
        if let Some(start) = next.insert((e.track, e.string), e.start)
            && start > e.start
        {
            e.len = e.len.min(start - e.start);
        }
    }
}

/// Where a beat falls, for the notes on it.
struct BeatAt {
    ti: usize,
    bi: usize,
    bj: usize,
    /// Ticks from the start of the bar, and the beat's length in them.
    tick: u32,
    bt: u32,
    on_tick: f64,
    swing_len: f64,
    /// The gain of a crescendo or decrescendo here.
    hair: f32,
    /// The bar's first sample, and samples per tick in it.
    bar_start: u64,
    spt: f64,
    sr: f32,
}

/// How much longer a fermata holds its note than it is written: 1.3 times (a short one) to 1.9
/// (a long one), 1.6 for a medium one.
fn fermata_factor(beat: &Beat) -> f64 {
    1.3 + f64::from(beat.fermata_len.clamp(0.0, 1.0)) * 0.6
}

/// The pauses a bar's fermatas make: where each beat with one ends, and for how many ticks the
/// music waits there. Fermatas sit on the first track's beats.
fn fermata_pauses(bar: &Bar) -> Vec<(u32, f64)> {
    let mut tick = 0;
    let mut out = vec![];
    for b in &bar.beats {
        tick += b.ticks();
        if b.fermata {
            out.push((tick, f64::from(b.ticks()) * (fermata_factor(b) - 1.0)));
        }
    }
    out
}

/// The ticks the pauses before `tick` have put in.
pub(crate) fn paused_before(pauses: &[(u32, f64)], tick: u32) -> f64 {
    pauses
        .iter()
        .filter(|(end, _)| *end <= tick)
        .map(|(_, extra)| extra)
        .sum()
}

fn build_voice_schedule(song: &Song, sr: f32, opt: &ScheduleOptions) -> Schedule {
    let mut events = vec![];
    let mut timeline = vec![];
    let speed = opt.speed.clamp(0.1, 4.0) as f64;
    let any_solo = song.tracks.iter().any(|t| t.solo);
    let order: Vec<usize> = match opt.only_bars {
        Some((a, b)) => (a..=b.min(song.bar_count().saturating_sub(1))).collect(),
        None => {
            let full = song.play_order();
            // Start from the first occurrence of from_bar.
            let p = full.iter().position(|&b| b == opt.from_bar).unwrap_or(0);
            full[p..].to_vec()
        }
    };
    let tempos = song.tempos();
    let mut t: u64 = 0;
    // Count-in bar.
    if opt.count_in
        && let Some(&b0) = order.first()
    {
        let mb = &song.master[b0];
        let spt = sr as f64 * 60.0 / (tempos.at(b0) as f64 * speed) / QUARTER as f64;
        let beat_ticks = QUARTER * 4 / mb.den.max(1) as u32;
        for i in 0..mb.num as u32 {
            events.push(click(
                t + num::whole::<u64>(i as f64 * beat_ticks as f64 * spt),
                i == 0,
                sr,
            ));
        }
        t += num::whole::<u64>(mb.ticks() as f64 * spt);
    }
    let start_offset = t;
    for &bi in &order {
        let mb = &song.master[bi];
        let spt = sr as f64 * 60.0 / (tempos.at(bi) as f64 * speed) / QUARTER as f64;
        let bar_ticks = mb.ticks();
        let pauses = song
            .tracks
            .first()
            .map(|tr| fermata_pauses(tr.played_bar(bi)))
            .unwrap_or_default();
        let first_of_bar = events.len();
        timeline.push(TimelineBar {
            start: t,
            bar: bi,
            ticks: bar_ticks,
            samples_per_tick: spt,
            pauses: pauses.clone(),
        });
        if opt.metronome {
            let beat_ticks = QUARTER * 4 / mb.den.max(1) as u32;
            for i in 0..mb.num as u32 {
                let at = i * beat_ticks;
                events.push(click(
                    t + num::whole::<u64>((f64::from(at) + paused_before(&pauses, at)) * spt),
                    i == 0,
                    sr,
                ));
            }
        }
        for (ti, track) in song.tracks.iter().enumerate() {
            let audible = !track.mute && (!any_solo || track.solo);
            if !audible {
                continue;
            }
            // A bar repeat sign plays the bar (or two) it stands for.
            let bar = track.played_bar(bi);
            let mut tick: u32 = 0;
            for (bj, beat) in bar.beats.iter().enumerate() {
                let bt = beat.ticks();
                // Swing (triplet feel) for plain eighth notes.
                let (mut on_tick, mut swing_len) =
                    (tick as f64 + paused_before(&pauses, tick), 0.0f64);
                if mb.triplet_feel && beat.dur == Dur::Eighth && beat.tuplet == 0 && !beat.dotted {
                    if tick % QUARTER == QUARTER / 2 {
                        on_tick += 160.0;
                        swing_len = -160.0;
                    } else if tick.is_multiple_of(QUARTER) {
                        swing_len = 160.0;
                    }
                }
                // Crescendo / decrescendo across a run of beats.
                let hair = hairpin_gain(bar, bj);
                let at = BeatAt {
                    ti,
                    bi,
                    bj,
                    tick,
                    bt,
                    on_tick,
                    swing_len,
                    hair,
                    bar_start: t,
                    spt,
                    sr,
                };
                for (k, n) in beat.notes.iter().enumerate() {
                    note_events(song, &at, k, n, &mut events);
                }
                tick += bt;
            }
        }
        crate::sound_changes::apply_to_events(
            song,
            bi,
            t,
            spt,
            &pauses,
            &mut events[first_of_bar..],
        );
        t += num::whole::<u64>((f64::from(bar_ticks) + paused_before(&pauses, bar_ticks)) * spt);
    }
    events.sort_by_key(|e| e.start);
    Schedule {
        events,
        timeline,
        end: t + num::whole::<u64>(sr * 0.5),
        start_offset,
    }
}

fn hairpin_gain(bar: &Bar, bj: usize) -> f32 {
    let mut hair = 1.0f32;
    let beat = &bar.beats[bj];
    if beat.hairpin != Hairpin::None {
        let mut a = bj;
        while a > 0 && bar.beats[a - 1].hairpin == beat.hairpin {
            a -= 1;
        }
        let mut b = bj;
        while b + 1 < bar.beats.len() && bar.beats[b + 1].hairpin == beat.hairpin {
            b += 1;
        }
        let pos = if b > a {
            (bj - a) as f32 / (b - a) as f32
        } else {
            0.5
        };
        hair = if beat.hairpin == Hairpin::Crescendo {
            0.75 + 0.5 * pos
        } else {
            1.25 - 0.5 * pos
        };
    }
    hair
}

fn note_events(song: &Song, at: &BeatAt, k: usize, n: &Note, events: &mut Vec<NoteEvent>) {
    let &BeatAt {
        ti,
        bi,
        bj,
        tick,
        bt,
        on_tick,
        swing_len,
        hair,
        bar_start: t,
        spt,
        sr,
    } = at;
    let track = &song.tracks[ti];
    let beat = &track.played_bar(bi).beats[bj];
    let nstr = beat.notes.len();
    if n.tie {
        return;
    }
    let mut len_ticks = bt as f64 + swing_len;
    // Extend through tied notes in following beats.
    let mut nb = bj + 1;
    let mut cur_bar = bi;
    loop {
        let beats = &song.tracks[ti].bars[cur_bar].beats;
        if nb >= beats.len() {
            if cur_bar + 1 < song.bar_count() {
                cur_bar += 1;
                nb = 0;
                continue;
            }
            break;
        }
        match beats[nb].note_on(n.string) {
            Some(x) if x.tie => {
                len_ticks += beats[nb].ticks() as f64;
                nb += 1;
            }
            _ => break,
        }
    }
    let next = next_note_on_string(song, ti, bi, bj, n.string);
    let mut slide = 0.0;
    if n.slide
        && let Some(nx) = &next
    {
        slide = track.pitch(nx) as f32 - track.pitch(n) as f32;
    }
    if n.slide_out && slide == 0.0 {
        slide = -5.0;
    }
    if n.fx.slide_out_up && slide == 0.0 {
        slide = 5.0;
    }
    let soft = prev_hammer(song, ti, bi, bj, n.string) || n.fx.lh_tap;
    if n.let_ring || track.auto_let_ring {
        len_ticks = len_ticks.max(QUARTER as f64 * 4.0);
    }
    if beat.fermata {
        // The music waits for it (see `fermata_pauses`), so the note rings through the wait.
        len_ticks *= fermata_factor(beat);
    }
    let stroke = if beat.stroke == Stroke::None && track.auto_brush && beat.notes.len() > 2 {
        Stroke::Down
    } else {
        beat.stroke
    };
    // An arpeggio spreads the notes over its duration (480 to the
    // quarter note), starting on the beat or ending on it.
    let arp_total = if beat.fx.arp_len == 0 {
        480.0
    } else {
        beat.fx.arp_len as f64
    } * 2.0
        * spt;
    let arp_step = if nstr > 1 {
        arp_total / (nstr - 1) as f64
    } else {
        0.0
    };
    let arp_shift = -(beat.fx.arp_falls as f64) * arp_total;
    let stroke_off = match beat.fx.arpeggio {
        1 => (nstr - 1 - k.min(nstr - 1)) as f64 * arp_step + arp_shift,
        2 => k as f64 * arp_step + arp_shift,
        _ => {
            (match stroke {
                Stroke::None => 0.0,
                Stroke::Down => (nstr - 1 - k.min(nstr - 1)) as f64,
                Stroke::Up => k as f64,
            }) * sr as f64
                * 0.012
        }
    };
    let mut p = if n.harmonic {
        track.natural_harmonic_sound(n)
    } else {
        track.sound(n)
    } as f32;
    if n.pinch_harmonic {
        p += 19.0;
    } else if n.fx.art_harmonic != 0 {
        // Artificial, tapped and semi harmonics sound above the fretted note: an octave, unless
        // they are touched somewhere else.
        p += f32::from(natural_harmonic_semitones(n.harmonic_frets()));
    }
    let (mix_volume, mix_pan) = track.mix_at(bi, bj);
    let mut vel = beat.dynamic.velocity() as f32 / 100.0 * mix_volume * hair;
    if n.ghost {
        vel *= 0.5;
    }
    if n.accent {
        vel *= 1.3;
    }
    if n.heavy_accent {
        vel *= 1.45;
    }
    if matches!(beat.technique, Technique::Slap | Technique::Pop) {
        vel *= 1.15;
    }
    if tick == 0 && track.accentuation > 0.0 {
        vel *= 1.0 + 0.4 * track.accentuation;
    }
    if soft {
        vel *= 0.8;
    }
    // The note's own playback settings (not on an arpeggio's notes). Grace notes
    // go where their note goes.
    let own = if beat.fx.arpeggio == 0 {
        n.playback
    } else {
        NotePlayback::default()
    };
    if own.db != 0 {
        vel = (vel * own.gain()).min(2.0);
    }
    let start = num::whole::<u64>(
        (t as f64 + (on_tick + own.offset_ticks() as f64) * spt + stroke_off).max(0.0),
    );
    let base = NoteEvent {
        start,
        len: 1,
        freq: freq_of(p),
        bend: n.bend as f32 / 2.0,
        slide,
        vibrato: n.vibrato || n.wide_vibrato,
        vel,
        pan: mix_pan,
        timbre: Timbre::of_track(track),
        muted: n.palm_mute || track.palm_mute >= 0.5,
        dead: n.dead,
        harmonic: n.harmonic || n.pinch_harmonic || n.fx.art_harmonic != 0,
        soft_attack: soft || beat.technique == Technique::Tap || track.playing_style == 2,
        track: ti,
        string: n.string,
        fret: n.fret,
        rings_over: track.rings_over(),
        bend_shape: n.bend_kind,
        bend_curve: n.bend_curve(),
        whammy: beat.fx.whammy_curve().map(|c| {
            WhammyBar::new(
                c,
                0.0,
                num::single((bt as f64 + swing_len) * spt / sr as f64),
            )
        }),
        slide_in: if n.slide_in {
            -4.0
        } else if n.fx.slide_in_above {
            4.0
        } else {
            0.0
        },
        wide_vibrato: n.wide_vibrato,
        fade_in: beat.fade_in || beat.fx.swell,
        midi: MidiNote::of(track, p),
        // Set for a drum track's notes when the bar's sounds are given (`sound_changes`).
        kit: crate::drums::DrumKit::Standard,
        sound: 0,
    };
    // Grace note just before the beat.
    if let Some(g) = n.grace {
        let share = match n.fx.grace_len {
            2 => 6.0,
            3 => 4.0,
            _ => 8.0,
        };
        let gl = num::whole::<u64>(QUARTER as f64 / share * spt);
        let gp = track.sound(&Note {
            fret: g,
            ..n.clone()
        }) as f32;
        events.push(NoteEvent {
            start: start.saturating_sub(gl),
            len: gl.max(1),
            freq: freq_of(gp),
            bend: 0.0,
            // Moving into the note by a slide: glide to its pitch.
            slide: if n.fx.grace_move == 1 { p - gp } else { 0.0 },
            vibrato: false,
            slide_in: 0.0,
            fade_in: false,
            bend_shape: 0,
            bend_curve: None,
            whammy: None,
            fret: g,
            vel: vel * 0.8,
            midi: MidiNote::of(track, gp),
            kit: crate::drums::DrumKit::Standard,
            ..base
        });
    }
    let mut total = num::whole::<u64>(len_ticks * spt);
    if n.staccato {
        total /= 2;
    }
    total = num::whole::<u64>(total as f64 * own.length());
    if beat.tremolo || n.trill > 0 {
        // Repeated notes (tremolo picking) or alternating notes (trill).
        let step_ticks = if n.trill > 0 {
            // Quarter, eighth, sixteenth, thirty-second (the usual) or sixty-fourth notes.
            QUARTER as f64
                / match n.trill_period {
                    5 => 1.0,
                    4 => 2.0,
                    1 => 4.0,
                    3 => 16.0,
                    _ => 8.0,
                }
        } else {
            QUARTER as f64 / 4.0
        };
        let step = num::whole::<u64>(step_ticks * spt).max(1);
        let trill_p = (track.tuning.get(n.string as usize).copied().unwrap_or(40) as i32
            + n.trill as i32
            + track.capo_at(n.string as usize) as i32) as f32;
        let total = total.max(1);
        let mut at = 0u64;
        let mut i = 0;
        while at < total {
            let alt = n.trill > 0 && i % 2 == 1;
            events.push(NoteEvent {
                start: start + at,
                len: step.min(total - at).max(1),
                freq: if alt { freq_of(trill_p) } else { base.freq },
                fret: if alt { n.trill } else { n.fret },
                midi: if alt {
                    MidiNote::of(track, trill_p)
                } else {
                    base.midi
                },
                soft_attack: n.trill > 0 && i > 0,
                whammy: base.whammy.map(|w| WhammyBar {
                    from: at as f32 / sr,
                    ..w
                }),
                vel: if n.trill > 0 && i > 0 {
                    vel * 0.85
                } else {
                    vel
                },
                ..base.clone()
            });
            at += step;
            i += 1;
        }
    } else {
        events.push(NoteEvent {
            len: total.max(1),
            ..base
        });
    }
}

fn click(at: u64, strong: bool, sr: f32) -> NoteEvent {
    NoteEvent {
        start: at,
        len: num::whole::<u64>(sr * 0.03),
        freq: if strong { 1760.0 } else { 1320.0 },
        bend: 0.0,
        slide: 0.0,
        vibrato: false,
        vel: if strong { 0.6 } else { 0.4 },
        pan: 0.0,
        timbre: if strong {
            Timbre::ClickHigh
        } else {
            Timbre::ClickLow
        },
        muted: false,
        dead: false,
        harmonic: false,
        soft_attack: false,
        track: usize::MAX,
        string: 255,
        fret: 0,
        bend_shape: 0,
        bend_curve: None,
        whammy: None,
        slide_in: 0.0,
        rings_over: false,
        wide_vibrato: false,
        fade_in: false,
        midi: None,
        kit: crate::drums::DrumKit::Standard,
        sound: 0,
    }
}

fn next_note_on_string(song: &Song, ti: usize, bi: usize, bj: usize, s: u8) -> Option<Note> {
    let tr = &song.tracks[ti];
    // Look through the rest of this bar and the whole of the next one.
    let mut start = bj + 1;
    for bar in tr.bars.iter().skip(bi).take(2) {
        for beat in bar.beats.iter().skip(start) {
            if let Some(n) = beat.note_on(s) {
                return Some(n.clone());
            }
            if !beat.is_rest() {
                return None;
            }
        }
        start = 0;
    }
    None
}

fn prev_hammer(song: &Song, ti: usize, bi: usize, bj: usize, s: u8) -> bool {
    let tr = &song.tracks[ti];
    let prev = if bj > 0 {
        tr.bars[bi].beats.get(bj - 1)
    } else if bi > 0 {
        tr.bars[bi - 1].beats.last()
    } else {
        None
    };
    prev.and_then(|b| b.note_on(s))
        .map(|n| n.hammer || n.slide || n.fx.legato)
        .unwrap_or(false)
}

/// Renders the whole song with the built-in sound (stereo, interleaved).
pub fn render_song(song: &Song, sr: f32, speed: f32) -> Vec<f32> {
    let opt = ScheduleOptions {
        from_bar: 0,
        metronome: false,
        count_in: false,
        speed,
        only_bars: None,
    };
    let sch = build_schedule(song, sr, &opt);
    let effects = effects_of(&song.tracks);
    let pedals = effects.iter().flatten().flatten().any(|e| e.on);
    // Room for a reverb to die away.
    let end = sch.end + num::whole::<u64>(sr * if pedals { 8.0 } else { 2.0 });
    let mut st = PlayerState::new(sr);
    st.load(Program::new(sch.events, sr), 0);
    st.end = sch.end;
    st.playing = true;
    let eqs: Vec<_> = song.tracks.iter().map(heard_equalizer).collect();
    st.set_mix(Mix::new(&eqs, &[], sr).with_effects(&effects, sr));
    let frames = num::fit::<usize>(end.min(num::whole::<u64>(sr * 60.0 * 30.0)));
    let mut out = vec![0.0f32; frames * 2];
    for chunk in out.chunks_mut(2048) {
        st.render(chunk, 2);
    }
    // Trim the silent tail.
    let last = out.iter().rposition(|x| x.abs() > 1e-4).unwrap_or(0);
    out.truncate(((last / 2) + 1 + num::whole::<usize>(sr * 0.3)) * 2);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pedal reaches the notes of its own sound and no others.
    #[test]
    fn a_reverb_rings_after_the_notes_of_its_own_sound() {
        use adua_model::effects::{Effect, EffectKind};
        let mut song = Song::demo();
        song.tracks.truncate(1);
        let dry = render_song(&song, 8000.0, 1.0);
        let t = &mut song.tracks[0];
        let other = t.add_sound(57);
        let reverb = vec![Effect::new(EffectKind::Reverb)];
        t.sounds[other - 1].effects = reverb.clone();
        // The other sound is never played, so its pedal changes nothing.
        assert_eq!(render_song(&song, 8000.0, 1.0), dry);
        song.tracks[0].effects = reverb;
        let wet = render_song(&song, 8000.0, 1.0);
        assert!(wet.len() > dry.len(), "{} {}", wet.len(), dry.len());
        assert_ne!(wet[..dry.len()], dry[..]);
    }

    /// The mixer's Focus gains and equalizers reach the sound, track by track, while the
    /// metronome stays as it is.
    #[test]
    fn track_gains_and_equalizers_change_only_their_track() {
        let song = Song::demo();
        let sr = 44100.0;
        let energy = |gains: &[f32], eqs: &[Equalizer], metronome: bool| {
            let opt = ScheduleOptions {
                from_bar: 0,
                metronome,
                count_in: false,
                speed: 1.0,
                only_bars: Some((0, 1)),
            };
            let sch = build_schedule(&song, sr, &opt);
            let mut st = PlayerState::new(sr);
            st.load(Program::new(sch.events, sr), 0);
            st.end = sch.end;
            st.playing = true;
            st.master = 0.5;
            st.set_mix(Mix::new(eqs, gains, sr));
            let mut buf = vec![0.0f32; 44100 * 2 * 2];
            for chunk in buf.chunks_mut(1024) {
                st.render(chunk, 2);
            }
            buf.iter().map(|x| x * x).sum::<f32>()
        };
        let n = song.tracks.len();
        let flat = vec![Equalizer::default(); n];
        let all = energy(&vec![1.0; n], &flat, false);
        assert!(all > 1.0);
        // Every track silenced: nothing left.
        assert!(energy(&vec![0.0; n], &flat, false) < all * 1e-6);
        // Only the first track left: quieter than all, but not silent.
        let mut one = vec![0.0; n];
        one[0] = 1.0;
        let first = energy(&one, &flat, false);
        assert!(first > all * 0.05 && first < all * 0.95, "{first} of {all}");
        // The metronome isn't a track: it plays on when every track is silenced.
        assert!(energy(&vec![0.0; n], &flat, true) > 0.01);
        // An equalizer that cuts every band makes its track quieter.
        let mut cut = flat;
        cut[0].on = true;
        cut[0].set_gains_db([-15.0; 5]);
        assert!(energy(&one, &cut, false) < first * 0.3);
    }

    #[test]
    fn demo_song_makes_sound() {
        let song = Song::demo();
        let sr = 44100.0;
        let opt = ScheduleOptions {
            from_bar: 0,
            metronome: true,
            count_in: false,
            speed: 1.0,
            only_bars: None,
        };
        let sch = build_schedule(&song, sr, &opt);
        assert!(!sch.events.is_empty());
        // 16 bars played (4 repeated twice + 8).
        assert_eq!(sch.timeline.len(), 16);
        // A second voice adds its notes.
        let mut s2 = song;
        s2.tracks[0].bars[0].pad_voices();
        s2.tracks[0].bars[0].voices[0] = vec![Beat {
            notes: vec![Note::new(0, 12)],
            ..Beat::rest(Dur::Whole)
        }];
        let sch2 = build_schedule(&s2, sr, &opt);
        assert!(sch2.events.len() > sch.events.len());
        let mut st = PlayerState::new(sr);
        st.load(Program::new(sch.events, sr), 0);
        st.end = sch.end;
        st.playing = true;
        let mut buf = vec![0.0f32; 44100 * 2 * 3];
        for chunk in buf.chunks_mut(1024) {
            st.render(chunk, 2);
        }
        let peak = buf.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(buf.iter().all(|x| x.is_finite()));
        assert!(peak > 0.05, "too quiet: {peak}");
        assert!(peak <= 1.0);
    }

    #[test]
    fn a_natural_harmonic_sounds_above_the_open_string_by_its_fret() {
        let song = Song::demo();
        let track = &song.tracks[0];
        let sounds = |fret: u8, harmonic: bool| {
            let mut n = Note::new(1, fret);
            n.harmonic = harmonic;
            note_preview(track, 0, &n, 44100.0)
                .midi
                .map(|m| m.pitch)
                .unwrap()
        };
        let open = track.pitch(&Note::new(1, 0));
        // Fret 12 is the octave: the very pitch of the fretted note, not an octave above it.
        assert_eq!(sounds(12, true), open + 12);
        assert_eq!(sounds(12, true), sounds(12, false));
        // Fret 7 is an octave and a fifth above the open string, fret 5 two octaves.
        assert_eq!(sounds(7, true), open + 19);
        assert_eq!(sounds(5, true), open + 24);
        // A fret with no node of its own gives the octave, as Guitar Pro does.
        assert_eq!(sounds(11, true), open + 12);
    }

    #[test]
    fn an_artificial_harmonic_sounds_where_it_is_touched() {
        let opt = ScheduleOptions {
            from_bar: 0,
            metronome: false,
            count_in: false,
            speed: 1.0,
            only_bars: Some((0, 1)),
        };
        let pitch = |place: u8| {
            let mut song = Song::demo();
            let mut n = Note::new(0, 5);
            n.fx.art_harmonic = 1;
            n.fx.harmonic_fret = place;
            song.tracks[0].bars[0].pad_voices();
            song.tracks[0].bars[0].voices[0] = vec![Beat {
                notes: vec![n],
                ..Beat::rest(Dur::Whole)
            }];
            let fretted = song.tracks[0].pitch(&Note::new(0, 5));
            let sch = build_schedule(&song, 44100.0, &opt);
            let e = sch
                .events
                .iter()
                .find(|e| e.track == 0 && e.fret == 5)
                .unwrap();
            (e.midi.unwrap().pitch, fretted)
        };
        // Unset is the usual 12 frets above: an octave over the fretted note.
        let (p, fretted) = pitch(0);
        assert_eq!(p, fretted + 12);
        assert_eq!(pitch(7).0, fretted + 19);
        assert_eq!(pitch(5).0, fretted + 24);
    }

    #[test]
    fn slides_upwards_and_from_above_glide_too() {
        let opt = ScheduleOptions {
            from_bar: 0,
            metronome: false,
            count_in: false,
            speed: 1.0,
            only_bars: Some((0, 1)),
        };
        let first = |edit: &dyn Fn(&mut Note)| {
            let mut song = Song::demo();
            let mut n = Note::new(0, 5);
            edit(&mut n);
            song.tracks[0].bars[0].pad_voices();
            song.tracks[0].bars[0].voices[0] = vec![Beat {
                notes: vec![n],
                ..Beat::rest(Dur::Whole)
            }];
            let sch = build_schedule(&song, 44100.0, &opt);
            sch.events
                .iter()
                .find(|e| e.track == 0 && e.fret == 5)
                .map(|e| (e.slide, e.slide_in))
                .unwrap()
        };
        assert_eq!(first(&|_| {}), (0.0, 0.0));
        assert_eq!(first(&|n| n.fx.slide_out_up = true).0, 5.0);
        assert_eq!(first(&|n| n.slide_out = true).0, -5.0);
        assert_eq!(first(&|n| n.fx.slide_in_above = true).1, 4.0);
        assert_eq!(first(&|n| n.slide_in = true).1, -4.0);
    }

    #[test]
    fn a_longer_fermata_holds_the_note_longer() {
        let opt = ScheduleOptions {
            from_bar: 0,
            metronome: false,
            count_in: false,
            speed: 1.0,
            only_bars: Some((0, 1)),
        };
        let held = |fermata: bool, len: f32| {
            let mut song = Song::demo();
            song.tracks[0].bars[0].pad_voices();
            song.tracks[0].bars[0].voices[0] = vec![Beat {
                notes: vec![Note::new(0, 5)],
                fermata,
                fermata_len: len,
                ..Beat::rest(Dur::Quarter)
            }];
            let sch = build_schedule(&song, 44100.0, &opt);
            sch.events
                .iter()
                .find(|e| e.track == 0 && e.fret == 5)
                .map(|e| e.len)
                .unwrap()
        };
        let (plain, short, medium, long) = (
            held(false, 0.5),
            held(true, 0.0),
            held(true, 0.5),
            held(true, 1.0),
        );
        assert!(
            plain < short && short < medium && medium < long,
            "{plain} {short} {medium} {long}"
        );
    }

    #[test]
    fn a_fermata_makes_the_music_wait() {
        let opt = ScheduleOptions {
            from_bar: 0,
            metronome: false,
            count_in: false,
            speed: 1.0,
            only_bars: Some((0, 1)),
        };
        // The start of the note in the second bar, with the first bar's note held or not.
        let second = |fermata: bool, len: f32| {
            let mut song = Song::demo();
            for (bi, fret) in [(0, 5), (1, 7)] {
                song.tracks[0].bars[bi].pad_voices();
                song.tracks[0].bars[bi].voices[0] = vec![Beat {
                    notes: vec![Note::new(0, fret)],
                    fermata: fermata && bi == 0,
                    fermata_len: len,
                    ..Beat::rest(Dur::Whole)
                }];
            }
            let sch = build_schedule(&song, 44100.0, &opt);
            sch.events
                .iter()
                .find(|e| e.track == 0 && e.fret == 7)
                .map(|e| e.start)
                .unwrap()
        };
        let (plain, short, medium, long) = (
            second(false, 0.5),
            second(true, 0.0),
            second(true, 0.5),
            second(true, 1.0),
        );
        assert!(
            plain < short && short < medium && medium < long,
            "{plain} {short} {medium} {long}"
        );
        // A medium one makes a whole note last 1.6 times as long.
        assert!(medium.abs_diff(plain * 16 / 10) < 100, "{plain} {medium}");
    }

    #[test]
    fn the_playing_position_waits_inside_a_fermatas_beat() {
        // A bar of four quarters with a long fermata on the second (a wait of 0.9 of a quarter).
        let bar = TimelineBar {
            start: 1000,
            bar: 0,
            ticks: 1920,
            samples_per_tick: 2.0,
            pauses: vec![(960, 0.9 * 480.0)],
        };
        // Before it the position is as ever; during the wait it stays in the second beat.
        assert!((bar.tick_at(1000 + 2 * 700) - 700.0).abs() < 0.01);
        let waiting = bar.tick_at(1000 + 2 * (960 + 200));
        assert!((480.0..960.0).contains(&waiting), "{waiting}");
        // After it, the third beat starts the wait later, and a tick maps to the same sample.
        let third = bar.sample_of(960);
        assert!((bar.tick_at(third) - 960.0).abs() < 0.01 && third == 1000 + 2 * (960 + 432));
        assert!((bar.tick_at(third + 2 * 100) - 1060.0).abs() < 0.01);
    }

    #[test]
    fn the_whole_demo_song_renders_much_faster_than_it_plays() {
        let song = Song::demo();
        let t0 = std::time::Instant::now();
        let out = render_song(&song, 44100.0, 1.0);
        let took = t0.elapsed().as_secs_f32();
        let secs = out.len() as f32 / 2.0 / 44100.0;
        println!("rendered {secs:.1}s of music in {took:.2}s");
        assert!(out.iter().all(|x| x.is_finite()));
        let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        println!("peak {peak:.3}");
        assert!(peak > 0.1 && peak <= 1.0);
        assert!(took < secs / 3.0, "too slow: {took}s for {secs}s");
    }

    #[test]
    fn loop_wraps_and_keeps_playing() {
        let song = Song::demo();
        let sr = 8000.0;
        let opt = ScheduleOptions {
            from_bar: 0,
            metronome: false,
            count_in: false,
            speed: 1.0,
            only_bars: Some((4, 5)),
        };
        let sch = build_schedule(&song, sr, &opt);
        assert_eq!(
            sch.timeline.iter().map(|t| t.bar).collect::<Vec<_>>(),
            vec![4, 5]
        );
        let t0 = &sch.timeline[0];
        // Loop the second half of bar 5 (ticks 1920..3840).
        let a = t0.start + num::whole::<u64>(1920.0 * t0.samples_per_tick);
        let b = t0.start + num::whole::<u64>(3840.0 * t0.samples_per_tick);
        let mut st = PlayerState::new(sr);
        st.load(Program::new(sch.events, sr), a);
        st.end = sch.end;
        st.playing = true;
        st.loop_range = Some((a, b));
        let mut buf = vec![0.0f32; (num::fit::<usize>(b - a) * 3) * 2];
        st.render(&mut buf, 2);
        assert!(st.playing);
        assert!(
            st.pos >= a && st.pos < b,
            "position {} should stay inside {a}..{b}",
            st.pos
        );
    }

    #[test]
    fn midi_and_text_export() {
        let song = Song::demo();
        let m = adua_formats::fileio::export_midi(&song);
        assert_eq!(&m[0..4], b"MThd");
        let t = adua_formats::fileio::export_ascii(&song, 0);
        assert!(t.contains("Morning Walk"));
        let j = serde_json::to_string(&song).unwrap();
        let mut back: Song = serde_json::from_str(&j).unwrap();
        back.normalize();
        assert_eq!(back, song);
    }
}

#[cfg(test)]
mod midi_schedule_tests {
    use super::*;

    fn opts() -> ScheduleOptions {
        ScheduleOptions {
            from_bar: 0,
            metronome: false,
            count_in: false,
            speed: 1.0,
            only_bars: None,
        }
    }

    fn song_with(tracks: Vec<Track>, fret: u8) -> Song {
        let mut s = Song::new_blank();
        s.tracks = tracks;
        for t in &mut s.tracks {
            let mut b = Beat::rest(Dur::Quarter);
            b.notes = vec![Note::new(0, fret)];
            t.bars = vec![Bar::new(vec![b; 4])];
        }
        s.master = vec![MasterBar::default()];
        s
    }

    #[test]
    fn events_carry_midi_pitch_channel_and_program() {
        let guitar = Track::of_instrument(Instrument::CleanGuitar, "Guitar");
        let strings = guitar.tuning.clone();
        let drums = Track::of_instrument(Instrument::Drums, "Drums");
        let bass = Track::of_instrument(Instrument::Bass, "Bass");
        let s = song_with(vec![guitar, drums, bass], 5);
        let ev = build_schedule(&s, 44100.0, &opts()).events;
        let of = |t: usize| {
            ev.iter()
                .find(|e| e.track == t)
                .and_then(|e| e.midi)
                .unwrap()
        };
        // The guitar's first string at fret 5.
        assert_eq!(of(0).pitch, strings[0] + 5);
        assert_eq!(of(0).channel, 0);
        assert_eq!(of(0).program, Instrument::CleanGuitar.midi_program());
        // Drums: the fret is the General MIDI drum note, on channel 10.
        assert_eq!(of(1).pitch, 5);
        assert_eq!(of(1).channel, 9);
        // The guitar has channels 1 and 2, so the bass starts on 3.
        assert_eq!(of(2).channel, 2);
        assert!(
            ev.iter().all(|e| e.midi.is_some()),
            "every note has a MIDI form"
        );
    }

    #[test]
    fn stringed_ends_a_ringing_note_at_the_next_on_its_string() {
        // Two let-ring eighth notes on one string, then one on another.
        let mut t = Track::of_instrument(Instrument::SteelGuitar, "G");
        let note = |string: u8, fret: u8| {
            let mut n = Note::new(string, fret);
            n.let_ring = true;
            Beat {
                notes: vec![n],
                ..Beat::rest(Dur::Eighth)
            }
        };
        t.bars = vec![Bar::new(vec![note(0, 1), note(0, 3), note(1, 1)])];
        let mut s = Song::new_blank();
        s.master = vec![MasterBar::default()];
        s.tracks = vec![t];
        let lengths = |s: &Song| {
            let ev = build_schedule(s, 44100.0, &opts()).events;
            (
                ev[1].start - ev[0].start,
                ev[0].len,
                ev[1].len,
                ev[0].rings_over,
            )
        };
        let (apart, first, second, over) = lengths(&s);
        assert!(
            !over && first == apart && second > apart,
            "{apart} {first} {second}"
        );
        s.tracks[0].stringed = false;
        let (apart, first, _, over) = lengths(&s);
        assert!(over && first > apart * 4, "{apart} {first}");
    }

    #[test]
    fn the_metronome_click_is_not_midi() {
        let s = song_with(vec![Track::of_instrument(Instrument::CleanGuitar, "G")], 0);
        let mut o = opts();
        o.metronome = true;
        let ev = build_schedule(&s, 44100.0, &o).events;
        assert!(ev.iter().any(|e| e.midi.is_none()));
        assert!(ev.iter().any(|e| e.midi.is_some()));
    }
}

#[cfg(test)]
mod note_playback_tests {
    use super::*;

    #[test]
    fn a_notes_own_settings_move_stretch_and_soften_it() {
        let mut song = Song::new_blank();
        let beat = Beat {
            notes: vec![Note::new(0, 3)],
            ..Beat::rest(Dur::Quarter)
        };
        song.master.truncate(1);
        for t in &mut song.tracks {
            t.bars = vec![Bar::new(vec![beat.clone(), beat.clone()])];
        }
        let options = ScheduleOptions {
            from_bar: 0,
            metronome: false,
            count_in: false,
            speed: 1.0,
            only_bars: None,
        };
        let events = |song: &Song| build_schedule(song, 48000.0, &options).events;
        let plain = events(&song);
        song.tracks[0].bars[0].beats[1].notes[0].playback = NotePlayback {
            percent: 50,
            offset: 480,
            db: -6,
        };
        let changed = events(&song);
        assert_eq!(
            (changed[0].start, changed[0].len),
            (plain[0].start, plain[0].len),
            "the other note as before"
        );
        // A quarter note later, half as long, about half as loud.
        let quarter = plain[1].start - plain[0].start;
        assert!((changed[1].start as i64 - (plain[1].start + quarter) as i64).abs() <= 1);
        assert!((changed[1].len as i64 - (plain[1].len / 2) as i64).abs() <= 1);
        assert!((changed[1].vel / plain[1].vel - 0.501).abs() < 0.01);
        // MIDI export says the same.
        let midi = adua_formats::fileio::export_midi(&song);
        let soft = num::whole::<u8>((plain_velocity() as f32 * 0.501).round());
        assert!(
            midi.windows(3).any(|w| w[0] == 0x90 && w[2] == soft),
            "{soft}"
        );
    }

    fn plain_velocity() -> u8 {
        Beat::rest(Dur::Quarter).dynamic.velocity().min(127)
    }
}

#[cfg(test)]
mod silence_tests {
    use super::*;

    #[test]
    fn tests_never_open_a_sound_device_or_a_microphone() {
        let audio = Audio::with_output(None, None);
        assert!(audio._stream.is_none(), "no output stream");
        assert!(
            audio.error.is_none(),
            "and the app carries on as if there were one"
        );
        assert!(crate::tuner::Tuner::start(None).is_err(), "no microphone");
    }
}

#[cfg(test)]
mod simile_tests {
    use super::*;
    use crate::model::{Bar, Beat, Dur, Instrument, MasterBar, Note, Song, Track};

    #[test]
    fn a_long_run_of_bar_repeats_plays_and_exports_the_notes() {
        let mut song = Song::new_blank();
        let mut drums = Track::of_instrument(Instrument::Drums, "Drums");
        let first = Bar::new(vec![Beat {
            notes: vec![Note::new(0, 36)],
            ..Beat::rest(Dur::Whole)
        }]);
        let mut again = Bar::new(vec![Beat::rest(Dur::Whole)]);
        again.simile = Simile::One;
        drums.bars = std::iter::once(first)
            .chain(std::iter::repeat_n(again, 39))
            .collect();
        song.master = vec![MasterBar::default(); 40];
        song.tracks = vec![drums];
        let kicks = adua_formats::fileio::export_midi(&song)
            .windows(2)
            .filter(|w| w == &[0x99, 36])
            .count();
        assert_eq!(kicks, 40, "MIDI");
        let sound = build_schedule(
            &song,
            8000.0,
            &ScheduleOptions {
                from_bar: 0,
                metronome: false,
                count_in: false,
                speed: 1.0,
                only_bars: None,
            },
        );
        assert_eq!(sound.events.len(), 40, "playback");
    }
}

#[cfg(test)]
mod feed_tests {
    use super::*;

    fn demo_events(sr: f32) -> (Vec<NoteEvent>, u64) {
        let options = ScheduleOptions {
            from_bar: 0,
            metronome: false,
            count_in: false,
            speed: 1.0,
            only_bars: Some((0, 1)),
        };
        let sch = build_schedule(&Song::demo(), sr, &options);
        (sch.events, sch.end)
    }

    fn plain(events: Vec<NoteEvent>, pos: u64, end: u64, midi: MidiLink) -> Playback {
        Playback {
            events,
            pos,
            end,
            loop_range: None,
            master: 0.9,
            midi,
            scheduled_at: vec![],
            levels: vec![],
        }
    }

    /// The loudest sample in each ear over the next stretch.
    fn ears(feed: &mut Feed) -> (f32, f32) {
        let mut buf = vec![0.0f32; 4096];
        feed.fill(&mut buf, 2);
        buf.chunks(2).fold((0.0, 0.0), |(l, r), s| {
            (f32::max(l, s[0].abs()), f32::max(r, s[1].abs()))
        })
    }

    /// Volume, pan, mute and solo moved while the song plays are heard without starting again.
    #[test]
    fn the_mixer_moves_a_song_that_is_playing() {
        let mut song = Song::demo();
        song.tracks.truncate(1);
        song.tracks[0].mute = true;
        let (live, scheduled_at) = for_live_play(&song);
        let options = ScheduleOptions {
            from_bar: 0,
            metronome: false,
            count_in: false,
            speed: 1.0,
            only_bars: None,
        };
        let sch = build_schedule(&live, 44100.0, &options);
        let (audio, mut feed) = Audio::unconnected();
        audio.play(Playback {
            scheduled_at,
            levels: levels(&song.tracks),
            ..plain(sch.events, 0, sch.end, MidiLink::default())
        });
        assert_eq!(ears(&mut feed), (0.0, 0.0), "muted from the start");
        assert!(
            audio.sounding().is_empty(),
            "nothing on the fretboard either"
        );
        let set = |song: &Song, feed: &mut Feed| {
            audio.set_levels(levels(&song.tracks));
            ears(feed); // The glide.
            ears(feed)
        };
        song.tracks[0].mute = false;
        let (l, r) = set(&song, &mut feed);
        assert!(l > 0.01 && r > 0.01, "{l} {r}");
        song.tracks[0].pan = -1.0;
        let (l, r) = set(&song, &mut feed);
        assert!(l > 0.01 && r < 0.001, "{l} {r}");
        song.tracks[0].volume = 0.0;
        let (l, r) = set(&song, &mut feed);
        assert!(l < 0.001 && r < 0.001, "{l} {r}");
    }

    #[test]
    fn solo_and_mute_decide_the_levels() {
        let mut song = Song::demo();
        let volumes = |s: &Song| {
            levels(&s.tracks)
                .iter()
                .map(|l| l.volume > 0.0)
                .collect::<Vec<_>>()
        };
        song.tracks[1].solo = true;
        assert_eq!(volumes(&song)[..2], [false, true]);
        song.tracks[1].mute = true;
        assert_eq!(volumes(&song)[..2], [false, false], "mute wins over solo");
    }

    /// The window's commands reach the player, and its reports come back.
    #[test]
    fn the_window_and_the_player_talk_without_a_device() {
        let (audio, mut feed) = Audio::unconnected();
        let mut buf = vec![0.0f32; 4096];
        let (events, end) = demo_events(44100.0);
        audio.play(plain(events.clone(), 0, end, MidiLink::default()));
        assert_eq!(audio.status(), (0, true), "before the player has seen it");
        feed.fill(&mut buf, 2);
        assert_eq!(audio.status(), (2048, true));
        assert!(buf.iter().any(|x| x.abs() > 0.01));
        assert!(!audio.sounding().is_empty());
        audio.stop();
        feed.fill(&mut buf, 2);
        assert!(!audio.status().1);
        // A new start is not mistaken for the report of the stop before it.
        audio.play(plain(events, 100, end, MidiLink::default()));
        assert_eq!(audio.status(), (100, true));
        feed.fill(&mut buf, 2);
        assert_eq!(audio.status(), (2148, true));
    }

    /// With a MIDI device playing the song, notes played by themselves are still heard, and
    /// turning the device off brings the song's sound back without starting it again.
    #[test]
    fn a_midi_output_mutes_only_the_song_and_only_while_chosen() {
        let (audio, mut feed) = Audio::unconnected();
        let mut buf = vec![0.0f32; 4096];
        let loud = |buf: &[f32]| buf.iter().any(|x| x.abs() > 0.01);
        let (events, end) = demo_events(44100.0);
        let muting = MidiLink {
            tx: None,
            mute_builtin: true,
        };
        audio.play(plain(events, 0, end, muting));
        feed.fill(&mut buf, 2);
        assert!(!loud(&buf), "the device plays the song");
        audio.set_midi(MidiLink::default());
        feed.fill(&mut buf, 2);
        assert!(loud(&buf), "the song again");
        audio.stop();
        audio.set_midi(MidiLink {
            tx: None,
            mute_builtin: true,
        });
        for _ in 0..100 {
            feed.fill(&mut buf, 2);
        }
        let track = Track::of_instrument(Instrument::SteelGuitar, "G");
        audio.preview(vec![note_preview(&track, 0, &Note::new(0, 3), 44100.0)]);
        feed.fill(&mut buf, 2);
        assert!(loud(&buf), "a chord in Chords & Scales");
    }

    #[test]
    fn a_preview_sounds_while_stopped_and_old_data_comes_back_to_be_freed() {
        let (audio, mut feed) = Audio::unconnected();
        let mut buf = vec![0.0f32; 4096];
        let track = Track::of_instrument(Instrument::SteelGuitar, "G");
        audio.preview(vec![note_preview(&track, 0, &Note::new(0, 3), 44100.0)]);
        audio.set_track_mix(&[Equalizer::default()], &[0.5], &[]);
        feed.fill(&mut buf, 2);
        assert!(buf.iter().any(|x| x.abs() > 0.01));
        assert_eq!(audio.sounding(), vec![(0, 0, 3)]);
        assert_eq!(
            audio.used.try_iter().count(),
            2,
            "the preview's list and the old mix"
        );
    }
}

/// The whammy bar heard, not just worked out: the sound is rendered and its pitch measured.
#[cfg(test)]
mod whammy_heard_tests {
    use super::*;

    const SR: f32 = 44100.0;
    /// A whole note on an open high string at fret 5 (A, 440 Hz) with a dive of eight semitones
    /// (-400) laid over the beat.
    const DIVE: [(u8, i16); 2] = [(0, 0), (60, -400)];

    /// The pitch of `left[from..from + 4096]` in semitones from 440 Hz: the shortest lag whose
    /// autocorrelation is nearly the best one, between 150 and 700 Hz.
    fn semitones(left: &[f32], from: usize) -> f32 {
        let w = &left[from..from + 4096];
        let r = |lag: usize| -> f32 {
            let (mut sum, mut a, mut b) = (0.0f32, 0.0f32, 0.0f32);
            for i in 0..w.len() - lag {
                sum += w[i] * w[i + lag];
                a += w[i] * w[i];
                b += w[i + lag] * w[i + lag];
            }
            sum / (a * b).sqrt().max(1e-9)
        };
        let lags =
            (num::whole::<usize>(SR / 700.0)..num::whole::<usize>(SR / 150.0)).collect::<Vec<_>>();
        let scores: Vec<f32> = lags.iter().map(|&l| r(l)).collect();
        let best = scores.iter().copied().fold(f32::MIN, f32::max);
        let i = scores.iter().position(|&x| x >= best * 0.93).unwrap();
        // Refine around the peak with a parabola.
        let (y0, y1, y2) = (
            scores[i.saturating_sub(1)],
            scores[i],
            scores[(i + 1).min(scores.len() - 1)],
        );
        let off = if (y0 - 2.0 * y1 + y2).abs() > 1e-9 {
            0.5 * (y0 - y2) / (y0 - 2.0 * y1 + y2)
        } else {
            0.0
        };
        let lag = lags[i] as f32 + off;
        12.0 * (SR / lag / 440.0).log2()
    }

    fn left(out: &[f32]) -> Vec<f32> {
        out.chunks(2).map(|c| c[0]).collect()
    }

    /// A one-beat song on a clean guitar, the note changed by `tweak`.
    fn render(tweak: impl FnOnce(&mut Beat)) -> (Vec<f32>, u64) {
        let mut song = Song::new_blank();
        let mut beat = Beat::rest(Dur::Whole);
        beat.notes = vec![Note::new(0, 5)];
        beat.fx.set_whammy_points(&DIVE);
        tweak(&mut beat);
        let mut t = Track::of_instrument(Instrument::CleanGuitar, "Guitar");
        t.bars = vec![Bar::new(vec![beat])];
        song.tracks = vec![t];
        song.master = vec![MasterBar::default()];
        let opt = ScheduleOptions {
            from_bar: 0,
            metronome: false,
            count_in: false,
            speed: 1.0,
            only_bars: None,
        };
        // The beat's length, whether the note is one event or many repeats.
        let events = build_schedule(&song, SR, &opt).events;
        let beat_len = events.iter().map(|e| e.start + e.len).max().unwrap_or(0) - events[0].start;
        (left(&render_song(&song, SR, 1.0)), beat_len)
    }

    /// Where the pitch should be `secs` into a beat of `beat` samples: down eight semitones by its end.
    fn expect(secs: f32, beat: u64) -> f32 {
        -8.0 * secs / (beat as f32 / SR)
    }

    #[test]
    fn a_dive_falls_evenly_over_the_beat() {
        let (out, beat) = render(|_| {});
        for at in [0.1f32, 0.4, 0.7] {
            let from = num::whole::<usize>(at * beat as f32);
            let centre = (from as f32 + 2048.0) / SR;
            let got = semitones(&out, from);
            let want = expect(centre, beat);
            assert!(
                (got - want).abs() < 0.7,
                "at {at}: heard {got}, wanted {want}"
            );
        }
    }

    #[test]
    fn a_short_note_stops_partway_down_the_beats_curve() {
        // Staccato halves the note: it ends half way along the beat, so only half the dive is heard.
        let (out, beat) = render(|b| b.notes[0].staccato = true);
        let from = num::whole::<usize>(0.18 * beat as f32);
        let centre = (from as f32 + 2048.0) / SR;
        let got = semitones(&out, from);
        let want = expect(centre, beat * 2);
        assert!((got - want).abs() < 0.7, "heard {got}, wanted {want}");
    }

    #[test]
    fn tremolo_picked_repeats_carry_on_down_the_curve() {
        // Every repeat used to start the dive again. Late in the beat they sit well down.
        let (out, beat) = render(|b| b.tremolo = true);
        let from = num::whole::<usize>(0.75 * beat as f32) + 800;
        let centre = (from as f32 + 2048.0) / SR;
        let got = semitones(&out, from);
        let want = expect(centre, beat);
        assert!((got - want).abs() < 0.8, "heard {got}, wanted {want}");
    }

    #[test]
    fn the_hear_it_note_follows_the_curve_in_the_window() {
        let track = Track::of_instrument(Instrument::CleanGuitar, "Guitar");
        let secs = 1.5;
        let ev = curve_preview(&track, 0, &Note::new(0, 5), BendCurve::of(&DIVE), SR, secs);
        let mut st = PlayerState::new(SR);
        st.load(Program::new(vec![ev.clone()], SR), 0);
        st.end = ev.len;
        st.playing = true;
        let mut buf = vec![0.0f32; num::fit::<usize>(ev.len) * 2];
        for chunk in buf.chunks_mut(2048) {
            st.render(chunk, 2);
        }
        let out = left(&buf);
        for at in [0.1f32, 0.5, 0.8] {
            let from = num::whole::<usize>(at * ev.len as f32);
            let want = -8.0 * (from as f32 + 2048.0) / SR / secs;
            let got = semitones(&out, from);
            assert!(
                (got - want).abs() < 0.7,
                "at {at}: heard {got}, wanted {want}"
            );
        }
        // A bend is heard too: up a whole tone and held.
        let mut bent = Note::new(0, 5);
        bent.set_bend_points(&[(0, 0), (6, 100), (60, 100)]);
        assert!(
            curve_preview(&track, 0, &bent, None, SR, secs)
                .bend_curve
                .is_some()
        );
    }
}
