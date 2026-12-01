//! MIDI devices: listing the ports, keeping the chosen output and input open, and playing
//! notes to the output. See `docs/midi-design.md`.
//!
//! The output belongs to a thread of its own. The audio thread (which must never wait) and the
//! screen only drop `MidiCmd`s into a bounded channel; the MIDI thread sends them when due.

use crate::model::{InstrumentType, MidiSetup, Patch, Track};
use midir::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
#[cfg(test)]
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

const CLIENT: &str = "Adua";

/// The channel (0-based) that carries drums.
pub const DRUM_CHANNEL: u8 = 9;

/// How many ports a track can be set to.
pub const PORTS: usize = 4;

/// The first of the channels "Force 11-16" uses (channel 11), one for each string from the
/// highest.
const STRING_CHANNEL: u8 = 10;

fn is_drums(t: &Track) -> bool {
    t.kind() == InstrumentType::Drums
}

/// Each track's MIDI settings: its own, or for a track without them the next two channels free
/// (drums take channel 10), going on to the next port when one is full.
pub fn connections(tracks: &[Track]) -> Vec<MidiSetup> {
    let mut taken = [[false; 16]; PORTS];
    let per_string = tracks.iter().any(|t| t.midi.is_some_and(|m| m.per_string));
    for port in &mut taken {
        port[DRUM_CHANNEL as usize] = true;
        if per_string {
            port[STRING_CHANNEL as usize..].fill(true);
        }
    }
    for m in tracks.iter().filter(|t| !is_drums(t)).filter_map(|t| t.midi).filter(|m| !m.per_string) {
        let port = &mut taken[(m.port as usize).min(PORTS - 1)];
        port[(m.channel & 15) as usize] = true;
        port[(m.effects & 15) as usize] = true;
    }
    tracks
        .iter()
        .enumerate()
        .map(|(ti, t)| match t.midi {
            Some(m) => m,
            None if is_drums(t) => MidiSetup { port: 0, channel: DRUM_CHANNEL, effects: DRUM_CHANNEL, per_string: false },
            None => {
                let free = |port: &[bool; 16]| (0..16u8).filter(|&c| !port[c as usize]).collect::<Vec<_>>();
                // A port with two channels left, else one with one.
                let found = [2, 1].iter().find_map(|&want| (0..PORTS).find(|&p| free(&taken[p]).len() >= want));
                let (port, channel, effects) = match found {
                    Some(p) => {
                        let f = free(&taken[p]);
                        (p, f[0], *f.get(1).unwrap_or(&f[0]))
                    }
                    // Everything is taken: share.
                    None => {
                        let c = (ti % 9) as u8;
                        (0, c, c)
                    }
                };
                taken[port][channel as usize] = true;
                taken[port][effects as usize] = true;
                MidiSetup { port: port as u8, channel, effects, per_string: false }
            }
        })
        .collect()
}

/// The channels a track sounds on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Playing {
    pub channel: u8,
    pub effects: u8,
    pub per_string: bool,
}

impl Playing {
    /// The channel of a note on a string; `moves` when its pitch does (bend, slide, vibrato).
    pub fn of(&self, string: u8, moves: bool) -> u8 {
        if self.per_string {
            STRING_CHANNEL + string.min(15 - STRING_CHANNEL)
        } else if moves {
            self.effects
        } else {
            self.channel
        }
    }

    /// Every channel the track uses, each once.
    pub fn all(&self, strings: usize) -> Vec<u8> {
        if self.per_string {
            return (0..strings.min(6) as u8).map(|s| self.of(s, false)).collect();
        }
        let mut all = vec![self.channel, self.effects];
        all.dedup();
        all
    }
}

/// The channels each track plays on. Every port goes to the one output, so channels set on two
/// ports are moved apart, giving up the second channels if there aren't enough.
pub fn playing(tracks: &[Track]) -> Vec<Playing> {
    let set = connections(tracks);
    let melodic = || tracks.iter().zip(&set).filter(|(t, m)| !is_drums(t) && !m.per_string).map(|(_, m)| *m);
    let mut keys: Vec<(u8, u8)> = melodic().flat_map(|m| [(m.port, m.channel), (m.port, m.effects)]).collect();
    keys.sort_unstable();
    keys.dedup();
    let one_each = keys.len() > 15;
    if one_each {
        keys = melodic().map(|m| (m.port, m.channel)).collect();
        keys.sort_unstable();
        keys.dedup();
    }
    let mut used = [false; 16];
    used[DRUM_CHANNEL as usize] = true;
    let mut to = std::collections::HashMap::new();
    // Channels keep their own numbers where they can, the first port's first.
    for &(port, c) in &keys {
        if !used[(c & 15) as usize] {
            used[(c & 15) as usize] = true;
            to.insert((port, c), c & 15);
        }
    }
    if set.iter().any(|m| m.per_string) {
        used[STRING_CHANNEL as usize..].fill(true);
    }
    for &key in &keys {
        to.entry(key).or_insert_with(|| {
            let c = (0..16u8).find(|&c| !used[c as usize]).unwrap_or(key.1 & 15);
            used[c as usize] = true;
            c
        });
    }
    tracks
        .iter()
        .zip(&set)
        .map(|(t, m)| {
            if is_drums(t) {
                return Playing { channel: DRUM_CHANNEL, effects: DRUM_CHANNEL, per_string: false };
            }
            let at = |c: u8| *to.get(&(m.port, c)).unwrap_or(&(c & 15));
            let effects = if one_each { m.channel } else { m.effects };
            Playing { channel: at(m.channel), effects: at(effects), per_string: m.per_string }
        })
        .collect()
}

