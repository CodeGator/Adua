//! The sound callback must not wait for the memory allocator: playing a song asks it for
//! nothing.

use adua_audio::audio::{MidiLink, PlayerState, Program, ScheduleOptions, build_schedule};
use adua_model::model::{Instrument, Song};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ASKED: Cell<usize> = const { Cell::new(0) };
}

/// The system's allocator, counting what one thread does while it is told to.
struct Counting;

fn count() {
    if COUNTING.get() {
        ASKED.set(ASKED.get() + 1);
    }
}

// SAFETY: every call is passed on to `System` unchanged; counting touches only plain
// thread-local cells, which need no memory of their own.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: the caller keeps `alloc`'s rules.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count();
        // SAFETY: `ptr` came from `System` with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn playing_a_song_asks_the_allocator_for_nothing() {
    let sr = 44100.0;
    for instrument in [
        Instrument::SteelGuitar,
        Instrument::Bass,
        Instrument::Piano,
        Instrument::Violin,
        Instrument::Organ,
        Instrument::Drums,
    ] {
        let mut song = Song::demo();
        for t in &mut song.tracks {
            t.instrument = instrument;
        }
        let options = ScheduleOptions {
            from_bar: 0,
            metronome: true,
            count_in: true,
            speed: 1.0,
            only_bars: None,
        };
        let sch = build_schedule(&song, sr, &options);
        let mut player = PlayerState::new(sr);
        // A MIDI output too, with room for everything it is sent.
        let (tx, sent) = std::sync::mpsc::sync_channel(100_000);
        player.midi = MidiLink {
            tx: Some(tx),
            mute_builtin: false,
        };
        player.load(Program::new(sch.events, sr), 0);
        player.end = sch.end;
        player.playing = true;
        let mut buf = vec![0.0f32; 1024];
        ASKED.set(0);
        COUNTING.set(true);
        while player.playing {
            player.render(&mut buf, 2);
        }
        COUNTING.set(false);
        assert_eq!(ASKED.get(), 0, "{instrument:?}");
        assert!(sent.try_iter().count() > 0);
    }
}
