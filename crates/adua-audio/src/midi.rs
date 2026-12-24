//! MIDI devices: listing the ports, keeping the chosen output and input open, and playing
//! notes to the output. See "MIDI" under Traps in `docs/handoff.md`.
//!
//! The output belongs to a thread of its own. The audio thread (which must never wait) and the
//! screen only drop `MidiCmd`s into a bounded channel; the MIDI thread sends them when due.

use crate::model::{Patch, Track};
use crate::num;
use midir::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
#[cfg(any(test, feature = "testing"))]
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

const CLIENT: &str = "Adua";
/// The master volume Adua starts with, and the channel volume sent for it. The velocities
/// already carry each track's volume, so the channels sit at this comfortable level.
const USUAL_MASTER: f32 = 0.9;
const USUAL_VOLUME: u8 = 100;

// What a device is sent and sends, which needs no device to work out.
pub use adua_model::midimap::*;

/// The names of the MIDI output ports connected now.
pub fn output_port_names() -> Vec<String> {
    match MidiOutput::new(CLIENT) {
        Ok(m) => m
            .ports()
            .iter()
            .filter_map(|p| m.port_name(p).ok())
            .collect(),
        Err(_) => vec![],
    }
}

/// The names of the MIDI input ports connected now.
pub fn input_port_names() -> Vec<String> {
    match MidiInput::new(CLIENT) {
        Ok(m) => m
            .ports()
            .iter()
            .filter_map(|p| m.port_name(p).ok())
            .collect(),
        Err(_) => vec![],
    }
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
            Some(t) => t
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(20)),
            None => Duration::from_millis(100),
        };
        match rx.recv_timeout(wait) {
            Ok(MidiCmd::Note {
                ch,
                pitch,
                vel,
                delay,
                dur,
                bend,
                sound,
            }) => {
                if let Some(new) = sound.filter(|_| ch != DRUM_CHANNEL)
                    && sounds[(ch & 15) as usize] != Some(new)
                {
                    sounds[(ch & 15) as usize] = Some(new);
                    let patch = Patch {
                        msb: new.0,
                        lsb: new.1,
                        program: new.2,
                        label: String::new(),
                    };
                    for message in sound_messages(ch, &patch) {
                        send(&mut out, &message);
                    }
                }
                let on = Instant::now() + Duration::from_secs_f32(delay.max(0.0));
                let dur = dur.max(0.01);
                // The same note still sounding stops just before this one starts.
                for d in due
                    .iter_mut()
                    .filter(|d| d.rank == Rank::Off && d.bytes[0] & 15 == ch && d.bytes[1] == pitch)
                {
                    d.at = d.at.min(on);
                }
                if let Some(bend) = bend.filter(|b| !b.is_empty()) {
                    // The pitch wheel follows the curve every 10 ms, then goes back to rest.
                    let end = bend.last().map(|p| p.0).unwrap_or(0.0).max(0.0).min(dur);
                    let mut t = 0.0f32;
                    loop {
                        let v = bend_value(curve_at(&bend, t));
                        due.push(Due {
                            at: on + Duration::from_secs_f32(t),
                            bytes: [0xE0 | ch, (v & 127) as u8, ((v >> 7) & 127) as u8],
                            rank: Rank::Bend,
                        });
                        if t >= end {
                            break;
                        }
                        t = (t + 0.01).min(end);
                    }
                    due.push(Due {
                        at: on + Duration::from_secs_f32(dur),
                        bytes: [0xE0 | ch, 0, 0x40],
                        rank: Rank::Reset,
                    });
                }
                due.push(Due {
                    at: on,
                    bytes: [0x90 | ch, pitch, vel],
                    rank: Rank::On,
                });
                due.push(Due {
                    at: on + Duration::from_secs_f32(dur),
                    bytes: [0x80 | ch, pitch, 0],
                    rank: Rank::Off,
                });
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
    /// The channel volume for the master volume, once it has been set.
    volume: Option<u8>,
    input: Option<MidiInputConnection<()>>,
    /// Counts the messages arriving from the input, so the screen can show activity.
    activity: Arc<AtomicU32>,
    /// The notes and controls received from the input, waiting to be acted on.
    heard: Option<Receiver<Heard>>,
    /// Stands in for a device in the tests.
    #[cfg(any(test, feature = "testing"))]
    pretend: Option<Sender<Heard>>,
}

impl Midi {
    /// Opens the named output port (None closes it). Errors say why it could not open.
    ///
    /// # Errors
    ///
    /// The port can't be found or opened.
    pub fn set_output(&mut self, name: Option<&str>) -> Result<(), String> {
        if let Some(old) = self.output.take() {
            // A device that is left gets its usual volume back.
            if self.channel_volume() != USUAL_VOLUME {
                send_volume(&old, USUAL_VOLUME);
            }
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
        if self.channel_volume() != USUAL_VOLUME {
            send_volume(&tx, self.channel_volume());
        }
        self.output = Some(tx);
        Ok(())
    }

    /// Opens the named input port (None closes it).
    ///
    /// # Errors
    ///
    /// The port can't be found or opened.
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
                        let _ = tx.try_send(Heard {
                            control,
                            value,
                            at: Instant::now(),
                        });
                    }
                },
                (),
            )
            .map_err(|e| e.to_string())?,
        );
        self.heard = Some(rx);
        Ok(())
    }

    /// Whether an output port is open.
    pub fn output_open(&self) -> bool {
        self.output.is_some()
    }

    /// Whether an input port is open.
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
        self.heard
            .as_ref()
            .map(|r| r.try_iter().collect())
            .unwrap_or_default()
    }

    /// A message as if a device had sent it.
    #[cfg(any(test, feature = "testing"))]
    pub fn pretend(&mut self, bytes: &[u8]) {
        if self.pretend.is_none() {
            let (tx, rx) = channel();
            (self.pretend, self.heard) = (Some(tx), Some(rx));
        }
        if let (Some(tx), Some((control, value))) = (&self.pretend, control_message(bytes)) {
            let _ = tx.send(Heard {
                control,
                value,
                at: Instant::now(),
            });
        }
    }

    /// How many messages the input has received so far.
    pub fn activity(&self) -> u32 {
        self.activity.load(Ordering::Relaxed)
    }

    /// Plays one note for a moment (clicking a note in the score): the instrument is chosen,
    /// the note starts now and stops by itself after `ms` milliseconds.
    pub fn preview_note(&self, channel: u8, patch: &Patch, pitch: u8, velocity: u8, ms: u64) {
        self.preview_bent(channel, patch, pitch, velocity, ms, None);
    }

    /// Like `preview_note`, with the pitch moving along `bend` ((seconds, semitones) points).
    pub fn preview_bent(
        &self,
        channel: u8,
        patch: &Patch,
        pitch: u8,
        velocity: u8,
        ms: u64,
        bend: Option<std::sync::Arc<[(f32, f32)]>>,
    ) {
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
            bend,
        });
    }

    /// A track's pan, on its channels, for when it is moved during playback.
    pub fn set_pan(&self, channels: &[u8], pan: f32) {
        let Some(tx) = &self.output else {
            return;
        };
        for &ch in channels {
            let _ = tx.try_send(MidiCmd::Raw(pan_message(ch, pan)));
        }
    }

    fn channel_volume(&self) -> u8 {
        self.volume.unwrap_or(USUAL_VOLUME)
    }

    /// The master volume, for every channel; sent when it has changed, and heard at once, by
    /// notes already sounding too.
    pub fn set_master(&mut self, master: f32) {
        let volume = volume_for(master);
        if volume == self.channel_volume() {
            return;
        }
        self.volume = Some(volume);
        if let Some(tx) = &self.output {
            send_volume(tx, volume);
        }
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
                // Each track's volume is in its note velocities; this is the master volume.
                let _ = tx.try_send(MidiCmd::Raw(volume_message(ch, self.channel_volume())));
                let _ = tx.try_send(MidiCmd::Raw(pan_message(ch, t.pan)));
                // The pitch wheel reaches BEND_RANGE semitones each way (RPN 0), so a bend of any
                // size fits.
                for b in [
                    [101u8, 0],
                    [100, 0],
                    [6, num::whole::<u8>(BEND_RANGE)],
                    [38, 0],
                    [101, 127],
                    [100, 127],
                ] {
                    let _ = tx.try_send(MidiCmd::Raw(vec![0xB0 | ch, b[0], b[1]]));
                }
            }
        }
    }
}