/// What chooses a sound on a channel: the bank (controllers 0 and 32), then the program.
pub fn sound_messages(ch: u8, patch: &Patch) -> [Vec<u8>; 3] {
    [vec![0xB0 | ch, 0, patch.msb & 127], vec![0xB0 | ch, 32, patch.lsb & 127], vec![0xC0 | ch, patch.program & 127]]
}

/// The names of the MIDI output ports connected now.
pub fn output_port_names() -> Vec<String> {
    match MidiOutput::new(CLIENT) {
        Ok(m) => m.ports().iter().filter_map(|p| m.port_name(p).ok()).collect(),
        Err(_) => vec![],
    }
}

/// The names of the MIDI input ports connected now.
pub fn input_port_names() -> Vec<String> {
    match MidiInput::new(CLIENT) {
        Ok(m) => m.ports().iter().filter_map(|p| m.port_name(p).ok()).collect(),
        Err(_) => vec![],
    }
}

/// The pitch of a Note On message (any channel, velocity above 0), if that is what this is.
/// A Note On with velocity 0 is a Note Off and gives nothing.
pub fn note_on_pitch(bytes: &[u8]) -> Option<u8> {
    match bytes {
        [s, pitch, vel, ..] if s & 0xF0 == 0x90 && *vel > 0 && *pitch < 128 => Some(*pitch),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum ControlKind {
    Controller,
    Program,
    Note,
}

/// Something on a MIDI device that can be given a job, such as a footswitch, pad or button:
/// what it sends, on which channel (0 to 15), and its controller, program or note number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub struct Control {
    pub kind: ControlKind,
    pub channel: u8,
    pub number: u8,
}

impl Control {
    pub fn label(self) -> String {
        let kind = match self.kind {
            ControlKind::Controller => "Controller",
            ControlKind::Program => "Program",
            ControlKind::Note => "Note",
        };
        format!("{kind} {}, channel {}", self.number, self.channel + 1)
    }

    /// Whether Learn takes it. Bank selects come before a program change and aren't the
    /// switch itself, and the controllers from 120 up are orders to the instrument.
    pub fn can_be_learned(self) -> bool {
        self.kind != ControlKind::Controller || !matches!(self.number, 0 | 32 | 120..)
    }

    /// Whether a message of this control with `value`, after one with `last`, is a press.
    /// A controller is pressed when it reaches the upper half, so letting go of a switch (0)
    /// is nothing and a pedal moved through its range counts once; the same high value again
    /// is a switch that sends nothing on letting go. With `every`, for a switch that sends on
    /// and off by turns, each message is a press.
    pub fn is_press(self, value: u8, last: Option<u8>, every: bool) -> bool {
        self.kind != ControlKind::Controller || every || (value >= 64 && last.is_none_or(|l| l < 64 || l == value))
    }
}

/// A message from the input that a control sends: which one, its value and when it arrived.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Heard {
    pub control: Control,
    pub value: u8,
    pub at: Instant,
}

/// The control a message comes from and its value (a note's is its velocity). None for
/// everything else, including a note being let go.
pub fn control_message(bytes: &[u8]) -> Option<(Control, u8)> {
    let &status = bytes.first()?;
    let (kind, number, value) = match (status & 0xF0, bytes) {
        (0x90, _) => (ControlKind::Note, note_on_pitch(bytes)?, bytes[2]),
        (0xB0, &[_, number, value, ..]) => (ControlKind::Controller, number, value),
        (0xC0, &[_, number, ..]) => (ControlKind::Program, number, 127),
        _ => return None,
    };
    (number < 128 && value < 128).then_some((Control { kind, channel: status & 15, number }, value))
}

/// The string and fret that play `pitch` on a track, or None when the track can't play it.
/// `prefer` is the string the cursor is on, tried first; otherwise the lowest fret wins.
/// `used` are the strings already carrying a note in the beat, which are avoided when
/// another will do. Instruments without strings keep their notes on virtual strings that
/// start at pitch 0, so the fret is the pitch and the string is any free one.
pub fn string_and_fret(track: &Track, pitch: u8, prefer: usize, used: &[u8]) -> Option<(usize, u8)> {
    let n = track.strings();
    if n == 0 {
        return None;
    }
    if !track.has_strings() {
        let free = (0..n).find(|s| !used.contains(&(*s as u8))).unwrap_or(0);
        return Some((free, pitch));
    }
    let fret_on = |s: usize| -> Option<u8> {
        let base = track.tuning[s] as i32 + track.capo_at(s) as i32;
        let f = pitch as i32 - base;
        (0..=track.frets as i32).contains(&f).then_some(f as u8)
    };
    // The cursor's string, unless another note of the beat already sits on it.
    if prefer < n
        && !used.contains(&(prefer as u8))
        && let Some(f) = fret_on(prefer)
    {
        return Some((prefer, f));
    }
    let best = (0..n)
        .filter(|s| !used.contains(&(*s as u8)))
        .filter_map(|s| fret_on(s).map(|f| (f, s)))
        .min();
    best.map(|(f, s)| (s, f))
}

/// Notes pressed within this long of the first one belong to the same chord.
pub const CHORD_WINDOW: Duration = Duration::from_millis(60);

/// The next chord from the notes played, once its window has closed: the first note and every
/// note within `window` of it, lowest first and without repeats. None while the window is still
/// open (more notes may come) or when nothing was played.
pub fn take_ready_chord(pending: &mut Vec<(u8, Instant)>, now: Instant, window: Duration) -> Option<Vec<u8>> {
    let first = pending.first()?.1;
    if now.saturating_duration_since(first) < window {
        return None;
    }
    let n = pending.iter().take_while(|p| p.1.saturating_duration_since(first) < window).count();
    let mut pitches: Vec<u8> = pending.drain(..n).map(|p| p.0).collect();
    pitches.sort_unstable();
    pitches.dedup();
    Some(pitches)
}

/// What the MIDI thread is asked to do.
#[derive(Debug)]
pub enum MidiCmd {
    /// Play a note: it starts `delay` seconds from now and stops `dur` seconds after that.
    /// `bend` is a pitch curve as (seconds from the start, semitones) points joined by straight
    /// lines, held after the last point; it is empty for a note that doesn't bend.
    /// `sound` is the bank (MSB, LSB) and program the note needs on a track that changes
    /// sound, sent first if the channel has another.
    Note { ch: u8, pitch: u8, vel: u8, delay: f32, dur: f32, bend: Vec<(f32, f32)>, sound: Option<(u8, u8, u8)> },
    /// Send these bytes at once (program, volume and pan setup).
    Raw(Vec<u8>),
    /// Silence everything (playback stopped, paused or looped back).
    AllOff,
    /// Close the connection and end the thread.
    Quit,
}

/// The pitch wheel range the channels are set to (semitones each way).
pub const BEND_RANGE: f32 = 12.0;

/// The pitch bend message value for a bend in semitones (8192 is no bend).
pub fn bend_value(semis: f32) -> u16 {
    (8192.0 + semis / BEND_RANGE * 8192.0).round().clamp(0.0, 16383.0) as u16
}

/// A bend as the built-in sound plays it: (seconds, semitones) points, for the shapes
/// 0 bend up, 1 bend and release, 2 pre-bend, 3 pre-bend and release.
pub fn bend_curve(semis: f32, shape: u8, len_secs: f32) -> Vec<(f32, f32)> {
    if semis == 0.0 {
        return vec![];
    }
    let half = (len_secs * 0.5).max(0.05);
    match shape {
        1 => vec![(0.0, 0.0), (half, semis), (half * 2.0, 0.0)],
        2 => vec![(0.0, semis)],
        3 => vec![(0.0, semis), (half, 0.0)],
        _ => vec![(0.0, 0.0), (half, semis)],
    }
}

/// A note's whole pitch movement as the built-in sound plays it: the bend, a slide into the
/// note, a slide out of it (over its last 40%) and vibrato (5.5 Hz, fading in), as
/// (seconds, semitones) points. A bend alone keeps its few points; anything else is sampled every
/// 10 ms, which is how often the MIDI thread moves the pitch wheel.
pub fn pitch_curve(
    bend: f32,
    shape: u8,
    slide: f32,
    slide_in: f32,
    vibrato: Option<f32>,
    len_secs: f32,
) -> Vec<(f32, f32)> {
    let bends = bend_curve(bend, shape, len_secs);
    if slide == 0.0 && slide_in == 0.0 && vibrato.is_none() {
        return bends;
    }
    let len = len_secs.max(0.01);
    let mut out = vec![];
    let mut t = 0.0f32;
    loop {
        let mut s = curve_at(&bends, t);
        if slide_in != 0.0 {
            s += (slide_in * (1.0 - (t / 0.08).min(1.0))).round();
        }
        if slide != 0.0 && t > len * 0.6 {
            s += (slide * ((t - len * 0.6) / (len * 0.4).max(0.01)).min(1.0)).round();
        }
        if let Some(depth) = vibrato
            && t > 0.08
        {
            s += depth * ((t - 0.08) / 0.25).min(1.0) * (t * 5.5 * std::f32::consts::TAU).sin();
        }
        out.push((t, s));
        if t >= len {
            break;
        }
        t = (t + 0.01).min(len);
    }
    out
}