/// The channel volume (0 to 127) for a master volume. A device's loudness goes by the square
/// of this controller, so the root makes the slider act as it does on the built-in sound. The
/// controller stops at 127, a little short of the slider's top.
fn volume_for(master: f32) -> u8 {
    let v = f32::from(USUAL_VOLUME) * (master.max(0.0) / USUAL_MASTER).sqrt();
    num::whole::<u8>(v.round().min(127.0))
}

fn volume_message(channel: u8, volume: u8) -> Vec<u8> {
    vec![0xB0 | channel, 7, volume]
}

/// Every channel, as notes played by themselves can use any of them.
fn send_volume(tx: &SyncSender<MidiCmd>, volume: u8) {
    for ch in 0..16u8 {
        let _ = tx.try_send(MidiCmd::Raw(volume_message(ch, volume)));
    }
}

/// The controller that places a channel between left and right (`pan` -1 to 1).
fn pan_message(channel: u8, pan: f32) -> Vec<u8> {
    vec![
        0xB0 | channel,
        10,
        num::whole::<u8>(((pan.clamp(-1.0, 1.0) + 1.0) * 63.5).round()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Patch;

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

    #[test]
    fn master_volume_reaches_every_channel() {
        let (tx, rx) = sync_channel(64);
        let mut m = Midi {
            output: Some(tx),
            ..Midi::default()
        };
        let sent = || -> Vec<Vec<u8>> {
            rx.try_iter()
                .filter_map(|c| match c {
                    MidiCmd::Raw(b) => Some(b),
                    _ => None,
                })
                .collect()
        };
        m.set_master(USUAL_MASTER); // as Adua starts: nothing to say
        assert!(sent().is_empty());
        m.set_master(0.0);
        let off = sent();
        assert_eq!(off.len(), 16);
        assert_eq!((&off[0], &off[15]), (&vec![0xB0, 7, 0], &vec![0xBF, 7, 0]));
        m.set_master(0.0);
        assert!(sent().is_empty());
        // Playing doesn't put the volume back.
        m.setup_tracks(&[Track::default()]);
        let setup = sent();
        assert!(setup.iter().any(|b| b[0] & 0xF0 == 0xB0 && b[1] == 7));
        assert!(
            setup
                .iter()
                .filter(|b| b[0] & 0xF0 == 0xB0 && b[1] == 7)
                .all(|b| b[2] == 0)
        );
        assert_eq!(
            [volume_for(0.225), volume_for(USUAL_MASTER), volume_for(1.5)],
            [50, 100, 127]
        );
    }
}