/// The pitch of a curve `t` seconds in.
fn curve_at(points: &[(f32, f32)], t: f32) -> f32 {
    let Some(&(t0, v0)) = points.first() else {
        return 0.0;
    };
    if t <= t0 {
        return v0;
    }
    for w in points.windows(2) {
        let ((ta, va), (tb, vb)) = (w[0], w[1]);
        if t <= tb {
            return va + (vb - va) * (t - ta) / (tb - ta).max(1e-6);
        }
    }
    points.last().map(|p| p.1).unwrap_or(0.0)
}

/// What kind of message is waiting. The order is the order they go in when due together:
/// a note stops, the bend returns to rest, a new bend is set, then the next note starts.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Off,
    Reset,
    Bend,
    On,
}

/// A message waiting for its time.
struct Due {
    at: Instant,
    bytes: [u8; 3],
    rank: Rank,
}

fn send(c: &mut MidiOutputConnection, b: &[u8]) {
    // A device that went away is noticed when Preferences next connects.
    let _ = c.send(b);
}

fn silence(c: &mut MidiOutputConnection) {
    for ch in 0..16u8 {
        send(c, &[0xB0 | ch, 120, 0]); // all sound off
        send(c, &[0xB0 | ch, 123, 0]); // all notes off
        send(c, &[0xE0 | ch, 0, 0x40]); // pitch wheel back to rest
    }
}

fn run(rx: Receiver<MidiCmd>, mut out: MidiOutputConnection) {
    let mut due: Vec<Due> = vec![];
    // The sound last sent for a note on each channel.
    let mut sounds: [Option<(u8, u8, u8)>; 16] = [None; 16];
    loop {
        let wait = match due.iter().map(|d| d.at).min() {
            Some(t) => t.saturating_duration_since(Instant::now()).min(Duration::from_millis(20)),
            None => Duration::from_millis(100),
        };
        match rx.recv_timeout(wait) {
            Ok(MidiCmd::Note { ch, pitch, vel, delay, dur, bend, sound }) => {
                if let Some(new) = sound.filter(|_| ch != DRUM_CHANNEL)
                    && sounds[(ch & 15) as usize] != Some(new)
                {
                    sounds[(ch & 15) as usize] = Some(new);
                    let patch = Patch { msb: new.0, lsb: new.1, program: new.2, label: String::new() };
                    for message in sound_messages(ch, &patch) {
                        send(&mut out, &message);
                    }
                }
                let on = Instant::now() + Duration::from_secs_f32(delay.max(0.0));
                let dur = dur.max(0.01);
                // The same note still sounding stops just before this one starts.
                for d in due.iter_mut().filter(|d| d.rank == Rank::Off && d.bytes[0] & 15 == ch && d.bytes[1] == pitch) {
                    d.at = d.at.min(on);
                }
                if !bend.is_empty() {
                    // The pitch wheel follows the curve every 10 ms, then goes back to rest.
                    let end = bend.last().map(|p| p.0).unwrap_or(0.0).max(0.0).min(dur);
                    let mut t = 0.0f32;
                    loop {
                        let v = bend_value(curve_at(&bend, t));
                        due.push(Due { at: on + Duration::from_secs_f32(t), bytes: [0xE0 | ch, (v & 127) as u8, (v >> 7) as u8], rank: Rank::Bend });
                        if t >= end {
                            break;
                        }
                        t = (t + 0.01).min(end);
                    }
                    due.push(Due { at: on + Duration::from_secs_f32(dur), bytes: [0xE0 | ch, 0, 0x40], rank: Rank::Reset });
                }
                due.push(Due { at: on, bytes: [0x90 | ch, pitch, vel], rank: Rank::On });
                due.push(Due { at: on + Duration::from_secs_f32(dur), bytes: [0x80 | ch, pitch, 0], rank: Rank::Off });
            }
            Ok(MidiCmd::Raw(b)) => {
                // A sound set another way: the next note that names one sends it again.
                if let Some(&status) = b.first().filter(|&&s| s & 0xF0 == 0xC0) {
                    sounds[(status & 15) as usize] = None;
                }
                send(&mut out, &b)
            }
            Ok(MidiCmd::AllOff) => {
                due.clear();
                silence(&mut out);
            }
            Ok(MidiCmd::Quit) | Err(RecvTimeoutError::Disconnected) => {
                silence(&mut out);
                break;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        let now = Instant::now();
        let mut ready: Vec<Due> = vec![];
        let mut i = 0;
        while i < due.len() {
            if due[i].at <= now {
                ready.push(due.swap_remove(i));
            } else {
                i += 1;
            }
        }
        ready.sort_by_key(|d| (d.at, d.rank));
        for d in ready {
            send(&mut out, &d.bytes);
        }
    }
}

/// The open MIDI connections.
#[derive(Default)]
pub struct Midi {
    output: Option<SyncSender<MidiCmd>>,
    input: Option<MidiInputConnection<()>>,
    /// Counts the messages arriving from the input, so the screen can show activity.
    activity: Arc<AtomicU32>,
    /// The notes and controls received from the input, waiting to be acted on.
    heard: Option<Receiver<Heard>>,
    /// Stands in for a device in the tests.
    #[cfg(test)]
    pretend: Option<Sender<Heard>>,
}

impl Midi {
    /// Opens the named output port (None closes it). Errors say why it could not open.
    pub fn set_output(&mut self, name: Option<&str>) -> Result<(), String> {
        if let Some(old) = self.output.take() {
            let _ = old.try_send(MidiCmd::Quit);
        }
        let Some(name) = name else {
            return Ok(());
        };
        let m = MidiOutput::new(CLIENT).map_err(|e| e.to_string())?;
        let port = m
            .ports()
            .into_iter()
            .find(|p| m.port_name(p).is_ok_and(|n| n == name))
            .ok_or_else(|| format!("MIDI output \"{name}\" isn't connected"))?;
        let conn = m.connect(&port, "Adua output").map_err(|e| e.to_string())?;
        let (tx, rx) = sync_channel(4096);
        std::thread::Builder::new()
            .name("midi-out".into())
            .spawn(move || run(rx, conn))
            .map_err(|e| e.to_string())?;
        self.output = Some(tx);
        Ok(())
    }

    /// Opens the named input port (None closes it).
    pub fn set_input(&mut self, name: Option<&str>) -> Result<(), String> {
        self.input = None;
        self.heard = None;
        let Some(name) = name else {
            return Ok(());
        };
        let mut m = MidiInput::new(CLIENT).map_err(|e| e.to_string())?;
        // Timing clock, active sensing and SysEx are of no use here.
        m.ignore(midir::Ignore::All);
        let port = m
            .ports()
            .into_iter()
            .find(|p| m.port_name(p).is_ok_and(|n| n == name))
            .ok_or_else(|| format!("MIDI input \"{name}\" isn't connected"))?;
        let count = self.activity.clone();
        let (tx, rx): (SyncSender<Heard>, Receiver<Heard>) = sync_channel(1024);
        self.input = Some(
            m.connect(
                &port,
                "Adua input",
                move |_, bytes, _| {
                    count.fetch_add(1, Ordering::Relaxed);
                    // The screen picks them up on its next frame.
                    if let Some((control, value)) = control_message(bytes) {
                        // Dropped when the screen has stopped taking them.
                        let _ = tx.try_send(Heard { control, value, at: Instant::now() });
                    }
                },
                (),
            )
            .map_err(|e| e.to_string())?,
        );
        self.heard = Some(rx);
        Ok(())
    }

    pub fn output_open(&self) -> bool {
        self.output.is_some()
    }

    pub fn input_open(&self) -> bool {
        self.input.is_some()
    }

    /// A way for the audio thread to send notes to the output (None when none is open).
    pub fn sender(&self) -> Option<SyncSender<MidiCmd>> {
        self.output.clone()
    }

    /// Whether messages can arrive.
    pub fn listening(&self) -> bool {
        self.heard.is_some()
    }

    /// The notes and controls received since last asked, in the order they arrived.
    pub fn take_heard(&self) -> Vec<Heard> {
        self.heard.as_ref().map(|r| r.try_iter().collect()).unwrap_or_default()
    }

    /// A message as if a device had sent it.
    #[cfg(test)]
    pub fn pretend(&mut self, bytes: &[u8]) {
        if self.pretend.is_none() {
            let (tx, rx) = channel();
            (self.pretend, self.heard) = (Some(tx), Some(rx));
        }
        if let (Some(tx), Some((control, value))) = (&self.pretend, control_message(bytes)) {
            let _ = tx.send(Heard { control, value, at: Instant::now() });
        }
    }

    /// How many messages the input has received so far.
    pub fn activity(&self) -> u32 {
        self.activity.load(Ordering::Relaxed)
    }

    /// Plays one note for a moment (clicking a note in the score): the instrument is chosen,
    /// the note starts now and stops by itself after `ms` milliseconds.
    pub fn preview_note(&self, channel: u8, patch: &Patch, pitch: u8, velocity: u8, ms: u64) {
        let Some(tx) = &self.output else {
            return;
        };
        let ch = channel & 15;
        if ch != DRUM_CHANNEL {
            for message in sound_messages(ch, patch) {
                let _ = tx.try_send(MidiCmd::Raw(message));
            }
        }
        let _ = tx.try_send(MidiCmd::Note {
            sound: None,
            ch,
            pitch: pitch & 127,
            vel: velocity.clamp(1, 127),
            delay: 0.0,
            dur: ms as f32 / 1000.0,
            bend: vec![],
        });
    }

    /// Before playback: each track's instrument, volume and pan, on its channel.
    pub fn setup_tracks(&self, tracks: &[Track]) {
        let Some(tx) = &self.output else {
            return;
        };
        let channels = playing(tracks);
        for (t, p) in tracks.iter().zip(&channels) {
          for ch in p.all(t.tuning.len()) {
            if ch != DRUM_CHANNEL {
                for message in sound_messages(ch, &t.patch()) {
                    let _ = tx.try_send(MidiCmd::Raw(message));
                }
            }
            // The note velocities already carry each track's volume, so the channel volume
            // stays at a fixed, comfortable level.
            let _ = tx.try_send(MidiCmd::Raw(vec![0xB0 | ch, 7, 100]));
            let pan = ((t.pan.clamp(-1.0, 1.0) + 1.0) * 63.5).round() as u8;
            let _ = tx.try_send(MidiCmd::Raw(vec![0xB0 | ch, 10, pan]));
            // The pitch wheel reaches BEND_RANGE semitones each way (RPN 0), so a bend of any
            // size fits.
            for b in [[101u8, 0], [100, 0], [6, BEND_RANGE as u8], [38, 0], [101, 127], [100, 127]] {
                let _ = tx.try_send(MidiCmd::Raw(vec![0xB0 | ch, b[0], b[1]]));
            }
          }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_ports_works_without_devices() {
        // Whatever is connected, listing must not fail, and an unknown port must be refused.
        let _ = output_port_names();
        let _ = input_port_names();
        let mut m = Midi::default();
        assert!(m.set_output(None).is_ok() && !m.output_open());
        assert!(m.set_output(Some("no such port")).is_err());
        assert!(m.set_input(Some("no such port")).is_err());
        assert_eq!(m.activity(), 0);
        m.preview_note(0, &Patch::default(), 60, 90, 100); // no output open: nothing happens
        assert!(m.sender().is_none());
    }

    fn guitar() -> Track {
        // Standard tuning: string 0 is the high E (64), string 5 the low E (40).
        Track::of_instrument(crate::model::Instrument::CleanGuitar, "Guitar")
    }

    #[test]
    fn only_notes_pressed_are_taken_from_the_input() {
        assert_eq!(note_on_pitch(&[0x90, 60, 100]), Some(60));
        assert_eq!(note_on_pitch(&[0x95, 72, 1]), Some(72), "any channel");
        assert_eq!(note_on_pitch(&[0x90, 60, 0]), None, "velocity 0 is a note off");
        assert_eq!(note_on_pitch(&[0x80, 60, 64]), None);
        assert_eq!(note_on_pitch(&[0xB0, 64, 127]), None, "the sustain pedal");
        assert_eq!(note_on_pitch(&[0x90, 60]), None, "too short");
        assert_eq!(note_on_pitch(&[]), None);
    }

    #[test]
    fn controls_are_read_from_notes_controllers_and_programs() {
        let read = |b: &[u8]| control_message(b).map(|(c, v)| (c.kind, c.channel, c.number, v));
        assert_eq!(read(&[0x92, 60, 100]), Some((ControlKind::Note, 2, 60, 100)));
        assert_eq!(read(&[0xB0, 64, 0]), Some((ControlKind::Controller, 0, 64, 0)));
        assert_eq!(read(&[0xCF, 5]), Some((ControlKind::Program, 15, 5, 127)));
        // A note let go, the pitch wheel and a message cut short are nothing.
        assert_eq!((read(&[0x80, 60, 0]), read(&[0x90, 60, 0]), read(&[0xE0, 0, 64]), read(&[0xB0, 64]), read(&[])), (None, None, None, None, None));
        let c = control_message(&[0xB1, 80, 127]).unwrap().0;
        assert_eq!(c.label(), "Controller 80, channel 2");
        assert!(c.can_be_learned());
        assert!(!control_message(&[0xB0, 0, 1]).unwrap().0.can_be_learned(), "a bank select");
        assert!(control_message(&[0xC0, 0]).unwrap().0.can_be_learned(), "program 0 is a switch like any");
    }

    #[test]
    fn a_switch_counts_once_for_each_press() {
        let c = control_message(&[0xB0, 64, 127]).unwrap().0;
        let presses = |values: &[u8], every: bool| {
            let mut last = None;
            values.iter().filter(|&&v| c.is_press(v, last.replace(v), every)).count()
        };
        // Pressed and let go twice.
        assert_eq!(presses(&[127, 0, 127, 0], false), 2);
        // A switch that says nothing when let go.
        assert_eq!(presses(&[127, 127, 127], false), 3);
        // A pedal moved up and back, then up again.
        assert_eq!(presses(&[10, 50, 64, 90, 127, 80, 20, 70], false), 2);
        // On and off by turns: only half would count, unless every message does.
        assert_eq!(presses(&[127, 0, 127], false), 2);
        assert_eq!(presses(&[127, 0, 127], true), 3);
    }

    #[test]
    fn a_played_pitch_finds_a_string_and_fret() {
        let g = guitar();
        assert_eq!(g.tuning, vec![64, 59, 55, 50, 45, 40]);
        // The cursor's string is used when it can play the note.
        assert_eq!(string_and_fret(&g, 64, 0, &[]), Some((0, 0)));
        assert_eq!(string_and_fret(&g, 64, 1, &[]), Some((1, 5)));
        // When the cursor's string can't play it, the lowest fret wins (an open string).
        assert_eq!(string_and_fret(&g, 59, 0, &[]), Some((1, 0)));
        // A string that can play it keeps it, even at a high fret.
        assert_eq!(string_and_fret(&g, 59, 5, &[]), Some((5, 19)));
        // A string already used in the beat is avoided.
        assert_eq!(string_and_fret(&g, 64, 0, &[0]), Some((1, 5)));
        // Too low and too high for the guitar.
        assert_eq!(string_and_fret(&g, 30, 0, &[]), None);
        assert_eq!(string_and_fret(&g, 127, 0, &[]), None);
        // The highest fret works, the next does not.
        assert_eq!(string_and_fret(&g, 64 + g.frets, 0, &[]), Some((0, g.frets)));
    }

    #[test]
    fn notes_pressed_together_form_one_chord() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut p = vec![(64, ms(0)), (60, ms(20)), (67, ms(45)), (72, ms(300)), (60, ms(310))];
        // Still inside the first window: wait for more notes.
        assert_eq!(take_ready_chord(&mut p, ms(30), CHORD_WINDOW), None);
        // The window has closed: the three notes in it, lowest first.
        assert_eq!(take_ready_chord(&mut p, ms(70), CHORD_WINDOW), Some(vec![60, 64, 67]));
        // The later notes wait for their own window, and a repeated pitch counts once.
        assert_eq!(take_ready_chord(&mut p, ms(320), CHORD_WINDOW), None);
        assert_eq!(take_ready_chord(&mut p, ms(400), CHORD_WINDOW), Some(vec![60, 72]));
        assert_eq!(take_ready_chord(&mut p, ms(500), CHORD_WINDOW), None);
    }

    #[test]
    fn a_capo_moves_the_fret() {
        let mut g = guitar();
        g.capo = 2;
        // The open high E now sounds F#; E itself can't be played on string 0.
        assert_eq!(string_and_fret(&g, 66, 0, &[]), Some((0, 0)));
        assert_ne!(string_and_fret(&g, 64, 0, &[]).map(|p| p.0), Some(0));
    }

    #[test]
    fn keyboards_and_drums_use_the_pitch_as_the_fret() {
        let drums = Track::of_instrument(crate::model::Instrument::Drums, "Drums");
        assert_eq!(string_and_fret(&drums, 38, 0, &[]), Some((0, 38)));
        // A second note of the beat goes on the next free string.
        assert_eq!(string_and_fret(&drums, 42, 0, &[0]), Some((1, 42)));
    }

    #[test]
    fn slides_and_vibrato_follow_the_built_in_sound() {
        // Nothing moving, nothing sent; a bend alone keeps its few points.
        assert!(pitch_curve(0.0, 0, 0.0, 0.0, None, 1.0).is_empty());
        assert_eq!(pitch_curve(2.0, 0, 0.0, 0.0, None, 1.0), bend_curve(2.0, 0, 1.0));
        // A slide up 5 stays put for 60% of the note, then ends 5 up.
        let s = pitch_curve(0.0, 0, 5.0, 0.0, None, 1.0);
        assert_eq!(curve_at(&s, 0.5), 0.0);
        assert_eq!(curve_at(&s, 1.0), 5.0);
        assert!(s.windows(2).all(|w| w[1].1 >= w[0].1));
        // A slide into the note starts 4 low and is home within 80 ms.
        let s = pitch_curve(0.0, 0, 0.0, -4.0, None, 1.0);
        assert_eq!(curve_at(&s, 0.0), -4.0);
        assert_eq!(curve_at(&s, 0.1), 0.0);
        // Vibrato: still at the start, then swings about 0.35 either way once faded in.
        let v = pitch_curve(0.0, 0, 0.0, 0.0, Some(0.35), 2.0);
        assert_eq!(curve_at(&v, 0.05), 0.0);
        let peak = v.iter().filter(|p| p.0 > 0.5).map(|p| p.1.abs()).fold(0.0, f32::max);
        assert!(peak > 0.3 && peak <= 0.35 + 1e-4, "{peak}");
        // A bend and vibrato add together.
        let b = pitch_curve(2.0, 2, 0.0, 0.0, Some(0.35), 1.0);
        assert!((curve_at(&b, 0.0) - 2.0).abs() < 1e-5);
        assert!(b.iter().any(|p| p.1 > 2.2));
    }

    #[test]
    fn bends_follow_the_built_in_shapes() {
        assert!(bend_curve(0.0, 0, 1.0).is_empty());
        // Up: rest, then the full bend at half the note.
        assert_eq!(bend_curve(2.0, 0, 1.0), vec![(0.0, 0.0), (0.5, 2.0)]);
        // Bend and release returns to rest at the end.
        assert_eq!(bend_curve(2.0, 1, 1.0).last(), Some(&(1.0, 0.0)));
        // A pre-bend starts bent.
        assert_eq!(curve_at(&bend_curve(2.0, 2, 1.0), 0.0), 2.0);
        // Pre-bend and release starts bent and ends at rest.
        let c = bend_curve(2.0, 3, 1.0);
        assert_eq!((curve_at(&c, 0.0), curve_at(&c, 0.5), curve_at(&c, 5.0)), (2.0, 0.0, 0.0));
        // Halfway up the bend.
        assert!((curve_at(&bend_curve(2.0, 0, 1.0), 0.25) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn pitch_wheel_values() {
        assert_eq!(bend_value(0.0), 8192);
        assert_eq!(bend_value(BEND_RANGE), 16383);
        assert_eq!(bend_value(-BEND_RANGE), 0);
        // A whole tone up with a 12 semitone range.
        assert_eq!(bend_value(2.0), 8192 + 1365);
    }

    fn guitars(n: usize) -> Vec<Track> {
        vec![Track::default(); n]
    }

    #[test]
    fn tracks_get_two_channels_each_leaving_out_the_drums() {
        let mut tracks = guitars(8);
        tracks.insert(1, Track::of_instrument(crate::model::Instrument::Drums, "Drums"));
        let set = connections(&tracks);
        let of = |t: usize| (set[t].port, set[t].channel, set[t].effects);
        assert_eq!([of(0), of(1), of(2)], [(0, 0, 1), (0, 9, 9), (0, 2, 3)]);
        assert_eq!([of(5), of(7)], [(0, 8, 10), (0, 13, 14)]);
        // The eighth guitar starts the second port.
        assert_eq!(of(8), (1, 0, 1));
        // A track without settings keeps clear of the ones set.
        let mut tracks = guitars(2);
        tracks[1].midi = Some(MidiSetup { port: 0, channel: 0, effects: 1, per_string: false });
        assert_eq!((connections(&tracks)[0].channel, connections(&tracks)[0].effects), (2, 3));
    }

    #[test]
    fn playing_moves_the_ports_onto_one_output() {
        // Seven guitars have two channels each; they play where they are set.
        let seven = playing(&guitars(7));
        assert_eq!((seven[6].channel, seven[6].effects), (13, 14));
        // Ten don't fit twice over: one channel each, all different, none the drums'.
        let ten = playing(&guitars(10));
        let mut used: Vec<u8> = ten.iter().map(|p| p.channel).collect();
        assert!(ten.iter().all(|p| p.channel == p.effects));
        used.sort_unstable();
        used.dedup();
        assert_eq!(used.len(), 10);
        assert!(!used.contains(&DRUM_CHANNEL));
        // Tracks set to the same channels of one port share them.
        let mut two = guitars(2);
        for t in &mut two {
            t.midi = Some(MidiSetup { port: 0, channel: 4, effects: 5, per_string: false });
        }
        assert_eq!(playing(&two)[0], playing(&two)[1]);
        // On two ports they are kept apart.
        two[1].midi.as_mut().unwrap().port = 1;
        let p = playing(&two);
        assert_eq!((p[0].channel, p[0].effects), (4, 5));
        assert!(![4, 5].contains(&p[1].channel) && ![4, 5].contains(&p[1].effects) && p[1].channel != p[1].effects);
    }

    #[test]
    fn force_11_to_16_gives_each_string_a_channel() {
        let mut tracks = guitars(2);
        tracks[0].midi = Some(MidiSetup { port: 0, channel: 0, effects: 1, per_string: true });
        let p = playing(&tracks);
        assert_eq!((p[0].of(0, false), p[0].of(5, true), p[0].of(7, false)), (10, 15, 15));
        assert_eq!(p[0].all(6), vec![10, 11, 12, 13, 14, 15]);
        assert!(p[1].channel < 9);
        assert_eq!((p[1].of(3, false), p[1].of(3, true)), (p[1].channel, p[1].effects));
    }
}
