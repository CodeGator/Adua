//! Song data: tracks, bars, beats and notes.

use crate::num;
use serde::{Deserialize, Serialize};

/// Ticks in a quarter note.
pub const QUARTER: u32 = 960;

/// A note value, from a whole note to a sixty-fourth.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum Dur {
    /// A whole note.
    Whole,
    /// A half note.
    Half,
    /// A quarter note.
    Quarter,
    /// An eighth note.
    Eighth,
    /// A sixteenth note.
    Sixteenth,
    /// A thirty-second note.
    ThirtySecond,
    /// A sixty-fourth note.
    SixtyFourth,
}

impl Dur {
    /// Every note value, longest first.
    pub const ALL: [Dur; 7] = [
        Dur::Whole,
        Dur::Half,
        Dur::Quarter,
        Dur::Eighth,
        Dur::Sixteenth,
        Dur::ThirtySecond,
        Dur::SixtyFourth,
    ];
    /// The value's place in `ALL`.
    pub fn index(self) -> usize {
        self as usize
    }
    /// The value at that place in `ALL` (the shortest, past the end).
    pub fn from_index(i: usize) -> Dur {
        Dur::ALL[i.min(6)]
    }
    /// Its length in ticks.
    pub fn ticks(self) -> u32 {
        (QUARTER * 4) >> self.index()
    }
    /// The next value up (a whole note stays).
    pub fn longer(self) -> Dur {
        Dur::from_index(self.index().saturating_sub(1))
    }
    /// The next value down (the shortest stays).
    pub fn shorter(self) -> Dur {
        Dur::from_index(self.index() + 1)
    }
    /// Its name, such as "Quarter note".
    pub fn name(self) -> &'static str {
        match self {
            Dur::Whole => "Whole note",
            Dur::Half => "Half note",
            Dur::Quarter => "Quarter note",
            Dur::Eighth => "Eighth note",
            Dur::Sixteenth => "16th note",
            Dur::ThirtySecond => "32nd note",
            Dur::SixtyFourth => "64th note",
        }
    }
    /// Number of flags/beams (0 for quarter and longer).
    pub fn flags(self) -> usize {
        self.index().saturating_sub(2)
    }
}

/// How loud a beat is played, from ppp to fff.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
pub enum Dynamic {
    /// Pianississimo.
    Ppp,
    /// Pianissimo.
    Pp,
    /// Piano.
    P,
    /// Mezzo-piano.
    Mp,
    /// Mezzo-forte.
    #[default]
    Mf,
    /// Forte.
    F,
    /// Fortissimo.
    Ff,
    /// Fortississimo.
    Fff,
}

impl Dynamic {
    /// Every dynamic, softest first.
    pub const ALL: [Dynamic; 8] = [
        Dynamic::Ppp,
        Dynamic::Pp,
        Dynamic::P,
        Dynamic::Mp,
        Dynamic::Mf,
        Dynamic::F,
        Dynamic::Ff,
        Dynamic::Fff,
    ];
    /// The marking written on the score.
    pub fn label(self) -> &'static str {
        match self {
            Dynamic::Ppp => "ppp",
            Dynamic::Pp => "pp",
            Dynamic::P => "p",
            Dynamic::Mp => "mp",
            Dynamic::Mf => "mf",
            Dynamic::F => "f",
            Dynamic::Ff => "ff",
            Dynamic::Fff => "fff",
        }
    }
    /// The MIDI velocity it is played with.
    pub fn velocity(self) -> u8 {
        match self {
            Dynamic::Ppp => 20,
            Dynamic::Pp => 35,
            Dynamic::P => 50,
            Dynamic::Mp => 65,
            Dynamic::Mf => 80,
            Dynamic::F => 95,
            Dynamic::Ff => 110,
            Dynamic::Fff => 125,
        }
    }
    /// The dynamic closest to a MIDI velocity.
    pub fn from_velocity(v: u8) -> Dynamic {
        let mut best = Dynamic::Mf;
        let mut d = 255i32;
        for x in Dynamic::ALL {
            let dd = (x.velocity() as i32 - v as i32).abs();
            if dd < d {
                d = dd;
                best = x;
            }
        }
        best
    }
}

/// A choice that songs keep as a small number. A number with no meaning reads as `None`.
macro_rules! code_enum {
    ($(#[$doc:meta])* $name:ident { $($variant:ident),+ }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
        #[serde(from = "u8", into = "u8")]
        pub enum $name {
            /// No mark.
            #[default]
            None,
            $(
                #[doc = concat!("`", stringify!($variant), "`.")]
                $variant
            ),+
        }

        impl $name {
            /// Every choice, in the order of its number.
            pub const ALL: &[$name] = &[$name::None, $($name::$variant),+];
        }

        impl From<u8> for $name {
            fn from(code: u8) -> $name {
                $name::ALL.get(usize::from(code)).copied().unwrap_or_default()
            }
        }

        impl From<$name> for u8 {
            fn from(choice: $name) -> u8 {
                choice as u8
            }
        }
    };
}

code_enum!(
    /// A crescendo or diminuendo sign under a beat.
    Hairpin {
        Crescendo,
        Diminuendo
    }
);
code_enum!(
    /// The direction of a pick stroke.
    PickStroke { Down, Up }
);
code_enum!(
    /// A right hand technique on a beat.
    Technique { Tap, Slap, Pop }
);
code_enum!(
    /// A sign standing for the previous bar, or the previous two.
    Simile { One, Two }
);
code_enum!(
    /// A place a direction jump can go to.
    DirTarget {
        Segno,
        SegnoSegno,
        Coda,
        DoubleCoda,
        Fine
    }
);
code_enum!(
    /// A jump to another place in the song, such as D.C. al Fine.
    DirJump {
        DaCapo,
        DaCapoAlFine,
        DaCapoAlCoda,
        DaCapoAlDoubleCoda,
        DalSegno,
        DalSegnoAlFine,
        DalSegnoAlCoda,
        DalSegnoSegno,
        DaCoda,
        DaDoubleCoda
    }
);

/// The direction of a strum or pick stroke.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
pub enum Stroke {
    /// No stroke.
    #[default]
    None,
    /// A down stroke.
    Down,
    /// An up stroke.
    Up,
}

/// One note of a beat: where it is played and the marks on it.
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Note {
    /// 0 = highest-pitched string.
    pub string: u8,
    /// The fret, 0 being the open string. On drums it picks the sound with the string.
    pub fret: u8,
    /// Tied to the note before.
    pub tie: bool,
    /// A hammer-on or pull-off into the next note.
    pub hammer: bool,
    /// Slides into the next note.
    pub slide: bool,
    /// Bend amount in quarter tones (4 = full).
    pub bend: u8,
    /// Vibrato.
    pub vibrato: bool,
    /// Palm muted.
    pub palm_mute: bool,
    /// Left to ring.
    pub let_ring: bool,
    /// A dead note.
    pub dead: bool,
    /// A ghost note.
    pub ghost: bool,
    /// A natural harmonic.
    pub harmonic: bool,
    /// Accented.
    pub accent: bool,
    /// Staccato.
    pub staccato: bool,
    /// Heavily accented.
    pub heavy_accent: bool,
    /// Artificial (pinch) harmonic.
    pub pinch_harmonic: bool,
    /// 0 bend, 1 bend and release, 2 pre-bend, 3 pre-bend and release.
    pub bend_kind: u8,
    /// The exact shape of a bend that isn't just one of those four as the player makes it (a
    /// bend with its own timing, or bend, release and bend again), as Guitar Pro keeps it: (how far along the note, 0 to
    /// `BEND_LENGTH`, and how high, 25 to a quarter tone). Empty for a plain bend, which
    /// `bend` and `bend_kind` say all of. `bend` and `bend_kind` still say roughly what it is.
    pub bend_points: Vec<(u8, i16)>,
    /// Slides in from below or above.
    pub slide_in: bool,
    /// Slides out at its end.
    pub slide_out: bool,
    /// A wide vibrato.
    pub wide_vibrato: bool,
    /// Trill with this fret (0 = no trill).
    pub trill: u8,
    /// How fast the trill alternates: 1 sixteenth notes, 2 thirty-second notes, 3 sixty-fourth notes
    /// (only `.gp3` to `.gp5` have these), 4 eighth notes, 5 quarter notes (only `.gp` has these); 0 the
    /// usual (thirty-second).
    pub trill_period: u8,
    /// Spelling in notation: 0 automatic, 1 sharp, 2 flat, 3 double flat, 4 double sharp.
    pub spell: u8,
    /// A grace note played just before, on this fret.
    pub grace: Option<u8>,
    /// The palette's further note marks.
    pub fx: NoteFx,
    /// Audio Note Settings: how the note plays, apart from what is written.
    pub playback: NotePlayback,
}

/// A note's playback settings (Note > Audio Note Settings), as in Guitar Pro 8.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct NotePlayback {
    /// How long it sounds, as a percentage of its written value.
    pub percent: u16,
    /// How much later than written it starts, in Guitar Pro's ticks (480 to the quarter note,
    /// half as fine as the song's own); negative is earlier.
    pub offset: i16,
    /// How much louder than written it plays, in decibels; negative is softer.
    pub db: i8,
}

impl Default for NotePlayback {
    fn default() -> Self {
        NotePlayback {
            percent: 100,
            offset: 0,
            db: 0,
        }
    }
}

impl NotePlayback {
    /// The factor on the note's length.
    pub fn length(self) -> f64 {
        self.percent as f64 / 100.0
    }
    /// The offset in the song's ticks.
    pub fn offset_ticks(self) -> i32 {
        self.offset as i32 * (QUARTER / 480) as i32
    }
    /// The factor on its loudness.
    pub fn gain(self) -> f32 {
        10f32.powf(self.db as f32 / 20.0)
    }
}

/// Further note marks from the edition palette.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Default)]
#[serde(default)]
pub struct NoteFx {
    /// A slur to the next note: played without a new attack.
    pub legato: bool,
    /// Artificial harmonic: 0 none, 1 A.H., 2 T.H. (tapped), 3 S.H. (semi).
    /// Pinch harmonics use `Note::pinch_harmonic`.
    pub art_harmonic: u8,
    /// Where an artificial, tapped or semi harmonic is touched: this many frets above the fretted
    /// note (0 is the usual 12, an octave). 7 and 5 give an octave and a fifth and two octaves.
    /// See `natural_harmonic_semitones` for what each sounds like.
    pub harmonic_fret: u8,
    /// 0 none, 1 upper mordent, 2 lower mordent, 3 turn, 4 inverted turn.
    pub ornament: u8,
    /// Left-hand tapping: the note sounds without being picked.
    pub lh_tap: bool,
    /// Shift slide to the next note (attacked again).
    pub shift_slide: bool,
    /// Slide in from above (from a higher fret).
    pub slide_in_above: bool,
    /// Slide out upwards (to a higher fret).
    pub slide_out_up: bool,
    /// Left-hand finger: 0 none, 1 thumb, 2-5 fingers 1-4.
    pub lh_finger: u8,
    /// Right-hand finger: 0 none, 1 p, 2 i, 3 m, 4 a, 5 c.
    pub rh_finger: u8,
    /// Show the string number (circled) on the notation.
    pub string_number: bool,
    /// How the grace note moves into the note: 0 not at all, 1 slide, 2 bend, 3 hammer-on.
    pub grace_move: u8,
    /// The grace note's length as Guitar Pro keeps it: 0 or 1 a 32nd, 2 a 24th, 3 a 16th.
    pub grace_len: u8,
    /// The grace note's dynamic as Guitar Pro numbers it (1 ppp to 8 fff); 0 for the usual.
    pub grace_dyn: u8,
    /// The grace note is dead (muted).
    pub grace_dead: bool,
    /// The line of Guitar Pro's drum tab a drum note sits on, plus one; 0 for the line the table
    /// gives its sound (`drums::tab_line`). A `.gp` file keeps one per note, so a kit can put the
    /// same drum on different lines (`drum-custom-lines.gp`).
    pub drum_line: u8,
}

/// A mix table change on a beat: the settings it sets, each on Guitar Pro's 0 to 15 scale (pan has
/// 8 in the middle), or None where it leaves a setting alone.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Default)]
#[serde(default)]
pub struct MixChange {
    /// The track's volume.
    pub volume: Option<u8>,
    /// Pan: 0 left, 8 middle, 16 right.
    pub pan: Option<u8>,
    /// Chorus.
    pub chorus: Option<u8>,
    /// Reverb.
    pub reverb: Option<u8>,
    /// Phaser.
    pub phaser: Option<u8>,
    /// Tremolo.
    pub tremolo: Option<u8>,
    /// Beats over which the change is reached (0 at once).
    pub over: u8,
}

impl MixChange {
    /// The track's volume (0 to 1) after the change, if it sets one.
    pub fn volume_level(&self) -> Option<f32> {
        self.volume.map(|v| (f32::from(v) / 16.0).clamp(0.0, 1.0))
    }

    /// The track's pan (-1 to 1) after the change, if it sets one.
    pub fn pan_level(&self) -> Option<f32> {
        self.pan
            .map(|p| ((f32::from(p) - 8.0) / 8.0).clamp(-1.0, 1.0))
    }
}

impl Track {
    /// The volume and pan in force at a beat: the track's own, until a mix change on or before it.
    /// A change that takes several beats (`MixChange::over`) moves from the level before it to its
    /// own in even steps, one a beat, and is there `over` beats after the beat it sits on.
    pub fn mix_at(&self, bar: usize, beat: usize) -> (f32, f32) {
        (
            self.mix_level(bar, beat, MixChange::volume_level, self.volume),
            self.mix_level(bar, beat, MixChange::pan_level, self.pan),
        )
    }

    /// The beat before one in the first voice, going back over empty bars.
    fn beat_before(&self, bar: usize, beat: usize) -> Option<(usize, usize)> {
        if beat > 0 {
            return Some((bar, beat - 1));
        }
        (0..bar)
            .rev()
            .find_map(|k| self.bars[k].beats.len().checked_sub(1).map(|j| (k, j)))
    }

    /// One of the two levels (`pick` says which) at a beat; `own` is the track's when no change
    /// sets it.
    fn mix_level(
        &self,
        bar: usize,
        beat: usize,
        pick: fn(&MixChange) -> Option<f32>,
        own: f32,
    ) -> f32 {
        let Some(last) = self.bars.len().checked_sub(1) else {
            return own;
        };
        let bar = bar.min(last);
        let len = self.bars[bar].beats.len();
        let mut at = if len > 0 {
            Some((bar, beat.min(len - 1)))
        } else {
            self.beat_before(bar, 0)
        };
        let mut away = 0usize;
        while let Some((bi, j)) = at {
            if let Some(m) = self.bars[bi].beats[j].fx.mix.as_ref()
                && let Some(target) = pick(m)
            {
                let over = usize::from(m.over);
                if over == 0 || away >= over {
                    return target;
                }
                let Some((pb, pj)) = self.beat_before(bi, j) else {
                    return target;
                };
                let before = self.mix_level(pb, pj, pick, own);
                return before + (target - before) * away as f32 / over as f32;
            }
            away += 1;
            at = self.beat_before(bi, j);
        }
        own
    }
}

/// Further beat marks from the edition palette.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Default)]
#[serde(default)]
pub struct BeatFx {
    /// Fades out.
    pub fade_out: bool,
    /// A volume swell.
    pub swell: bool,
    /// Sustain pedal: 0 none, 1 pressed (Ped.), 2 released (*).
    pub pedal: u8,
    /// Wah-wah: 0 none, 1 open, 2 closed.
    pub wah: u8,
    /// Arpeggio: 0 none, 1 downwards, 2 upwards.
    pub arpeggio: u8,
    /// A rasgueado.
    pub rasgueado: bool,
    /// Golpe: 0 none, 1 finger, 2 thumb.
    pub golpe: u8,
    /// Pick scrape: 0 none, 1 upwards, 2 downwards.
    pub scrape: u8,
    /// A dead slap.
    pub dead_slap: bool,
    /// Arpeggio duration, counted 480 to the quarter note as Guitar Pro does
    /// (0 = the usual quarter note).
    pub arp_len: u16,
    /// How far the arpeggio falls on time instead of starting on it: 0 starts
    /// on the beat (the usual), 1 ends on the beat.
    pub arp_falls: f32,
    /// A whammy bar effect.
    pub whammy: bool,
    /// Its exact shape, as Guitar Pro keeps it (how far along the beat, 0 to `BEND_LENGTH`, and how
    /// far the bar goes, 25 to a quarter tone, below zero for a dive). Empty for the usual dip
    /// of a whole tone and back, which `whammy` alone says.
    pub whammy_points: Vec<(u8, i16)>,
    /// Bridge vibrato: 0 none, 1 slight, 2 wide.
    pub bridge_vibrato: u8,
    /// Grace notes of this beat are played on the beat.
    pub grace_on_beat: bool,
    /// A change to the track's volume, pan and effects from this beat on (Guitar Pro's mix table).
    pub mix: Option<MixChange>,
    /// The track changes to this sound of its own as this beat begins, part-way through a bar (a
    /// change on a bar's first beat is the bar's `sound`; see `sounds.rs`).
    pub sound: Option<u8>,
    /// How many ticks into this beat the change in `sound` is, when it falls between this voice's
    /// beats (a second voice has a beat there); 0 for one on the beat.
    pub sound_offset: u16,
    /// Shown as slash notation.
    pub slash: bool,
    /// Barre on this fret (0 none); `half` for a half barre.
    pub barre: u8,
    /// The barre is a half barre.
    pub barre_half: bool,
    /// Shows the time elapsed since the start of the song.
    pub timer: bool,
    /// Stem direction: 0 automatic, 1 up, 2 down.
    pub stem: u8,
    /// Beaming: 0 automatic, 1 force a beam to the previous beat, 2 break the
    /// beam before this beat, 3 break the secondary beams before it.
    pub beam: u8,
    /// The pickup volume this beat is played with, 0 to 1 (None is the usual 0.5), as Guitar Pro
    /// keeps it for each beat. Kept and saved, not heard.
    pub pickup_volume: Option<f32>,
    /// The pickup tone, 0 to 1 (None is the usual 0.5). Kept and saved, not heard.
    pub pickup_tone: Option<f32>,
    /// Groups of the same tuplets are forced together.
    pub force_group: bool,
}

/// A barre on a chord diagram: across the strings `from` to `to` (0 = the lowest string) at a fret.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct ChordBarre {
    /// The fret it lies across.
    pub fret: u8,
    /// The lowest string it covers.
    pub from: u8,
    /// The highest string it covers.
    pub to: u8,
}

/// What a chord diagram shows besides which frets are pressed, as Guitar Pro keeps it.
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ChordLook {
    /// The fret the diagram starts at (0 = work it out from the frets).
    pub first_fret: u8,
    /// The barres drawn across it.
    pub barres: Vec<ChordBarre>,
    /// The finger on each string from the lowest: 0 thumb, 1 to 4 the fingers, -1 none. Empty when
    /// the file gave none.
    pub fingers: Vec<i8>,
    /// Whether the fingers are drawn in the dots.
    pub show_fingers: bool,
}

impl ChordLook {
    /// Whether it says nothing (what a chord has when nobody chose a look for it).
    pub fn is_plain(&self) -> bool {
        *self == ChordLook::default()
    }
}

/// The length of a bend's timeline: Guitar Pro divides a note into 60 parts.
pub const BEND_LENGTH: u8 = 60;

/// How many points of a custom bend the player follows: as many as the curve window lets a person
/// draw (`MAX_POINTS` in `curveedit.rs`).
pub const BEND_PLAYED: usize = 16;

/// A bend's points as the player follows them: (fraction of the note, semitones), at most
/// `BEND_PLAYED` of them, so it can be copied without allocating.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BendCurve {
    n: usize,
    pts: [(f32, f32); BEND_PLAYED],
}

impl BendCurve {
    /// The curve through points of (how far along, how high): None for fewer than two. Past
    /// `BEND_PLAYED` points the first and last are kept and the rest spread.
    pub fn of(pts: &[(u8, i16)]) -> Option<BendCurve> {
        if pts.len() < 2 {
            return None;
        }
        let mut out = BendCurve {
            n: 0,
            pts: [(0.0, 0.0); BEND_PLAYED],
        };
        let n = pts.len().min(BEND_PLAYED);
        for (i, slot) in out.pts.iter_mut().enumerate().take(n) {
            let src = if pts.len() <= BEND_PLAYED {
                i
            } else {
                i * (pts.len() - 1) / (BEND_PLAYED - 1)
            };
            let (at, v) = pts[src];
            *slot = (f32::from(at) / f32::from(BEND_LENGTH), f32::from(v) / 50.0);
        }
        out.n = n;
        Some(out)
    }
    /// The points, in order.
    pub fn points(&self) -> &[(f32, f32)] {
        &self.pts[..self.n]
    }
    /// The pitch (semitones) a fraction of the way through the note; the last point holds on.
    pub fn at(&self, frac: f32) -> f32 {
        crate::midimap::curve_at(self.points(), frac)
    }
}

/// A whammy bar as one sounding note follows it. Guitar Pro lays the bar over the whole beat, so
/// a note that is shorter or longer than the beat (staccato, tied on, a tremolo or trill played as
/// several notes) takes the part of the curve that falls within it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WhammyBar {
    /// The bar's points.
    pub curve: BendCurve,
    /// Seconds from the start of the beat to the start of this note.
    pub from: f32,
    /// Seconds the beat lasts, which the whole curve is spread over.
    pub span: f32,
}

impl WhammyBar {
    /// The bar spread over `span` seconds, `from` seconds before the note starts.
    pub fn new(curve: BendCurve, from: f32, span: f32) -> WhammyBar {
        WhammyBar { curve, from, span }
    }
    /// The pitch (semitones) `t` seconds into the note.
    pub fn at(&self, t: f32) -> f32 {
        self.curve.at((self.from + t) / self.span.max(0.01))
    }
}

/// The whammy bar's usual dip: down a whole tone and back.
pub const WHAMMY_DIP: [(u8, i16); 3] = [(0, 0), (30, -100), (60, 0)];

impl BeatFx {
    /// Sets the whammy bar from Guitar Pro's points. A bar that never leaves rest is no whammy
    /// bar effect; the usual dip keeps no points.
    pub fn set_whammy_points(&mut self, points: &[(u8, i16)]) {
        let mut pts: Vec<(u8, i16)> = points
            .iter()
            .map(|&(at, v)| (at.min(BEND_LENGTH), v.clamp(-1200, 1200)))
            .collect();
        pts.sort_by_key(|p| p.0);
        self.whammy = pts.iter().any(|p| p.1 != 0);
        self.whammy_points = if self.whammy && pts != WHAMMY_DIP {
            pts
        } else {
            vec![]
        };
    }

    /// The points the whammy bar is written with: its own, or the usual dip.
    pub fn whammy_shape(&self) -> Vec<(u8, i16)> {
        if self.whammy_points.is_empty() {
            WHAMMY_DIP.to_vec()
        } else {
            self.whammy_points.clone()
        }
    }

    /// The whammy bar as the player follows it; None without one.
    pub fn whammy_curve(&self) -> Option<BendCurve> {
        self.whammy
            .then(|| BendCurve::of(&self.whammy_shape()))
            .flatten()
    }
}

/// Which of the four plain bends a bend's points make, by their heights alone and not their
/// timing: 0 bend, 1 bend and release, 2 pre-bend, 3 pre-bend and release. None for any other
/// shape (bend, release and bend again; a bend by halves).
pub fn plain_bend_kind(points: &[(u8, i16)]) -> Option<u8> {
    let peak = points.iter().map(|p| p.1).max().unwrap_or(0);
    // false is rest pitch, true the peak.
    let mut heights: Vec<bool> = vec![];
    for p in points {
        if p.1 != peak && p.1 != 0 {
            return None;
        }
        let high = p.1 == peak;
        if heights.last() != Some(&high) {
            heights.push(high);
        }
    }
    match heights.as_slice() {
        [false, true] => Some(0),
        [false, true, false] => Some(1),
        [true] => Some(2),
        [true, false] => Some(3),
        _ => None,
    }
}

/// The points of a plain bend of `bend` quarter tones: it reaches its height, or goes back from it,
/// by the middle of the note.
pub fn plain_bend_points(bend: u8, kind: u8) -> Vec<(u8, i16)> {
    let v = i16::from(bend) * 25;
    match kind {
        1 => vec![(0, 0), (30, v), (60, 0)],
        2 => vec![(0, v), (60, v)],
        3 => vec![(0, v), (30, 0), (60, 0)],
        _ => vec![(0, 0), (30, v), (60, v)],
    }
}

impl Note {
    /// Sets a bend from Guitar Pro's points (see `bend_points`). `bend` and `bend_kind` follow
    /// from them. The points are dropped when they are just a plain bend as the player makes it.
    pub fn set_bend_points(&mut self, points: &[(u8, i16)]) {
        let mut pts: Vec<(u8, i16)> = points
            .iter()
            .map(|&(at, v)| (at.min(BEND_LENGTH), v.clamp(-600, 600)))
            .collect();
        pts.sort_by_key(|p| p.0);
        let peak = pts.iter().map(|p| p.1).max().unwrap_or(0).max(0);
        self.bend = u8::try_from((peak + 12) / 25).unwrap_or(0).min(12);
        self.bend_points.clear();
        if self.bend == 0 || pts.len() < 2 {
            return;
        }
        self.bend_kind = plain_bend_kind(&pts).unwrap_or_else(|| {
            let starts_bent = pts.first().is_some_and(|p| p.1 > 0);
            let ends_low = pts.last().is_some_and(|p| p.1 < peak);
            match (starts_bent, ends_low) {
                (false, false) => 0,
                (false, true) => 1,
                (true, false) => 2,
                (true, true) => 3,
            }
        });
        if pts != plain_bend_points(self.bend, self.bend_kind) {
            self.bend_points = pts;
        }
    }

    /// Whether the bend is none of the four plain ones, which are drawn as a curved arrow.
    pub fn has_own_shape(&self) -> bool {
        self.bend > 0
            && !self.bend_points.is_empty()
            && plain_bend_kind(&self.bend_points).is_none()
    }

    /// The points a bend is written with: its own when it has them, otherwise those of its
    /// `bend` and `bend_kind`.
    pub fn bend_shape(&self) -> Vec<(u8, i16)> {
        if self.bend_points.is_empty() {
            plain_bend_points(self.bend, self.bend_kind)
        } else {
            self.bend_points.clone()
        }
    }

    /// A custom bend as the player follows it; None for a plain one.
    pub fn bend_curve(&self) -> Option<BendCurve> {
        BendCurve::of(&self.bend_points)
    }

    /// A plain note on a string and fret.
    pub fn new(string: u8, fret: u8) -> Note {
        Note {
            string,
            fret,
            ..Default::default()
        }
    }
}

/// The notes struck together (or a rest), how long they last and the marks over them.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Beat {
    /// Its note value.
    pub dur: Dur,
    /// Whether it is dotted.
    pub dotted: bool,
    /// 0 = none, otherwise e.g. 3 for triplets.
    pub tuplet: u8,
    /// The notes struck together; none for a rest.
    pub notes: Vec<Note>,
    /// Text written above it.
    pub text: Option<String>,
    /// The chord's name.
    pub chord: Option<String>,
    /// The strum or brush stroke.
    pub stroke: Stroke,
    /// How loud it is.
    pub dynamic: Dynamic,
    /// Whether it is double dotted.
    pub double_dot: bool,
    /// Held with a fermata.
    pub fermata: bool,
    /// How long the fermata holds, as Guitar Pro 8 writes it: 0 is a short one, about 0.5 a medium one
    /// and 1 a long one. Its sign follows from it (`fermata_kind`). Only used while `fermata` is set.
    pub fermata_len: f32,
    /// A crescendo or diminuendo.
    pub hairpin: Hairpin,
    /// The syllable sung on it.
    pub lyric: Option<String>,
    /// Show a chord diagram (made from this beat's notes) above the staff.
    pub chord_diagram: bool,
    /// The fingering the chord's diagram shows (frets from the lowest string, -1 = not
    /// played), when it was chosen in the Chord window rather than made from the notes.
    pub chord_frets: Option<[i8; 6]>,
    /// How that diagram is laid out beyond its frets: where it starts, its barres and fingers.
    pub chord_look: ChordLook,
    /// The chord's name is left off the score (its diagram still shows).
    pub chord_name_hidden: bool,
    /// The pick stroke.
    pub pick: PickStroke,
    /// Tremolo picking.
    pub tremolo: bool,
    /// Tapping, slapping or popping.
    pub technique: Technique,
    /// Fades in.
    pub fade_in: bool,
    /// Written an octave (or two) higher/lower: -2, -1, 0, 1, 2.
    pub ottava: i8,
    /// The palette's further beat marks.
    pub fx: BeatFx,
}

impl Default for Beat {
    fn default() -> Self {
        Beat::rest(Dur::Quarter)
    }
}

/// How many plain notes a tuplet of `n` notes takes the time of (a triplet is 3 in the time of 2),
/// or 0 when `n` isn't a tuplet. These are Guitar Pro's: 2 to 13.
pub fn tuplet_time(n: u8) -> u32 {
    match n {
        2 | 4 => 3,
        3 => 2,
        5..=7 => 4,
        8 => 6,
        9..=13 => 8,
        _ => 0,
    }
}

impl Beat {
    /// The length of a medium fermata, which is what a new one gets.
    pub const FERMATA_MEDIUM: f32 = 0.5;

    /// The fermata's sign, from its length: 0 medium (round), 1 short (angular), 2 long (square).
    pub fn fermata_kind(&self) -> u8 {
        match self.fermata_len {
            l if l < 0.25 => 1,
            l if l > 0.75 => 2,
            _ => 0,
        }
    }

    /// A rest of this length.
    pub fn rest(dur: Dur) -> Beat {
        Beat {
            dur,
            dotted: false,
            tuplet: 0,
            notes: vec![],
            text: None,
            chord: None,
            stroke: Stroke::None,
            dynamic: Dynamic::Mf,
            double_dot: false,
            fermata: false,
            fermata_len: Beat::FERMATA_MEDIUM,
            hairpin: Hairpin::None,
            lyric: None,
            chord_diagram: false,
            chord_frets: None,
            chord_look: ChordLook::default(),
            chord_name_hidden: false,
            pick: PickStroke::None,
            tremolo: false,
            technique: Technique::None,
            fade_in: false,
            ottava: 0,
            fx: BeatFx::default(),
        }
    }
    /// Whether a chord diagram is drawn for this beat: asked for, and there is something to draw
    /// (the beat's notes, or a fingering chosen for the chord).
    pub fn has_diagram(&self) -> bool {
        self.chord_diagram && (!self.is_rest() || self.chord_frets.is_some())
    }

    /// What a chord diagram shows, by string number (0 = the highest string): the chosen
    /// fingering for a six-string track, otherwise the beat's notes. None = not played.
    pub fn diagram_frets(&self, strings: usize) -> Vec<Option<u8>> {
        let mut out = vec![None; strings];
        match self.chord_frets {
            Some(f) if strings == 6 => {
                for (i, &v) in f.iter().enumerate() {
                    if v >= 0 {
                        out[5 - i] = Some(v as u8);
                    }
                }
            }
            _ => {
                for n in &self.notes {
                    let s = n.string as usize;
                    if s < strings && out[s].is_none() {
                        out[s] = Some(n.fret);
                    }
                }
            }
        }
        out
    }

    /// Whether the beat has no notes.
    pub fn is_rest(&self) -> bool {
        self.notes.is_empty()
    }
    /// Its length in ticks, with dots and tuplet.
    pub fn ticks(&self) -> u32 {
        let mut t = self.dur.ticks();
        if self.double_dot {
            t = t * 7 / 4;
        } else if self.dotted {
            t = t * 3 / 2;
        }
        match tuplet_time(self.tuplet) {
            0 => t,
            time => t * time / self.tuplet as u32,
        }
    }
    /// The note on a string.
    pub fn note_on(&self, string: u8) -> Option<&Note> {
        self.notes.iter().find(|n| n.string == string)
    }
    /// The note on a string, to change it.
    pub fn note_on_mut(&mut self, string: u8) -> Option<&mut Note> {
        self.notes.iter_mut().find(|n| n.string == string)
    }
}

/// Number of voices that can be chosen and edited.
pub const VOICES: usize = 4;

/// Number of voices a bar can hold. A grand staff from Guitar Pro can have four on each staff;
/// those past the first `VOICES` are played, drawn and saved, but not chosen for editing.
/// Whatever reads a bar's content goes through all of them.
pub const STORED_VOICES: usize = 8;

static NO_BEATS: Vec<Beat> = Vec::new();

fn voices_unused(v: &[Vec<Beat>]) -> bool {
    v.iter().all(|x| x.iter().all(|b| b.is_rest()))
}

/// A bar's error: its notes don't add up to its length.
pub const ERR_LENGTH: u8 = 1;
/// A bar's error: a note is outside the instrument's range.
pub const ERR_RANGE: u8 = 2;
/// A bar's error: a tuplet is incomplete.
pub const ERR_TUPLET: u8 = 4;
/// A bar's error: a hammer-on or pull-off with nowhere to go.
pub const ERR_HOPO: u8 = 8;
/// A bar's error: a note that can't be reached.
pub const ERR_UNREACHABLE: u8 = 16;

/// One track's part of a bar. (What all tracks share is in `MasterBar`.)
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Bar {
    /// Voice 1.
    pub beats: Vec<Beat>,
    /// Voices 2, 3 and 4 (a single whole rest when unused), and after them any further ones
    /// of a grand staff (see `STORED_VOICES`).
    #[serde(default, skip_serializing_if = "voices_unused")]
    pub voices: Vec<Vec<Beat>>,
    /// A repeat sign standing for the previous bar or two bars.
    #[serde(default)]
    pub simile: Simile,
    /// How this bar is laid out when its track is shown alone, where that differs from the full
    /// score's (Design mode). All of a track's bars have one, or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<BarLayout>,
    /// The clef from this bar's first note, where it isn't the instrument's usual one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clef: Option<BarClef>,
    /// The track changes to this sound of its own as the bar begins (see `sounds.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<u8>,
    /// What the bar holds in the Guitar Pro file it was read from that the app doesn't use, to be
    /// written back (see `gpkeep` in `adua-formats`). It moves with the bar.
    #[serde(skip)]
    pub kept: Option<crate::kept::Kept>,
}

impl Bar {
    /// A bar with these beats in its first voice.
    pub fn new(beats: Vec<Beat>) -> Bar {
        Bar {
            beats,
            simile: Simile::None,
            layout: None,
            clef: None,
            voices: vec![],
            sound: None,
            kept: None,
        }
    }
    /// A bar holding a whole rest.
    pub fn empty() -> Bar {
        Bar::new(vec![Beat::rest(Dur::Whole)])
    }
    /// The length of the first voice in ticks.
    pub fn ticks(&self) -> u32 {
        self.beats.iter().map(|b| b.ticks()).sum()
    }
    /// True when no voice has any notes.
    pub fn is_empty(&self) -> bool {
        (0..STORED_VOICES).all(|v| self.voice(v).iter().all(|b| b.is_rest()))
    }
    /// The beats of a voice (0 = voice 1).
    pub fn voice(&self, v: usize) -> &Vec<Beat> {
        if v == 0 {
            &self.beats
        } else {
            self.voices.get(v - 1).unwrap_or(&NO_BEATS)
        }
    }
    /// The length of voice `v` in ticks.
    pub fn voice_ticks(&self, v: usize) -> u32 {
        self.voice(v).iter().map(|b| b.ticks()).sum()
    }
    /// A voice is used when it has notes.
    pub fn voice_used(&self, v: usize) -> bool {
        self.voice(v).iter().any(|b| !b.is_rest())
    }
    /// A voice that is filled but doesn't add up to the bar's length.
    pub fn wrong_length(&self, need: u32) -> bool {
        (0..STORED_VOICES).any(|v| {
            let b = self.voice(v);
            let placeholder = b.len() == 1 && b[0].is_rest();
            !placeholder
                && !b.is_empty()
                && self.voice_ticks(v) != need
                && (v == 0 || self.voice_used(v))
        })
    }
    /// Voices whose length doesn't match the bar: (voice, ticks too many (+) or too few (-)).
    pub fn length_errors(&self, need: u32) -> Vec<(usize, i64)> {
        (0..STORED_VOICES)
            .filter(|&v| {
                let b = self.voice(v);
                let placeholder = b.len() == 1 && b[0].is_rest();
                !placeholder
                    && !b.is_empty()
                    && self.voice_ticks(v) != need
                    && (v == 0 || self.voice_used(v))
            })
            .map(|v| (v, self.voice_ticks(v) as i64 - need as i64))
            .collect()
    }
    /// Mistakes other than length, as a bit set of `ERR_*`: a fret beyond the neck, a tuplet
    /// group that isn't complete, a hammer-on / pull-off with no note on the same string after it to slur to.
    pub fn note_errors(&self, frets: u8) -> u8 {
        let mut e = 0;
        for v in 0..STORED_VOICES {
            let beats = self.voice(v);
            let mut run = 0usize;
            for (i, b) in beats.iter().enumerate() {
                if b.notes.iter().any(|n| n.fret > frets) {
                    e |= ERR_RANGE;
                }
                let same = b.tuplet > 1 && i > 0 && beats[i - 1].tuplet == b.tuplet;
                if b.tuplet > 1 {
                    run = if same { run + 1 } else { 1 };
                    let ends = beats.get(i + 1).is_none_or(|n| n.tuplet != b.tuplet);
                    if ends && !run.is_multiple_of(b.tuplet as usize) {
                        e |= ERR_TUPLET;
                    }
                }
                // The flag sits on the note the slur starts from, so the next beat (when it is in
                // this bar) must have a note on the same string to slur to.
                if let Some(next) = beats.get(i + 1)
                    && b.notes
                        .iter()
                        .any(|n| n.hammer && !next.notes.iter().any(|p| p.string == n.string))
                {
                    e |= ERR_HOPO;
                }
            }
        }
        e
    }
    /// Fills the unused voices with a whole rest each.
    pub fn pad_voices(&mut self) {
        while self.voices.len() < VOICES - 1 {
            self.voices.push(vec![]);
        }
        for v in &mut self.voices {
            if v.is_empty() {
                v.push(Beat::rest(Dur::Whole));
            }
        }
    }
    /// Pads the voices, with places up to voice `v`.
    fn make_room(&mut self, v: usize) {
        while self.voices.len() < v {
            self.voices.push(vec![]);
        }
        self.pad_voices();
    }
    /// Exchanges the first voice with voice `v`, which isn't the first.
    fn swap_with_first(&mut self, v: usize) {
        self.make_room(v);
        std::mem::swap(&mut self.beats, &mut self.voices[v - 1]);
    }
    /// The beats of a voice, for changing (voices are padded first).
    pub fn voice_mut(&mut self, v: usize) -> &mut Vec<Beat> {
        if v == 0 {
            &mut self.beats
        } else {
            self.make_room(v);
            &mut self.voices[v - 1]
        }
    }

    /// Tick where beat `j` of voice `v` starts.
    pub fn beat_start(&self, v: usize, j: usize) -> u32 {
        self.voice(v).iter().take(j).map(|b| b.ticks()).sum()
    }

    /// Puts notes into voice `v` at tick `t`, fitting them into that voice's rhythm:
    /// into a beat starting there, or by splitting a rest. `src` gives the note's
    /// rhythm and beat settings. Returns false if a note is already playing there.
    pub fn put_notes(
        &mut self,
        v: usize,
        t: u32,
        src: &Beat,
        notes: &[Note],
        bar_len: u32,
    ) -> bool {
        let list = self.voice_mut(v);
        // An unused voice is one long rest filling the bar.
        if list.iter().all(|b| b.is_rest()) {
            *list = rests_for(bar_len);
        }
        let mut start = 0u32;
        let mut k = 0usize;
        while k < list.len() && start + list[k].ticks() <= t {
            start += list[k].ticks();
            k += 1;
        }
        if k == list.len() {
            // Past the end: pad with rests, then the note.
            if t > start {
                list.extend(rests_for(t - start));
            }
            let mut b = src.clone();
            b.notes = notes.to_vec();
            list.push(b);
            return true;
        }
        if start == t && !list[k].is_rest() {
            // Join an existing beat if the strings are free.
            if notes.iter().any(|n| list[k].note_on(n.string).is_some()) {
                return false;
            }
            list[k].notes.extend(notes.iter().cloned());
            list[k].notes.sort_by_key(|n| n.string);
            return true;
        }
        if !list[k].is_rest() {
            return false;
        }
        // Split the rest: [start, t) rest, the note, then the remaining rest.
        let rest_len = list[k].ticks();
        let space = start + rest_len - t;
        let mut new_beats = rests_for(t - start);
        let mut b = src.clone();
        b.notes = notes.to_vec();
        let used = if b.ticks() <= space {
            b.ticks()
        } else {
            let (d, dot) = split_ticks(space)
                .first()
                .copied()
                .unwrap_or((Dur::SixtyFourth, false));
            b.dur = d;
            b.dotted = dot;
            b.double_dot = false;
            b.tuplet = 0;
            b.ticks()
        };
        new_beats.push(b);
        new_beats.extend(rests_for(space - used));
        list.splice(k..k + 1, new_beats);
        true
    }

    /// Every beat of every voice.
    pub fn all_beats_mut(&mut self) -> impl Iterator<Item = &mut Beat> {
        self.beats
            .iter_mut()
            .chain(self.voices.iter_mut().flatten())
    }
}

/// How a bar is laid out in one view of the score (Design mode): where lines break, how wide
/// the bar is and where its beats sit. The full score's is kept on the `MasterBar` (as its
/// flat fields); a track shown alone may have a layout of its own, on its `Bar`.
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq)]
#[serde(default)]
pub struct BarLayout {
    /// Start a new line of music after this bar.
    pub line_break: bool,
    /// Keep the next bar on this line (see `MasterBar::line_join`).
    pub line_join: bool,
    /// The bar's width in millimetres of the printed page (0: not set).
    pub width_mm: f32,
    /// The bar's triangle was dragged.
    pub width_by_hand: bool,
    /// Beats placed by hand: the tick and the place (see `MasterBar::beat_pos`).
    pub beat_pos: Vec<(u32, f32)>,
}

/// Which view of the score is laid out: all the tracks shown together, or one track on its own.
/// Guitar Pro keeps a layout for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// The full score.
    #[default]
    Full,
    /// This track alone.
    Track(usize),
}

/// The view being shown. It isn't part of the song: songs compare equal whatever it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct ShownView(pub View);

impl PartialEq for ShownView {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// What every track shares in a bar: time and key signatures, repeats, sections and the like.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct MasterBar {
    /// The time signature's upper number.
    pub num: u8,
    /// The time signature's lower number.
    pub den: u8,
    /// A repeat starts here.
    pub repeat_open: bool,
    /// Number of times to play when closing a repeat (0 = no repeat sign).
    pub repeat_close: u8,
    /// The name of the section starting here.
    pub marker: Option<String>,
    /// A tempo set at this bar, in quarter notes a minute.
    pub tempo: Option<u32>,
    /// The tempo changes gradually from this bar's tempo point to the next one.
    pub tempo_ramp: bool,
    /// Key signature: number of sharps (positive) or flats (negative).
    pub key: i8,
    /// The key is minor (only changes its name).
    pub key_minor: bool,
    /// Played with a triplet feel.
    pub triplet_feel: bool,
    /// Ends with a double bar line.
    pub double_bar: bool,
    /// Alternate endings as bits: 1 = first time, 2 = second time, ...
    pub endings: u8,
    /// Start a new line of music after this bar.
    pub line_break: bool,
    /// Keep the next bar on this line even where it would not fit at its natural width (Design
    /// mode's "+" bars on a line). `line_break` wins if both are set.
    pub line_join: bool,
    /// How wide the bar is drawn compared with its natural width (Design mode); 1.0 is natural.
    /// Only the proportions on a line matter: the line is always filled.
    pub stretch: f32,
    /// Beats moved sideways in Design mode: the tick where the beat starts in the bar and how far
    /// it moved to the right (negative: left), in the layout's units at zoom 1. A beat is a column
    /// of the bar shared by all tracks, so every track's beat at that tick moves. Sorted by tick.
    pub beat_shift: Vec<(u32, f32)>,
    /// The bar's width on its line, in millimetres of the printed page, as Guitar Pro keeps it (0:
    /// not set). A line uses its widths when every bar on it has one; `stretch` is how Adua 0.23.0
    /// kept widths and is still read.
    pub width_mm: f32,
    /// This bar's triangle was dragged (Guitar Pro marks it apart from bars that only gave or
    /// took room).
    pub width_by_hand: bool,
    /// Beats placed by hand, as Guitar Pro keeps them: the tick where the beat starts in the bar
    /// and its place, 0 at the bar's first beat and 1 at the end of its beats. Sorted by tick.
    /// `beat_shift` is how Adua 0.23.0 kept this and is still read.
    pub beat_pos: Vec<(u32, f32)>,
    /// Direction target at the start of this bar.
    pub direction_target: DirTarget,
    /// Direction jump at the end of this bar.
    pub direction_jump: DirJump,
    /// Free time: played without following the tempo (dotted bar lines).
    pub free_time: bool,
    /// A pickup bar, which may be short. Read from Guitar Pro files and written back while it is
    /// the first bar.
    pub pickup: bool,
    /// What the bar holds in the Guitar Pro file it was read from that the app doesn't use, to be
    /// written back (see `gpkeep` in `adua-formats`). It moves with the bar.
    #[serde(skip)]
    pub kept: Option<crate::kept::Kept>,
}

impl Default for MasterBar {
    fn default() -> Self {
        MasterBar {
            num: 4,
            den: 4,
            repeat_open: false,
            repeat_close: 0,
            marker: None,
            tempo: None,
            tempo_ramp: false,
            key: 0,
            key_minor: false,
            triplet_feel: false,
            double_bar: false,
            endings: 0,
            line_break: false,
            line_join: false,
            stretch: 1.0,
            beat_shift: vec![],
            width_mm: 0.0,
            width_by_hand: false,
            beat_pos: vec![],
            direction_target: DirTarget::None,
            direction_jump: DirJump::None,
            free_time: false,
            pickup: false,
            kept: None,
        }
    }
}

impl MasterBar {
    /// How far the beat starting at `tick` was moved in Design mode (0 when it wasn't).
    pub fn shift_at(&self, tick: u32) -> f32 {
        self.beat_shift
            .iter()
            .find(|s| s.0 == tick)
            .map_or(0.0, |s| s.1)
    }

    /// Sets how far the beat at `tick` is moved; a move of next to nothing puts it back.
    pub fn set_shift(&mut self, tick: u32, by: f32) {
        self.beat_shift.retain(|s| s.0 != tick);
        if by.abs() >= 0.01 {
            self.beat_shift.push((tick, by));
            self.beat_shift.sort_by_key(|s| s.0);
        }
    }

    /// Where the beat starting at `tick` was placed by hand, if it was.
    pub fn place_at(&self, tick: u32) -> Option<f32> {
        self.beat_pos.iter().find(|s| s.0 == tick).map(|s| s.1)
    }

    /// Places the beat at `tick` by hand (see `beat_pos`).
    pub fn set_place(&mut self, tick: u32, at: f32) {
        self.beat_pos.retain(|s| s.0 != tick);
        self.beat_pos.push((tick, at));
        self.beat_pos.sort_by_key(|s| s.0);
        self.set_shift(tick, 0.0);
    }

    /// This bar's layout for the full score.
    pub fn layout(&self) -> BarLayout {
        BarLayout {
            line_break: self.line_break,
            line_join: self.line_join,
            width_mm: self.width_mm,
            width_by_hand: self.width_by_hand,
            beat_pos: self.beat_pos.clone(),
        }
    }

    /// Takes away every width and beat place given in Design mode.
    pub fn reset_spacing(&mut self) {
        self.stretch = 1.0;
        self.width_mm = 0.0;
        self.width_by_hand = false;
        self.beat_shift.clear();
        self.beat_pos.clear();
    }

    /// The bar's length in ticks by its time signature.
    pub fn ticks(&self) -> u32 {
        self.num as u32 * (QUARTER * 4 / self.den.max(1) as u32)
    }
}

/// The family of a track's instrument. It decides which staves the track can
/// show: only stringed instruments have tablature, keyboards can use a grand
/// staff, and drums use the percussion staff.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InstrumentType {
    /// Stringed instruments.
    Stringed,
    /// Keyboards.
    Keyboard,
    /// Voices.
    Vocal,
    /// Orchestral instruments.
    Orchestra,
    /// Drums.
    Drums,
}

impl InstrumentType {
    /// Every type of instrument.
    pub const ALL: [InstrumentType; 5] = [
        InstrumentType::Stringed,
        InstrumentType::Keyboard,
        InstrumentType::Vocal,
        InstrumentType::Orchestra,
        InstrumentType::Drums,
    ];
    /// The type's name.
    pub fn name(self) -> &'static str {
        match self {
            InstrumentType::Stringed => "Stringed",
            InstrumentType::Keyboard => "Keyboards",
            InstrumentType::Vocal => "Vocals",
            InstrumentType::Orchestra => "Orchestra",
            InstrumentType::Drums => "Drums",
        }
    }
    /// The instruments of this type.
    pub fn instruments(self) -> Vec<Instrument> {
        Instrument::ALL
            .iter()
            .copied()
            .filter(|i| i.kind() == self)
            .collect()
    }
}

/// The clef of a staff. Guitars and basses are written an octave above the sound.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clef {
    /// A treble clef sounding an octave lower, as guitars are written.
    Treble8,
    /// A bass clef sounding an octave lower, as basses are written.
    Bass8,
    /// A treble clef.
    Treble,
    /// A bass clef.
    Bass,
    /// The percussion clef.
    Percussion,
    /// A clef set on a bar: its sign, the instrument's transposition (semitones from sounding
    /// to written) and its octave sign.
    Set {
        /// The clef's sign.
        sign: ClefSign,
        /// Semitones from a sounding note to the written one.
        shift: i8,
        /// The octave sign, as in `BarClef::ottava`.
        ottava: i8,
    },
}

/// The signs a clef can be, named as in a Guitar Pro file by letter and line.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ClefSign {
    /// Treble.
    G2,
    /// Bass.
    F4,
    /// Alto: middle C on the middle line.
    C3,
    /// Tenor: middle C on the second line from the top.
    C4,
}

impl ClefSign {
    /// Every clef sign.
    pub const ALL: [ClefSign; 4] = [ClefSign::G2, ClefSign::F4, ClefSign::C3, ClefSign::C4];

    /// The sign and its line, such as "G2".
    pub fn name(self) -> &'static str {
        match self {
            ClefSign::G2 => "G2",
            ClefSign::F4 => "F4",
            ClefSign::C3 => "C3",
            ClefSign::C4 => "C4",
        }
    }
}

/// A bar's clef where it isn't the instrument's usual one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct BarClef {
    /// The clef's sign.
    pub sign: ClefSign,
    /// The octave sign on the clef: 1 8va, 2 15ma, -1 8vb, -2 15mb, 0 none.
    pub ottava: i8,
}

/// The key signature a part is written in: the song's key moved by the semitones from sounding
/// to written pitch (whole octaves leave it as it is).
pub fn written_key(key: i8, shift: i32) -> i8 {
    if shift.rem_euclid(12) == 0 {
        return key;
    }
    let k = (key as i32 + 7 * shift).rem_euclid(12);
    // Whichever of the two spellings has fewer signs; six goes the way the song's key does.
    num::fit::<i8>(if k > 6 || (k == 6 && key < 0) {
        k - 12
    } else {
        k
    })
}

impl Clef {
    /// Semitones added to the sounding pitch to get the written one.
    pub fn shift(self) -> i32 {
        match self {
            Clef::Treble8 | Clef::Bass8 => 12,
            // Under an 8va the notes are written an octave lower than they sound.
            Clef::Set { shift, ottava, .. } => shift as i32 - 12 * ottava as i32,
            _ => 0,
        }
    }
    /// The sign drawn (drums have their own).
    pub fn sign(self) -> ClefSign {
        match self {
            Clef::Bass | Clef::Bass8 => ClefSign::F4,
            Clef::Set { sign, .. } => sign,
            _ => ClefSign::G2,
        }
    }
    /// Diatonic step number of the bottom line (E4 for treble, G2 for bass).
    pub fn bottom(self) -> i32 {
        match self.sign() {
            ClefSign::G2 => 4 * 7 + 2,
            ClefSign::F4 => 2 * 7 + 4,
            ClefSign::C3 => 3 * 7 + 3,
            ClefSign::C4 => 3 * 7 + 1,
        }
    }
    /// Whether this is a bass (F) clef.
    pub fn is_bass(self) -> bool {
        self.sign() == ClefSign::F4
    }
}

/// The kinds of instrument a track can be.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum Instrument {
    /// Acoustic guitar with steel strings.
    SteelGuitar,
    /// Classical guitar with nylon strings.
    NylonGuitar,
    /// Clean electric guitar.
    CleanGuitar,
    /// Overdriven electric guitar.
    OverdriveGuitar,
    /// Distorted electric guitar.
    DistortionGuitar,
    /// Bass guitar.
    Bass,
    /// Ukulele.
    Ukulele,
    /// Banjo.
    Banjo,
    /// Mandolin.
    Mandolin,
    /// Acoustic piano.
    Piano,
    /// Electric piano.
    ElectricPiano,
    /// Organ.
    Organ,
    /// Synthesizer.
    Synth,
    /// Lead voice.
    LeadVocals,
    /// Choir.
    Choir,
    /// Violin.
    Violin,
    /// Cello.
    Cello,
    /// String ensemble.
    Strings,
    /// Trumpet.
    Trumpet,
    /// Saxophone.
    Saxophone,
    /// Flute.
    Flute,
    /// Drum kit.
    Drums,
}

impl Instrument {
    /// Every instrument.
    pub const ALL: [Instrument; 22] = [
        Instrument::SteelGuitar,
        Instrument::NylonGuitar,
        Instrument::CleanGuitar,
        Instrument::OverdriveGuitar,
        Instrument::DistortionGuitar,
        Instrument::Bass,
        Instrument::Ukulele,
        Instrument::Banjo,
        Instrument::Mandolin,
        Instrument::Piano,
        Instrument::ElectricPiano,
        Instrument::Organ,
        Instrument::Synth,
        Instrument::LeadVocals,
        Instrument::Choir,
        Instrument::Violin,
        Instrument::Cello,
        Instrument::Strings,
        Instrument::Trumpet,
        Instrument::Saxophone,
        Instrument::Flute,
        Instrument::Drums,
    ];
    /// The instrument's name.
    pub fn name(self) -> &'static str {
        match self {
            Instrument::SteelGuitar => "Acoustic Steel Guitar",
            Instrument::NylonGuitar => "Classical Nylon Guitar",
            Instrument::CleanGuitar => "Electric Guitar (clean)",
            Instrument::OverdriveGuitar => "Electric Guitar (overdrive)",
            Instrument::DistortionGuitar => "Electric Guitar (distortion)",
            Instrument::Bass => "Electric Bass",
            Instrument::Ukulele => "Ukulele",
            Instrument::Banjo => "Banjo",
            Instrument::Mandolin => "Mandolin",
            Instrument::Piano => "Grand Piano",
            Instrument::ElectricPiano => "Electric Piano",
            Instrument::Organ => "Organ",
            Instrument::Synth => "Synth Lead",
            Instrument::LeadVocals => "Lead Vocals",
            Instrument::Choir => "Choir",
            Instrument::Violin => "Violin",
            Instrument::Cello => "Cello",
            Instrument::Strings => "String Ensemble",
            Instrument::Trumpet => "Trumpet",
            Instrument::Saxophone => "Saxophone",
            Instrument::Flute => "Flute",
            Instrument::Drums => "Drum Kit",
        }
    }
    /// The type it belongs to.
    pub fn kind(self) -> InstrumentType {
        use Instrument::*;
        match self {
            SteelGuitar | NylonGuitar | CleanGuitar | OverdriveGuitar | DistortionGuitar | Bass
            | Ukulele | Banjo | Mandolin => InstrumentType::Stringed,
            Piano | ElectricPiano | Organ | Synth => InstrumentType::Keyboard,
            LeadVocals | Choir => InstrumentType::Vocal,
            Violin | Cello | Strings | Trumpet | Saxophone | Flute => InstrumentType::Orchestra,
            Drums => InstrumentType::Drums,
        }
    }
    /// Its usual General MIDI program, counted from 0.
    pub fn midi_program(self) -> u8 {
        use Instrument::*;
        match self {
            SteelGuitar => 25,
            NylonGuitar => 24,
            CleanGuitar => 27,
            OverdriveGuitar => 29,
            DistortionGuitar => 30,
            Bass => 33,
            Ukulele => 24,
            Banjo => 105,
            // General MIDI has no mandolin: a device plays it as a steel guitar.
            Mandolin => 25,
            Piano => 0,
            ElectricPiano => 4,
            Organ => 16,
            Synth => 80,
            LeadVocals => 53,
            Choir => 52,
            Violin => 40,
            Cello => 42,
            Strings => 48,
            Trumpet => 56,
            Saxophone => 65,
            Flute => 73,
            Drums => 0,
        }
    }
    /// The instrument closest to a General MIDI program.
    pub fn from_midi_program(p: u8) -> Instrument {
        use Instrument::*;
        match p {
            0..=3 | 6..=15 => Piano,
            4 | 5 => ElectricPiano,
            16..=23 => Organ,
            24 => NylonGuitar,
            25 => SteelGuitar,
            26..=28 => CleanGuitar,
            29 => OverdriveGuitar,
            30 | 31 => DistortionGuitar,
            32..=39 => Bass,
            40 | 41 => Violin,
            42 | 43 => Cello,
            44..=51 => Strings,
            52 => Choir,
            53 | 54 | 85 => LeadVocals,
            56..=63 => Trumpet,
            64..=71 => Saxophone,
            72..=79 => Flute,
            80..=84 | 86..=103 => Synth,
            105 | 106 => Banjo,
            _ => SteelGuitar,
        }
    }
    /// Whether it is a bass.
    pub fn is_bass(self) -> bool {
        matches!(self, Instrument::Bass)
    }
    /// Whether it is a stringed instrument.
    pub fn has_strings_kind(self) -> bool {
        self.kind() == InstrumentType::Stringed
    }
    /// Clef of the (first) notation staff.
    pub fn clef(self) -> Clef {
        use Instrument::*;
        match self {
            Bass => Clef::Bass8,
            SteelGuitar | NylonGuitar | CleanGuitar | OverdriveGuitar | DistortionGuitar
            | Banjo => Clef::Treble8,
            Cello => Clef::Bass,
            Drums => Clef::Percussion,
            _ => Clef::Treble,
        }
    }
    /// Instruments without strings keep their notes on "virtual strings" that all
    /// start at pitch 0, so the fret number is the pitch. This many notes can sound together.
    pub fn virtual_strings(self) -> usize {
        match self.kind() {
            InstrumentType::Stringed => 0,
            InstrumentType::Keyboard => 10,
            InstrumentType::Vocal => {
                if self == Instrument::Choir {
                    4
                } else {
                    2
                }
            }
            InstrumentType::Orchestra => {
                if self == Instrument::Strings {
                    6
                } else {
                    2
                }
            }
            InstrumentType::Drums => 8,
        }
    }
    /// Default tuning for a new track of this instrument.
    pub fn default_tuning(self) -> Vec<u8> {
        match self {
            Instrument::Bass => tuning_presets(4)[0].1.clone(),
            Instrument::Ukulele => tuning_presets(4)[2].1.clone(),
            Instrument::Banjo => BANJO.to_vec(),
            // Four courses of two strings, tuned as a violin.
            Instrument::Mandolin => MANDOLIN.to_vec(),
            _ if self.kind() != InstrumentType::Stringed => vec![0; self.virtual_strings()],
            _ => tuning_presets(6)[0].1.clone(),
        }
    }
    /// Highest "fret" for a new track (for instruments without strings, the highest pitch).
    pub fn default_frets(self) -> u8 {
        if self == Instrument::Mandolin {
            20
        } else if self == Instrument::Banjo {
            22
        } else if self.kind() == InstrumentType::Stringed {
            24
        } else {
            127
        }
    }
}

/// Playing styles: the name shown and the name stored in .gp files.
pub const PLAYING_STYLES: [(&str, &str); 5] = [
    ("Default", "Default"),
    ("Pick", "StringedPick"),
    ("Fingers", "StringedFinger"),
    ("Picking", "StringedPicking"),
    ("Bass Slap", "BassSlap"),
];

/// How many lines the drum tab strip has.
pub const DRUM_TAB_LINES: usize = 6;

pub use crate::drums::{
    DrumHead, DrumSign, drum_at_pos, drum_name, drum_sign, drum_sign_below, drum_sound,
    drum_staff_pos,
};

/// Standard guitar tuning, highest string first: E4 B3 G3 D3 A2 E2 (MIDI note numbers).
pub const STANDARD_GUITAR: [u8; 6] = [64, 59, 55, 50, 45, 40];
/// Standard bass tuning, highest string first: G2 D2 A1 E1 (MIDI note numbers).
pub const STANDARD_BASS: [u8; 4] = [43, 38, 33, 28];
/// Standard mandolin tuning, one note a course, highest first: E5 A4 D4 G3.
pub const MANDOLIN: [u8; 4] = [76, 69, 62, 55];
/// Five-string banjo in open G, from the first string: D4 B3 G3 D3, then the short fifth, G4.
pub const BANJO: [u8; 5] = [62, 59, 55, 50, 67];

/// Common tunings: (name, notes from highest string to lowest).
pub fn tuning_presets(strings: usize) -> Vec<(&'static str, Vec<u8>)> {
    match strings {
        4 => vec![
            ("Bass standard (E A D G)", STANDARD_BASS.to_vec()),
            ("Bass drop D", vec![43, 38, 33, 26]),
            ("Ukulele (G C E A)", vec![69, 64, 60, 67]),
            ("Mandolin (G D A E)", MANDOLIN.to_vec()),
        ],
        5 => vec![
            ("5-string bass (B E A D G)", vec![43, 38, 33, 28, 23]),
            ("Banjo open G (G D G B D)", BANJO.to_vec()),
        ],
        7 => vec![("7-string standard", vec![64, 59, 55, 50, 45, 40, 35])],
        _ => vec![
            ("Standard (E A D G B E)", STANDARD_GUITAR.to_vec()),
            ("Drop D", vec![64, 59, 55, 50, 45, 38]),
            ("Half step down", vec![63, 58, 54, 49, 44, 39]),
            ("Open G", vec![62, 59, 55, 50, 43, 38]),
            ("Open D", vec![62, 57, 54, 50, 45, 38]),
            ("DADGAD", vec![62, 57, 55, 50, 45, 38]),
        ],
    }
}

/// The name of a tuning, or its notes when it has no name.
pub fn tuning_name(t: &[u8]) -> String {
    for (name, notes) in tuning_presets(t.len()) {
        if notes == t {
            return name.to_string();
        }
    }
    t.iter()
        .rev()
        .map(|&n| note_name(n))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Seconds as m:ss (rounded down).
pub fn fmt_time(s: f32) -> String {
    format!(
        "{}:{:02}",
        num::whole::<u32>(s / 60.0),
        num::whole::<u32>(s % 60.0)
    )
}

/// The twelve note names, spelled with sharps.
pub const SHARPS: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
/// The twelve note names, spelled with flats.
pub const FLATS: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];

/// A note's name without its octave, using flats or sharps.
pub fn pitch_name(midi: u8, flat: bool) -> &'static str {
    let names = if flat { FLATS } else { SHARPS };
    names[(midi % 12) as usize]
}

/// A note's name without its octave, spelled with sharps.
pub fn note_name(midi: u8) -> String {
    SHARPS[(midi % 12) as usize].to_string()
}

/// A note's name with its octave, such as "E4".
pub fn note_name_oct(midi: u8) -> String {
    format!("{}{}", note_name(midi), midi as i32 / 12 - 1)
}

/// A track's 5-band equalizer, laid out like Guitar Pro 8's track EQ panel.
///
/// Each knob is kept as its position from 0 (fully left) to 1 (fully right), 0.5 being the
/// default, exactly as Guitar Pro stores it; the `*_db`, `*_hz` and `med_q` methods give the
/// real values.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Equalizer {
    /// Whether the equalizer is in use.
    pub on: bool,
    /// Knob positions in panel order: see EQ_KNOBS.
    pub knobs: [f32; 9],
}

impl Default for Equalizer {
    fn default() -> Self {
        Equalizer {
            on: false,
            knobs: [0.5; 9],
        }
    }
}

/// What a knob sets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EqUnit {
    /// Decibels.
    Db,
    /// Hertz.
    Hz,
    /// A band's width (Q).
    Q,
}

/// The nine knobs in panel order (left to right): band, unit, and the range from fully
/// left to fully right, all read from Guitar Pro 8's tooltips. dB knobs: +-15 dB. Hz and Q
/// knobs are logarithmic, their default (0.5) the geometric middle; High Medium's bottom
/// end was worked out from its 3000 Hz default. Q: 0.5 .. 3.0 (default shown as 1.2).
pub const EQ_KNOBS: [(&str, EqUnit, f32, f32); 9] = [
    ("Low", EqUnit::Db, -15.0, 15.0),
    ("Low Medium", EqUnit::Db, -15.0, 15.0),
    ("Low Medium", EqUnit::Hz, 45.0, 3000.0),
    ("Medium", EqUnit::Q, 0.5, 3.0),
    ("Medium", EqUnit::Db, -15.0, 15.0),
    ("Medium", EqUnit::Hz, 45.0, 18000.0),
    ("High Medium", EqUnit::Db, -15.0, 15.0),
    ("High Medium", EqUnit::Hz, 500.0, 18000.0),
    ("High", EqUnit::Db, -15.0, 15.0),
];

/// ESTIMATED, not confirmed: the corner frequencies of the Low and High shelves (Guitar Pro
/// 8 has no Hz knob for them), and the width of the Low Medium and High Medium bands.
pub const EQ_LOW_SHELF_HZ: f32 = 100.0;
/// The corner frequency of the High shelf, in Hz (estimated).
pub const EQ_HIGH_SHELF_HZ: f32 = 8000.0;
/// The width (Q) of the two Medium bands (estimated).
pub const EQ_SIDE_Q: f32 = 1.2;

/// Where each knob sits in Guitar Pro's channel strip: the panel read right to left.
pub const EQ_GPIF_INDEX: [usize; 9] = [8, 6, 7, 5, 3, 4, 1, 2, 0];

/// A knob's real value from its position.
pub fn eq_knob_value(k: usize, v: f32) -> f32 {
    let (_, unit, lo, hi) = EQ_KNOBS[k];
    let v = v.clamp(0.0, 1.0);
    match unit {
        EqUnit::Db => lo + (hi - lo) * v,
        EqUnit::Hz | EqUnit::Q => lo * (hi / lo).powf(v),
    }
}

/// A knob's position for a real value.
pub fn eq_knob_pos(k: usize, x: f32) -> f32 {
    let (_, unit, lo, hi) = EQ_KNOBS[k];
    match unit {
        EqUnit::Db => (x - lo) / (hi - lo),
        EqUnit::Hz | EqUnit::Q => (x.max(1e-3) / lo).ln() / (hi / lo).ln(),
    }
    .clamp(0.0, 1.0)
}

impl Equalizer {
    /// Gains in dB: low, low medium, medium, high medium, high.
    pub fn gains_db(&self) -> [f32; 5] {
        [0, 1, 4, 6, 8].map(|k| eq_knob_value(k, self.knobs[k]))
    }

    /// Sets the five gains (dB), leaving the Hz and Q knobs alone.
    pub fn set_gains_db(&mut self, g: [f32; 5]) {
        for (i, k) in [0, 1, 4, 6, 8].into_iter().enumerate() {
            self.knobs[k] = eq_knob_pos(k, g[i]);
        }
    }

    /// Whether it changes the sound at all.
    pub fn audible(&self) -> bool {
        self.on && self.gains_db().iter().any(|g| g.abs() > 0.05)
    }
}

/// Equalizer presets, Adua's own: the group each is under in the menu (none for "Flat"), its
/// name, and what each knob is set to, in the order and units of `EQ_KNOBS` (dB, Hz or Q).
/// The values are from ordinary mixing practice, not from another program.
#[rustfmt::skip]
pub const EQ_PRESETS: [(&str, &str, [f32; 9]); 25] = [
    ("", "Flat", [0.0, 0.0, 367.0, 1.22, 0.0, 900.0, 0.0, 3000.0, 0.0]),
    ("Acoustic guitar", "Open strum", [-3.0, -3.0, 250.0, 1.0, 0.0, 900.0, 2.0, 3000.0, 3.0]),
    ("Acoustic guitar", "Warm fingerpicking", [1.0, 1.0, 200.0, 1.2, -2.0, 800.0, 1.0, 2500.0, 1.0]),
    ("Acoustic guitar", "Cuts through", [-4.0, -2.0, 300.0, 1.4, 2.0, 1500.0, 4.0, 3500.0, 2.0]),
    ("Clean electric", "Glassy", [-1.0, -3.0, 350.0, 1.2, -2.0, 800.0, 2.0, 3000.0, 4.0]),
    ("Clean electric", "Round jazz", [2.0, 2.0, 250.0, 1.0, 0.0, 900.0, -3.0, 3000.0, -6.0]),
    ("Clean electric", "Funk snap", [-4.0, -2.0, 300.0, 1.2, 1.0, 1200.0, 4.0, 2800.0, 2.0]),
    ("Driven electric", "Crunch body", [-1.0, 2.0, 400.0, 1.0, 3.0, 900.0, 1.0, 2500.0, -2.0]),
    ("Driven electric", "Scooped heavy", [4.0, -2.0, 350.0, 0.8, -6.0, 750.0, 2.0, 3500.0, 2.0]),
    ("Driven electric", "Lead push", [-3.0, 0.0, 400.0, 1.2, 4.0, 1400.0, 2.0, 3000.0, -1.0]),
    ("Bass", "Deep and round", [4.0, 1.0, 100.0, 1.0, -2.0, 600.0, -2.0, 2500.0, -4.0]),
    ("Bass", "Finger growl", [1.0, 2.0, 200.0, 1.4, 3.0, 800.0, 0.0, 2500.0, -1.0]),
    ("Bass", "Slap", [3.0, -3.0, 300.0, 1.0, -3.0, 700.0, 3.0, 3000.0, 3.0]),
    ("Keys", "Clear piano", [-1.0, -2.0, 300.0, 1.0, 0.0, 900.0, 2.0, 3500.0, 2.0]),
    ("Keys", "Soft electric piano", [1.0, 2.0, 250.0, 1.0, 0.0, 900.0, -1.0, 2500.0, -2.0]),
    ("Keys", "Full organ", [1.0, 2.0, 400.0, 0.9, 1.0, 1000.0, 0.0, 3000.0, -1.0]),
    ("Drums", "Punchy kit", [4.0, -3.0, 400.0, 1.2, -1.0, 900.0, 2.0, 4000.0, 3.0]),
    ("Drums", "Old-record kit", [2.0, 2.0, 200.0, 1.0, 0.0, 900.0, -2.0, 4000.0, -5.0]),
    ("Voice and lead", "Clear lead", [-6.0, -2.0, 250.0, 1.2, 1.0, 1200.0, 3.0, 3500.0, 2.0]),
    ("Voice and lead", "Warm backing", [-3.0, 1.0, 250.0, 1.0, -1.0, 900.0, -2.0, 3000.0, 1.0]),
    ("Tone", "Warmer", [3.0, 1.0, 250.0, 1.0, 0.0, 900.0, -1.0, 3000.0, -3.0]),
    ("Tone", "Brighter", [-1.0, 0.0, 367.0, 1.22, 0.0, 900.0, 2.0, 4000.0, 4.0]),
    ("Tone", "Less mud", [0.0, -4.0, 300.0, 1.2, 0.0, 900.0, 0.0, 3000.0, 0.0]),
    ("Tone", "Less harsh", [0.0, 0.0, 367.0, 1.22, 0.0, 900.0, -4.0, 3500.0, -1.0]),
    ("Tone", "Telephone", [-15.0, -9.0, 200.0, 0.5, 6.0, 1500.0, -6.0, 6000.0, -15.0]),
];

/// The equalizer a preset's knob values make, switched on.
pub fn eq_preset(values: [f32; 9]) -> Equalizer {
    let mut knobs = [0.5; 9];
    for (k, (knob, value)) in knobs.iter_mut().zip(values).enumerate() {
        *knob = eq_knob_pos(k, value);
    }
    Equalizer { on: true, knobs }
}

/// A track's MIDI settings, as in Guitar Pro 8. Channels count from 0.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct MidiSetup {
    /// The MIDI port, from 0.
    pub port: u8,
    /// The channel, from 0.
    pub channel: u8,
    /// The second channel, for notes whose pitch moves.
    pub effects: u8,
    /// "Force 11-16": a channel for each string instead of the two.
    pub per_string: bool,
}

/// A track's MIDI sound: the program (from 0), its bank, and the label Guitar Pro shows on the
/// score for it.
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Patch {
    /// The MIDI program, from 0.
    pub program: u8,
    /// The bank's most significant byte.
    pub msb: u8,
    /// The bank's least significant byte.
    pub lsb: u8,
    /// The label shown on the score.
    pub label: String,
}

/// Tells one track from another while the app runs, wherever it is moved: a copy of the song
/// (for undo, or to play it) keeps it, a track made or read anew gets its own. It is not saved,
/// and doesn't count when tracks are compared: ask `same`.
#[derive(Clone, Copy, Debug)]
pub struct TrackId(u64);

impl TrackId {
    /// Whether both are the same track.
    pub fn same(self, other: TrackId) -> bool {
        self.0 == other.0
    }
}

impl Default for TrackId {
    /// One no other track has.
    fn default() -> TrackId {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        TrackId(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

impl PartialEq for TrackId {
    fn eq(&self, _: &TrackId) -> bool {
        true
    }
}

/// One instrument's part: its sound, tuning, mixer settings and bars.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Track {
    /// Which track it is while the app runs; not saved.
    #[serde(skip)]
    pub id: TrackId,
    /// The track's name.
    pub name: String,
    /// The kind of instrument.
    pub instrument: Instrument,
    /// The open strings as MIDI note numbers, highest string first.
    pub tuning: Vec<u8>,
    /// The capo's fret (0 = none).
    pub capo: u8,
    /// How many frets the neck has.
    pub frets: u8,
    /// The track's color: red, green and blue.
    pub color: [u8; 3],
    /// Volume, 0 to 1.
    pub volume: f32,
    /// Pan, from -1 (left) to 1 (right).
    pub pan: f32,
    /// The track's equalizer.
    pub equalizer: Equalizer,
    /// The effect pedals of its first sound, in order (the others' are in `sounds`).
    pub effects: Vec<crate::effects::Effect>,
    /// Muted.
    pub mute: bool,
    /// Soloed.
    pub solo: bool,
    /// Shown in the score.
    pub visible: bool,
    /// Runs of empty bars show as one bar with their number when this track is shown alone
    /// (Bar > Multirest, Ctrl+R).
    pub multirest: bool,
    /// Short name shown beside the staves (empty = made from the name).
    pub short_name: String,
    /// Let every note ring on.
    pub auto_let_ring: bool,
    /// Chord diagrams are left off this track's staff (Guitar Pro's "Show diagrams" switch).
    pub hide_diagrams: bool,
    /// Strum chords slightly, string after string, without a brush sign.
    pub auto_brush: bool,
    /// How the strings are played: see PLAYING_STYLES.
    pub playing_style: u8,
    /// The track's icon (0 = the instrument's usual one).
    pub icon: u8,
    /// Amount of palm muting on every note, 0..1.
    pub palm_mute: f32,
    /// Extra accent on the first beat of each bar, 0..1.
    pub accentuation: f32,
    /// Lyrics text; syllables are spread over the beats with notes.
    pub lyrics: String,
    /// Bar (0-based) where the lyrics start.
    pub lyrics_bar: usize,
    /// Its bars, one for each of the song's.
    pub bars: Vec<Bar>,
    /// Show this track's standard notation staff.
    pub show_std: bool,
    /// Show this track's tablature (stringed instruments only).
    pub show_tab: bool,
    /// Show this track's numbered (jianpu) notation under its other staves.
    pub show_num: bool,
    /// Two staves joined by a brace (keyboards only).
    pub grand_staff: bool,
    /// Guitar Pro's "Stringed" switch (stringed instruments): a note stops when another starts on
    /// its string. Off, notes ring on until the same pitch sounds again.
    pub stringed: bool,
    /// The track's transposition where it isn't the instrument's usual one: semitones from a
    /// written note to the one that sounds (see `transposition`).
    pub transpose: Option<i8>,
    /// The track's own MIDI settings; without them the channels are chosen for it (see
    /// `midi::connections`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub midi: Option<MidiSetup>,
    /// Guitar Pro's "MIDI" switch: the track is played by a MIDI device rather than the built-in
    /// sound, so it has no equalizer or effect pedals (those it had are kept).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub plays_midi: bool,
    /// The track's sound where it isn't the instrument's usual one (see `patch`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub patch: Option<Patch>,
    /// Further sounds the track changes to during the song, and the one it starts with
    /// (0: its first). See `sounds.rs`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<crate::sounds::TrackSound>,
    /// The sound the song starts with (0: the track's first).
    pub start_sound: u8,
    /// A capo over only some strings: its fret (0 = none) and the strings it
    /// covers (bit 0 = string 1, the highest).
    pub partial_capo: u8,
    /// The strings the partial capo covers (bit 0 = string 1).
    pub partial_capo_strings: u8,
    /// Tuning notes are named with flats (otherwise sharps).
    pub tuning_flat: bool,
    /// The tuning's name on the score (empty: the usual name).
    pub tuning_label: String,
    /// The tuning is named on the score.
    pub tuning_label_visible: bool,
    /// While editing another voice, that voice is swapped into `beats` (not saved).
    #[serde(skip)]
    pub swapped: usize,
    /// What the track holds in the Guitar Pro file it was read from that the app doesn't use,
    /// to be written back (see `gpkeep` in `adua-formats`). It stays with the track.
    #[serde(skip)]
    pub kept: Option<crate::kept::Kept>,
}

impl Default for Track {
    fn default() -> Self {
        Track {
            id: TrackId::default(),
            name: "Guitar".into(),
            instrument: Instrument::SteelGuitar,
            tuning: STANDARD_GUITAR.to_vec(),
            capo: 0,
            frets: 24,
            color: TRACK_COLORS[0],
            volume: 0.8,
            pan: 0.0,
            equalizer: Equalizer::default(),
            effects: Vec::new(),
            mute: false,
            solo: false,
            visible: true,
            multirest: false,
            short_name: String::new(),
            auto_let_ring: false,
            hide_diagrams: false,
            palm_mute: 0.0,
            accentuation: 0.0,
            lyrics: String::new(),
            lyrics_bar: 0,
            bars: vec![],
            show_std: true,
            show_tab: true,
            show_num: false,
            grand_staff: false,
            stringed: true,
            transpose: None,
            midi: None,
            plays_midi: false,
            patch: None,
            sounds: vec![],
            start_sound: 0,
            partial_capo: 0,
            partial_capo_strings: 0,
            auto_brush: false,
            playing_style: 0,
            icon: 0,
            tuning_flat: true,
            tuning_label: String::new(),
            tuning_label_visible: true,
            swapped: 0,
            kept: None,
        }
    }
}

/// How many semitones a harmonic touched at a fret sounds above the open string (a natural
/// harmonic) or above the fretted note (the others): fret 12 gives the octave, 7 and 19 an octave
/// and a fifth, 5 and 24 two octaves, 4, 9 and 16 two octaves and a third, and so on. This is how
/// alphaTab reads Guitar Pro's `.gp5` harmonics (a fret with no node of its own gives the octave).
pub fn natural_harmonic_semitones(fret: u8) -> u8 {
    match fret {
        2 | 8 | 17 | 21 | 22 => 36,
        3 => 31,
        4 | 9 | 16 => 28,
        5 | 24 => 24,
        7 | 19 => 19,
        10 | 14 | 15 => 34,
        _ => 12,
    }
}

impl Note {
    /// The frets above the fretted note where an artificial, tapped or semi harmonic is touched.
    pub fn harmonic_frets(&self) -> u8 {
        if self.fx.harmonic_fret == 0 {
            12
        } else {
            self.fx.harmonic_fret
        }
    }
}

impl Track {
    /// The MIDI note of a note's string and fret, with any capo.
    pub fn pitch(&self, n: &Note) -> u8 {
        let base = self.tuning.get(n.string as usize).copied().unwrap_or(40);
        (base as u32 + n.fret as u32 + self.capo_at(n.string as usize) as u32).min(127) as u8
    }
    /// The MIDI note that sounds: the pitch, except on drums, where another way of playing an
    /// instrument plays as its General MIDI sound.
    pub fn sound(&self, n: &Note) -> u8 {
        let p = self.pitch(n);
        if self.instrument == Instrument::Drums {
            drum_sound(p)
        } else {
            p
        }
    }
    /// The MIDI note a natural harmonic sounds: the open string (with any capo) and the interval
    /// of its fret (`natural_harmonic_semitones`), or the fretted note where the fret has none.
    pub fn natural_harmonic_sound(&self, n: &Note) -> u8 {
        if self.instrument == Instrument::Drums {
            return self.sound(n);
        }
        let up = natural_harmonic_semitones(n.fret);
        (u32::from(self.pitch(n)).saturating_sub(u32::from(n.fret)) + u32::from(up)).min(127) as u8
    }
    /// The bar whose notes bar `bi` plays: itself, or the one its repeat sign stands for (and
    /// so on back, through a run of repeat signs).
    pub fn played_bar(&self, bi: usize) -> &Bar {
        let mut b = bi;
        loop {
            match self.bars[b].simile {
                Simile::One if b >= 1 => b -= 1,
                Simile::Two if b >= 2 => b -= 2,
                _ => return &self.bars[b],
            }
        }
    }
    /// The capo on a string: the full capo, or the partial capo where it is higher and covers the string.
    pub fn capo_at(&self, s: usize) -> u8 {
        if self.partial_capo > self.capo && s < 8 && self.partial_capo_strings & (1 << s) != 0 {
            self.partial_capo
        } else {
            self.capo
        }
    }
    /// The number of strings.
    pub fn strings(&self) -> usize {
        self.tuning.len()
    }
    /// The type of its instrument.
    pub fn kind(&self) -> InstrumentType {
        self.instrument.kind()
    }
    /// Only stringed instruments have strings (and so tablature).
    pub fn has_strings(&self) -> bool {
        self.kind() == InstrumentType::Stringed
    }
    /// The tablature is shown for this track (when the view shows tablature).
    pub fn has_tab(&self) -> bool {
        self.has_strings() && self.show_tab
    }
    /// The track shows the drum tab strip (when the view shows it): the six lines under a drum track
    /// that Guitar Pro 8 draws, with each drum's number on the line it sits on. It is turned on and
    /// off for the track, as any tablature is (bit 2 of its part setting in a `.gp` file).
    pub fn drum_tab(&self) -> bool {
        self.instrument == Instrument::Drums && self.show_tab
    }
    /// The line of the drum tab (0 to 5, 0 the bottom one) a drum note sits on: its own where the
    /// file gave it one, else the one its sound usually has.
    pub fn drum_line(&self, n: &Note) -> u8 {
        n.fx.drum_line
            .checked_sub(1)
            .unwrap_or_else(|| crate::drums::tab_line(crate::drums::file_number(self.pitch(n))))
            .min(num::fit::<u8>(DRUM_TAB_LINES - 1))
    }
    /// A grand staff: keyboards only, never vocals or drums.
    pub fn grand(&self) -> bool {
        self.grand_staff && self.kind() == InstrumentType::Keyboard
    }
    /// The instrument's own clef.
    pub fn clef(&self) -> Clef {
        self.instrument.clef()
    }
    /// The clef a bar's notes are written in, with the track's transposition. Drums and grand
    /// staves keep their own.
    pub fn clef_at(&self, bar: usize) -> Clef {
        let usual = self.clef();
        if usual == Clef::Percussion || self.grand() {
            return usual;
        }
        let own = self
            .bars
            .get(bar)
            .and_then(|b| b.clef)
            .filter(|&c| c != self.usual_bar_clef());
        if own.is_none() && self.transpose.is_none() {
            return usual;
        }
        let c = own.unwrap_or_else(|| self.usual_bar_clef());
        Clef::Set {
            sign: c.sign,
            shift: num::fit::<i8>(self.written_shift()),
            ottava: c.ottava,
        }
    }
    /// Notes ring past others on their string: a stringed instrument with "Stringed" off.
    pub fn rings_over(&self) -> bool {
        self.kind() == InstrumentType::Stringed && !self.stringed
    }
    fn usual_patch(&self) -> Patch {
        Patch {
            program: self.instrument.midi_program(),
            ..Patch::default()
        }
    }
    /// The sound the track plays with.
    pub fn patch(&self) -> Patch {
        self.patch.clone().unwrap_or_else(|| self.usual_patch())
    }
    /// Sets the track's sound (nothing is kept for the instrument's usual one).
    pub fn set_patch(&mut self, patch: Patch) {
        self.patch = (patch != self.usual_patch()).then_some(patch);
    }
    /// Its MIDI program.
    pub fn program(&self) -> u8 {
        self.patch
            .as_ref()
            .map_or_else(|| self.instrument.midi_program(), |p| p.program)
    }
    /// The instrument's usual transposition: a guitar or bass sounds an octave under what is
    /// written.
    pub fn usual_transposition(&self) -> i8 {
        -num::fit::<i8>(self.clef().shift())
    }
    /// Semitones from a written note to the one that sounds, as Guitar Pro counts them
    /// ("C played as" B flat, one octave lower, is -2).
    pub fn transposition(&self) -> i8 {
        self.transpose.unwrap_or_else(|| self.usual_transposition())
    }
    /// Sets the transposition (nothing is kept for the instrument's usual one).
    pub fn set_transposition(&mut self, semitones: i8) {
        self.transpose = (semitones != self.usual_transposition()).then_some(semitones);
    }
    /// Semitones from a sounding note to the written one.
    pub fn written_shift(&self) -> i32 {
        -(self.transposition() as i32)
    }
    /// The instrument's usual clef, as a bar's.
    pub fn usual_bar_clef(&self) -> BarClef {
        BarClef {
            sign: self.clef().sign(),
            ottava: 0,
        }
    }
    /// Sets the clef from a bar on, up to the next change.
    pub fn set_clef(&mut self, from: usize, clef: BarClef) {
        let usual = self.usual_bar_clef();
        let Some(old) = self.bars.get(from).map(|b| b.clef) else {
            return;
        };
        let new = (clef != usual).then_some(clef);
        for bar in self.bars[from..].iter_mut().take_while(|b| b.clef == old) {
            bar.clef = new;
        }
    }
    /// A new track of an instrument, with its usual tuning and staves.
    pub fn of_instrument(i: Instrument, name: &str) -> Track {
        Track {
            name: name.to_string(),
            instrument: i,
            tuning: i.default_tuning(),
            frets: i.default_frets(),
            grand_staff: matches!(
                i,
                Instrument::Piano | Instrument::ElectricPiano | Instrument::Organ
            ),
            ..Track::default()
        }
    }
    /// Each string's open pitch, with any capo on it, as [`place_near`] takes them.
    pub fn open_pitches(&self) -> Vec<i32> {
        (0..self.strings())
            .map(|s| i32::from(self.tuning[s]) + i32::from(self.capo_at(s)))
            .collect()
    }
    /// Changes the instrument. Moving between stringed and other instruments
    /// changes the strings, keeping every note's pitch.
    pub fn set_instrument(&mut self, i: Instrument) {
        if i != self.instrument {
            self.transpose = None;
            self.patch = None;
        }
        // Drums have a channel of their own.
        if (i == Instrument::Drums) != (self.instrument == Instrument::Drums) {
            self.midi = None;
        }
        let was = self.has_strings();
        let old_tuning = self.tuning.clone();
        let old_capo = self.capo;
        let old_kind = self.kind();
        self.instrument = i;
        let now = self.has_strings();
        if was != now || (!now && self.tuning.len() != i.virtual_strings()) {
            self.tuning = i.default_tuning();
            self.frets = i.default_frets();
            self.capo = 0;
            refit_notes(self, &old_tuning, old_capo);
        }
        if i.kind() != old_kind {
            self.grand_staff = matches!(
                i,
                Instrument::Piano | Instrument::ElectricPiano | Instrument::Organ
            );
        }
    }
}

/// The string and fret that play `pitch`: on the string `near` if it can, otherwise the closest
/// one that can and has none of the beat's `taken` notes. `open` is [`Track::open_pitches`].
/// `None` when no string can.
pub fn place_near(
    open: &[i32],
    frets: u8,
    pitch: i32,
    near: u8,
    taken: &[Note],
) -> Option<(u8, u8)> {
    let mut order: Vec<usize> = (0..open.len()).collect();
    order.sort_by_key(|&s| s.abs_diff(usize::from(near)));
    order.into_iter().find_map(|s| {
        let fret = pitch - open[s];
        ((0..=i32::from(frets)).contains(&fret)
            && !taken.iter().any(|n| usize::from(n.string) == s))
        .then(|| (crate::num::fit::<u8>(s), crate::num::fit::<u8>(fret)))
    })
}

/// Puts every note back on a string that can play its pitch after the tuning changed.
pub fn refit_notes(t: &mut Track, old_tuning: &[u8], old_capo: u8) {
    let maxf = t.frets as i32;
    let n = t.tuning.len();
    let capos: Vec<u8> = (0..n).map(|s| t.capo_at(s)).collect();
    for bar in &mut t.bars {
        for beat in bar.all_beats_mut() {
            let mut out: Vec<Note> = vec![];
            for note in beat.notes.drain(..) {
                let Some(&open) = old_tuning.get(note.string as usize) else {
                    continue;
                };
                let pitch = open as i32 + note.fret as i32 + old_capo as i32;
                let mut order: Vec<usize> = (0..n).collect();
                order.sort_by_key(|&s| (num::fit::<i32>(s) - note.string as i32).abs());
                for s in order {
                    let f = pitch - t.tuning[s] as i32 - capos[s] as i32;
                    if (0..=maxf).contains(&f) && !out.iter().any(|o| o.string as usize == s) {
                        let mut m = note;
                        m.string = num::fit::<u8>(s);
                        m.fret = num::fit::<u8>(f);
                        out.push(m);
                        break;
                    }
                }
            }
            out.sort_by_key(|x| x.string);
            beat.notes = out;
        }
    }
}

/// The colors new tracks are given in turn.
pub const TRACK_COLORS: [[u8; 3]; 8] = [
    [236, 110, 110],
    [232, 196, 92],
    [200, 214, 112],
    [240, 186, 112],
    [84, 192, 222],
    [170, 140, 226],
    [120, 206, 150],
    [222, 130, 190],
];

/// A song: its information, the bars all tracks share, and the tracks.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Song {
    /// The title.
    pub title: String,
    /// The subtitle.
    pub subtitle: String,
    /// The artist.
    pub artist: String,
    /// The album.
    pub album: String,
    /// Who wrote the music.
    pub music_by: String,
    /// Who made the tablature.
    pub tabbed_by: String,
    /// Who wrote the words.
    pub words: String,
    /// The copyright notice.
    pub copyright: String,
    /// A notice about the song.
    pub notice: String,
    /// Instructions to the player.
    pub instructions: String,
    /// The starting tempo, in quarter notes a minute.
    pub tempo: u32,
    /// What all tracks share, one entry for each bar.
    pub master: Vec<MasterBar>,
    /// The tracks, in the order shown.
    pub tracks: Vec<Track>,
    /// How the score looks: page, staves, header and footer, fonts, notation.
    pub style: crate::style::Stylesheet,
    /// What the Guitar Pro file this song was read from holds that the app doesn't use, to be
    /// written back (see `gpkeep` in `adua-formats`). Shared, so the undo history stays small.
    #[serde(skip)]
    pub kept: Option<crate::kept::Kept>,
    /// The view being laid out; the app sets it before drawing and editing (see `View`).
    #[serde(skip)]
    pub view: ShownView,
}

/// A song's tempo points, in bar order (see `Song::tempos`).
pub struct Tempos(Vec<(usize, u32, bool)>);

impl Tempos {
    /// The tempo of a bar.
    pub fn at(&self, bar: usize) -> u32 {
        let k = self.0.partition_point(|p| p.0 <= bar).saturating_sub(1);
        let (b0, t0, ramp) = self.0[k];
        let t = match self.0.get(k + 1) {
            Some(&(b1, t1, _)) if ramp && b1 > b0 => {
                let f = (bar - b0) as f32 / (b1 - b0) as f32;
                num::whole::<u32>((t0 as f32 + (t1 as f32 - t0 as f32) * f).round())
            }
            _ => t0,
        };
        t.max(10)
    }
}

impl Default for Song {
    fn default() -> Self {
        Song::new_blank()
    }
}

impl Song {
    /// The song File > New starts with.
    pub fn new_blank() -> Song {
        let bars = 4;
        let t = Track {
            name: "Steel Guitar".into(),
            bars: (0..bars).map(|_| Bar::empty()).collect(),
            ..Track::default()
        };
        Song {
            title: "Untitled".into(),
            subtitle: String::new(),
            artist: String::new(),
            album: String::new(),
            music_by: String::new(),
            tabbed_by: String::new(),
            words: String::new(),
            copyright: String::new(),
            notice: String::new(),
            instructions: String::new(),
            tempo: 120,
            master: (0..bars).map(|_| MasterBar::default()).collect(),
            tracks: vec![t],
            style: crate::style::Stylesheet::standard(),
            kept: None,
            view: ShownView::default(),
        }
    }

    /// Pins how many bars go on each line of music, as Guitar Pro keeps it: `lines` holds the number
    /// on each line and must add up to the number of bars. Every bar but the last of a line is
    /// marked to stay on it and the last to end it (the song's last bar too, so that a bar added
    /// after it starts a line of its own). Returns false, changing nothing, when the
    /// numbers don't fit the song.
    pub fn set_lines(&mut self, lines: &[usize]) -> bool {
        let total = self.master.len();
        if lines.contains(&0) || lines.iter().sum::<usize>() != total {
            return false;
        }
        let mut at = 0;
        for &n in lines {
            for (i, m) in self.master[at..at + n].iter_mut().enumerate() {
                m.line_join = i + 1 < n;
                m.line_break = i + 1 == n;
            }
            at += n;
        }
        true
    }

    /// How many bars are on each line when every line has been pinned (see `set_lines`), or `None`
    /// while the lines are still being filled as the page allows.
    pub fn explicit_lines(&self) -> Option<Vec<usize>> {
        let marks: Vec<(bool, bool)> = self
            .master
            .iter()
            .map(|m| (m.line_break, m.line_join))
            .collect();
        Self::lines_of(&marks)
    }

    /// The lines pinned by these (break, join) marks, one for each bar, or `None` unless all are.
    fn lines_of(marks: &[(bool, bool)]) -> Option<Vec<usize>> {
        let n = marks.len();
        // Pinned means every bar but the last either ends its line or joins the next, as `set_lines`
        // leaves them. A lone "keep together" (from a `.gp5`) leaves the other lines to the page.
        let pinned = n > 1 && marks[..n - 1].iter().all(|m| m.0 || m.1);
        if !pinned {
            return None;
        }
        let mut lines = vec![];
        let mut on_line = 0;
        for &(brk, _) in marks {
            on_line += 1;
            if brk {
                lines.push(on_line);
                on_line = 0;
            }
        }
        if on_line > 0 {
            lines.push(on_line);
        }
        Some(lines)
    }

    /// The track whose own layout the view being shown uses, if it has one.
    fn own_view(&self) -> Option<usize> {
        match self.view.0 {
            View::Track(t)
                if self
                    .tracks
                    .get(t)
                    .is_some_and(|t| t.bars.iter().any(|b| b.layout.is_some())) =>
            {
                Some(t)
            }
            _ => None,
        }
    }

    /// Bar `bar`'s layout in the view being shown: the shown track's own, or else the full score's.
    pub fn layout_at(&self, bar: usize) -> std::borrow::Cow<'_, BarLayout> {
        if let Some(own) = self
            .own_view()
            .and_then(|t| self.tracks[t].bars.get(bar))
            .and_then(|b| b.layout.as_ref())
        {
            return std::borrow::Cow::Borrowed(own);
        }
        std::borrow::Cow::Owned(
            self.master
                .get(bar)
                .map(MasterBar::layout)
                .unwrap_or_default(),
        )
    }

    /// Runs an edit of bar layouts (Design mode) on the view being shown. A track shown alone gets
    /// a layout of its own the first time, a copy of the full score's, and the edit works on that.
    /// While `edit` runs the song's own layout fields are the shown view's, and the view is the
    /// full score.
    pub fn edit_layout<R>(&mut self, edit: impl FnOnce(&mut Song) -> R) -> R {
        match self.view.0 {
            View::Track(t) if t < self.tracks.len() => self.edit_track_layout(t, edit),
            _ => edit(self),
        }
    }

    /// Like `edit_layout`, for the layout of track `t` whatever view is shown.
    pub fn edit_track_layout<R>(&mut self, t: usize, edit: impl FnOnce(&mut Song) -> R) -> R {
        let shown = self.view.0;
        for (m, b) in self.master.iter().zip(&mut self.tracks[t].bars) {
            b.layout.get_or_insert_with(|| m.layout());
        }
        self.swap_layouts(t);
        self.view.0 = View::Full;
        let out = edit(self);
        self.view.0 = shown;
        self.swap_layouts(t);
        out
    }

    /// Whether track `t` has a layout of its own (see `edit_layout`).
    pub fn has_own_layout(&self, t: usize) -> bool {
        self.tracks
            .get(t)
            .is_some_and(|t| t.bars.iter().any(|b| b.layout.is_some()))
    }

    /// Track `t`'s layout of each bar when shown alone: its own, else the full score's.
    pub fn layouts_of(&self, t: usize) -> Vec<BarLayout> {
        let own = self
            .tracks
            .get(t)
            .map(|t| t.bars.as_slice())
            .unwrap_or_default();
        (0..self.master.len())
            .map(|i| {
                own.get(i)
                    .and_then(|b| b.layout.clone())
                    .unwrap_or_else(|| self.master[i].layout())
            })
            .collect()
    }

    /// How many bars are on each line of track `t` shown alone (see `explicit_lines`).
    pub fn track_lines(&self, t: usize) -> Option<Vec<usize>> {
        let marks: Vec<(bool, bool)> = self
            .layouts_of(t)
            .iter()
            .map(|l| (l.line_break, l.line_join))
            .collect();
        Self::lines_of(&marks)
    }

    /// Drops track `t`'s own layout when it is the same as the full score's.
    pub fn drop_same_layout(&mut self, t: usize) {
        if self
            .layouts_of(t)
            .iter()
            .zip(&self.master)
            .all(|(l, m)| *l == m.layout())
        {
            for b in &mut self.tracks[t].bars {
                b.layout = None;
            }
        }
    }

    /// Exchanges the full score's layout fields with those of track `t`'s bars.
    fn swap_layouts(&mut self, t: usize) {
        for (m, b) in self.master.iter_mut().zip(&mut self.tracks[t].bars) {
            let own = b.layout.take().unwrap_or_default();
            b.layout = Some(m.layout());
            (
                m.line_break,
                m.line_join,
                m.width_mm,
                m.width_by_hand,
                m.beat_pos,
            ) = (
                own.line_break,
                own.line_join,
                own.width_mm,
                own.width_by_hand,
                own.beat_pos,
            );
        }
    }

    /// The number of bars.
    pub fn bar_count(&self) -> usize {
        self.master.len()
    }

    /// Drops everything kept from a Guitar Pro file, for writing another format.
    pub fn forget_kept(&mut self) {
        self.kept = None;
        for bar in &mut self.master {
            bar.kept = None;
        }
        for track in &mut self.tracks {
            track.kept = None;
            for bar in &mut track.bars {
                bar.kept = None;
            }
        }
    }

    /// Nothing at all in bar `i` of track `ti`: no notes, no repeat sign for a previous bar, and
    /// no chord name, text or lyric on its rests.
    pub fn bar_blank(&self, ti: usize, i: usize) -> bool {
        self.tracks
            .get(ti)
            .and_then(|t| t.bars.get(i))
            .is_some_and(|b| {
                b.simile == Simile::None
                    && b.is_empty()
                    && (0..STORED_VOICES).all(|v| {
                        b.voice(v)
                            .iter()
                            .all(|x| x.chord.is_none() && x.text.is_none() && x.lyric.is_none())
                    })
            })
    }

    /// Bar `b` can sit in the same multirest as the bar `a` just before it, in track `ti`: both
    /// are blank and nothing between them (a repeat, ending, section, tempo, key, time signature,
    /// double bar, jump or line break) needs to be seen.
    pub fn multirest_joins(&self, ti: usize, a: usize, b: usize) -> bool {
        let (ma, mb) = (&self.master[a], &self.master[b]);
        (ma.num, ma.den) == (mb.num, mb.den)
            && ma.key == mb.key
            && ma.triplet_feel == mb.triplet_feel
            && ma.free_time == mb.free_time
            && ma.endings == mb.endings
            && ma.repeat_close == 0
            && !ma.double_bar
            && !ma.line_break
            && ma.direction_jump == DirJump::None
            && !mb.repeat_open
            && mb.marker.is_none()
            && mb.tempo.is_none()
            && !mb.tempo_ramp
            && mb.direction_target == DirTarget::None
            && self.bar_blank(ti, a)
            && self.bar_blank(ti, b)
    }

    /// How many bars show as one from bar `i` of track `ti` when that track is shown alone: 1
    /// when the track's multirest is off or bar `i` doesn't start a run of two or more.
    pub fn multirest_len(&self, ti: usize, i: usize) -> usize {
        if !self.tracks.get(ti).is_some_and(|t| t.multirest) {
            return 1;
        }
        let mut n = 1;
        while i + n < self.bar_count() && self.multirest_joins(ti, i + n - 1, i + n) {
            n += 1;
        }
        n
    }

    /// Makes sure every track has as many bars as the master list.
    pub fn normalize(&mut self) {
        if self.master.is_empty() {
            self.master.push(MasterBar::default());
        }
        if self.tracks.is_empty() {
            self.tracks.push(Track::default());
        }
        let n = self.master.len();
        for t in &mut self.tracks {
            if t.tuning.is_empty() {
                t.tuning = STANDARD_GUITAR.to_vec();
            }
            t.tuning.truncate(crate::limits::MAX_STRINGS);
            // New bars carry on in the last one's clef.
            let clef = t.bars.last().and_then(|b| b.clef);
            t.bars.resize_with(n, || Bar {
                clef,
                ..Bar::empty()
            });
            for b in &mut t.bars {
                if b.beats.is_empty() {
                    b.beats.push(Beat::rest(Dur::Whole));
                }
                b.voices.truncate(STORED_VOICES - 1);
                b.pad_voices();
                let s = num::fit::<u8>(t.tuning.len());
                for beat in b.all_beats_mut() {
                    beat.notes.retain(|nn| nn.string < s);
                }
            }
        }
    }

    /// Puts voice `v` of a track where voice 1 normally is, so edits apply to it.
    pub fn swap_in(&mut self, ti: usize, v: usize) {
        if v == 0 || ti >= self.tracks.len() || self.tracks[ti].swapped != 0 {
            return;
        }
        let t = &mut self.tracks[ti];
        for b in &mut t.bars {
            b.swap_with_first(v);
        }
        t.swapped = v;
    }

    /// Puts every swapped voice back in its place.
    pub fn swap_out_all(&mut self) {
        for t in &mut self.tracks {
            let v = t.swapped;
            if v == 0 {
                continue;
            }
            for b in &mut t.bars {
                b.swap_with_first(v);
            }
            t.swapped = 0;
        }
    }

    /// Tempo points: (bar, bpm, gradual change to the next point). Bar 0 is always there.
    pub fn tempo_points(&self) -> Vec<(usize, u32, bool)> {
        let mut v = vec![(
            0,
            self.master
                .first()
                .and_then(|m| m.tempo)
                .unwrap_or(self.tempo),
            self.master.first().map(|m| m.tempo_ramp).unwrap_or(false),
        )];
        for (i, m) in self.master.iter().enumerate().skip(1) {
            if let Some(t) = m.tempo {
                v.push((i, t, m.tempo_ramp));
            }
        }
        v
    }

    /// Tempo of a bar, following gradual changes between tempo points. For the
    /// tempo of many bars, ask `tempos` once.
    pub fn tempo_at(&self, bar: usize) -> u32 {
        self.tempos().at(bar)
    }

    /// The song's tempo changes, gathered for looking up bar after bar.
    pub fn tempos(&self) -> Tempos {
        Tempos(self.tempo_points())
    }

    /// For each bar, whether playback never gets there (a repeat or jump skips it).
    pub fn unreached_bars(&self) -> Vec<bool> {
        let mut seen = vec![false; self.master.len()];
        for b in self.play_order() {
            if let Some(s) = seen.get_mut(b) {
                *s = true;
            }
        }
        seen.iter().map(|s| !s).collect()
    }

    /// The bar order when playing, following repeat signs.
    pub fn play_order(&self) -> Vec<usize> {
        let n = self.master.len();
        let mut out = vec![];
        let mut i = 0;
        let mut repeat_start = 0;
        let mut counts: std::collections::HashMap<usize, u8> = Default::default();
        let mut guard = 0;
        let mut pass: u8 = 1;
        // Musical directions.
        let mut jumped = false;
        let mut al_fine = false;
        let mut al_coda = DirTarget::None;
        let mut done_jumps: std::collections::HashSet<usize> = Default::default();
        let has_al_coda = self.master.iter().any(|m| {
            matches!(
                m.direction_jump,
                DirJump::DaCapoAlCoda | DirJump::DaCapoAlDoubleCoda | DirJump::DalSegnoAlCoda
            )
        });
        let find_target = |t: DirTarget| self.master.iter().position(|m| m.direction_target == t);
        while i < n && guard < 20000 {
            guard += 1;
            let m = &self.master[i];
            if m.repeat_open && i != repeat_start {
                repeat_start = i;
                pass = 1;
            } else if m.repeat_open {
                repeat_start = i;
            }
            // Skip alternate endings that aren't for this time through.
            if m.endings != 0 {
                let skip = if jumped {
                    // After a jump, repeats aren't taken again: play only the last ending.
                    let mut group_max = 0u8;
                    let mut k = i;
                    while k < n && self.master[k].endings != 0 {
                        group_max |= self.master[k].endings;
                        k += 1;
                    }
                    let top = |e: u8| 7 - e.leading_zeros().min(7) as u8;
                    top(m.endings) < top(group_max)
                } else {
                    pass <= 8 && m.endings & (1 << (pass - 1)) == 0
                };
                if skip {
                    i += 1;
                    continue;
                }
            }
            out.push(i);
            if m.repeat_close > 0 && !jumped {
                let c = counts.entry(i).or_insert(0);
                *c += 1;
                if *c < m.repeat_close.max(2) {
                    i = repeat_start;
                    pass = c.saturating_add(1);
                    continue;
                } else {
                    counts.remove(&i);
                    pass = 1;
                }
            }
            // Fine ends the piece once a jump has been made.
            if m.direction_target == DirTarget::Fine
                && jumped
                && (al_fine
                    || !self.master.iter().any(|x| {
                        matches!(
                            x.direction_jump,
                            DirJump::DaCapoAlFine | DirJump::DalSegnoAlFine
                        )
                    }))
            {
                break;
            }
            // To Coda / To Double Coda.
            if matches!(m.direction_jump, DirJump::DaCoda | DirJump::DaDoubleCoda) && jumped {
                let want = if m.direction_jump == DirJump::DaCoda {
                    DirTarget::Coda
                } else {
                    DirTarget::DoubleCoda
                };
                if (!has_al_coda || al_coda == want)
                    && let Some(t) = find_target(want)
                    && t > i
                {
                    i = t;
                    continue;
                }
            }
            // D.C. / D.S. jumps, each taken once.
            if !matches!(
                m.direction_jump,
                DirJump::None | DirJump::DaCoda | DirJump::DaDoubleCoda
            ) && !done_jumps.contains(&i)
            {
                done_jumps.insert(i);
                let dest = match m.direction_jump {
                    DirJump::DaCapo
                    | DirJump::DaCapoAlFine
                    | DirJump::DaCapoAlCoda
                    | DirJump::DaCapoAlDoubleCoda => Some(0),
                    DirJump::DalSegnoSegno => find_target(DirTarget::SegnoSegno),
                    _ => find_target(DirTarget::Segno),
                };
                if let Some(d) = dest {
                    jumped = true;
                    al_fine = matches!(
                        m.direction_jump,
                        DirJump::DaCapoAlFine | DirJump::DalSegnoAlFine
                    );
                    al_coda = match m.direction_jump {
                        DirJump::DaCapoAlCoda | DirJump::DalSegnoAlCoda => DirTarget::Coda,
                        DirJump::DaCapoAlDoubleCoda => DirTarget::DoubleCoda,
                        _ => DirTarget::None,
                    };
                    i = d;
                    repeat_start = d;
                    continue;
                }
            }
            i += 1;
        }
        out
    }

    /// Lyrics of a track split into syllables and placed on the beats that have notes.
    pub fn lyric_map(&self, ti: usize) -> std::collections::HashMap<(usize, usize), String> {
        let mut map = std::collections::HashMap::new();
        let t = &self.tracks[ti];
        if t.lyrics.trim().is_empty() {
            return map;
        }
        let syl = split_lyrics(&t.lyrics);
        let mut k = 0;
        'outer: for (bi, bar) in t.bars.iter().enumerate().skip(t.lyrics_bar) {
            for (bj, b) in bar.beats.iter().enumerate() {
                if b.is_rest() || b.notes.iter().all(|n| n.tie) {
                    continue;
                }
                if k >= syl.len() {
                    break 'outer;
                }
                if !syl[k].is_empty() {
                    map.insert((bi, bj), syl[k].clone());
                }
                k += 1;
            }
        }
        map
    }

    /// The demo's first track changed to show what the numbered lane must cope with, for
    /// checking it against Guitar Pro 8: in bar 2 a tie, a grace note, a three-note chord and a
    /// triplet; in bar 3 sixteenths, a sharp and a high note; in bar 5 changes of dynamic; in
    /// bar 6 a second voice; and bar 11 a repeat of bar 10 (every bar keeps its length). Also
    /// turns the numbered lane on for every track.
    pub fn numbers_check(&mut self) {
        for t in self.tracks.iter_mut() {
            t.show_num = true;
        }
        if let Some(t) = self.tracks.first_mut() {
            // Bar 3: the first eighth as two sixteenths, the second a semitone up; a high last note.
            if let Some(bar) = t.bars.get_mut(2)
                && let Some(first) = bar.beats.first().cloned()
            {
                let mut a = first;
                a.dur = Dur::Sixteenth;
                let mut b = a.clone();
                for n in &mut b.notes {
                    n.fret += 1;
                    n.let_ring = false;
                }
                bar.beats.splice(0..1, [a, b]);
                if let Some(n) = bar.beats.last_mut().and_then(|x| x.notes.first_mut()) {
                    (n.string, n.fret) = (0, 12);
                }
            }
            // Bar 5: soft, then loud.
            if let Some(bar) = t.bars.get_mut(4) {
                for (j, beat) in bar.beats.iter_mut().enumerate() {
                    beat.dynamic = if j < 3 { Dynamic::P } else { Dynamic::F };
                }
            }
            // Bar 6: two half notes in a second voice.
            if let Some(bar) = t.bars.get_mut(5) {
                let half = |fret: u8| Beat {
                    notes: vec![Note::new(5, fret)],
                    ..Beat::rest(Dur::Half)
                };
                *bar.voice_mut(1) = vec![half(3), half(0)];
            }
            // Bar 11: the repeat sign for bar 10.
            if let Some(bar) = t.bars.get_mut(10) {
                bar.simile = Simile::One;
            }
        }
        let Some(t) = self.tracks.first_mut() else {
            return;
        };
        let strings = num::fit::<u8>(t.strings().max(1));
        let Some(bar) = t.bars.get_mut(1) else { return };
        let bs = &mut bar.beats;
        // Beat 2 repeats beat 1's note and is tied to it.
        if let Some(first) = bs.first().and_then(|b| b.notes.first()).cloned()
            && let Some(n) = bs.get_mut(1).and_then(|b| b.notes.first_mut())
        {
            n.string = first.string;
            n.fret = first.fret;
            n.tie = true;
        }
        if let Some(n) = bs.get_mut(2).and_then(|b| b.notes.first_mut()) {
            n.grace = Some(n.fret.saturating_add(2));
        }
        if let Some(b) = bs.get_mut(3) {
            let s = b.notes.first().map_or(0, |n| n.string);
            for k in 1..=2u8 {
                b.notes.push(Note::new((s + k) % strings, 3));
            }
        }
        // Three eighths become a triplet, a beat shorter than they were, so one more eighth
        // keeps the bar the right length.
        for b in bs.iter_mut().skip(4).take(3) {
            b.tuplet = 3;
        }
        if let Some(last) = bs.last().cloned() {
            bs.push(Beat { tuplet: 0, ..last });
        }
    }

    /// A short original demo piece so the app opens with something to look at and hear.
    pub fn demo() -> Song {
        let mut song = Song::new_blank();
        song.title = "Morning Walk".into();
        song.subtitle = "Demo piece".into();
        song.artist = "Adua".into();
        song.music_by = "Adua demo".into();
        song.tempo = 96;
        let nbars = 12;
        song.master = (0..nbars).map(|_| MasterBar::default()).collect();
        song.master[0].marker = Some("Intro".into());
        song.master[0].repeat_open = true;
        song.master[3].repeat_close = 2;
        song.master[4].marker = Some("Verse".into());
        song.master[8].marker = Some("Outro".into());
        for m in song.master.iter_mut() {
            m.key = 1;
        }
        song.master[7].double_bar = true;

        // Lead guitar: arpeggios over G - D - Em - C, then a melody with techniques.
        let mut g = Track {
            name: "Steel Guitar".into(),
            color: TRACK_COLORS[0],
            ..Track::default()
        };
        let n = |s: u8, f: u8| Note::new(s, f);
        let e8 = |notes: Vec<Note>| Beat {
            dur: Dur::Eighth,
            notes,
            ..Beat::rest(Dur::Eighth)
        };
        let q = |notes: Vec<Note>| Beat {
            dur: Dur::Quarter,
            notes,
            ..Beat::rest(Dur::Quarter)
        };
        let arp = |shape: [(u8, u8); 4]| -> Bar {
            let mut beats = vec![];
            let order = [0usize, 1, 2, 3, 2, 1, 2, 3];
            for (i, &o) in order.iter().enumerate() {
                let (s, f) = shape[o];
                let mut nn = n(s, f);
                if i == 0 {
                    nn.let_ring = true;
                }
                beats.push(e8(vec![nn]));
            }
            Bar::new(beats)
        };
        let mut bars = vec![
            arp([(5, 3), (3, 0), (2, 0), (1, 3)]),
            arp([(4, 0), (2, 2), (1, 3), (0, 2)]),
            arp([(5, 0), (3, 2), (2, 0), (1, 0)]),
            arp([(4, 3), (3, 2), (2, 0), (1, 1)]),
        ];
        // Verse melody
        let mut b5 = vec![
            q(vec![n(5, 3), n(1, 3)]),
            e8(vec![n(1, 0)]),
            e8(vec![n(2, 2)]),
            q(vec![{
                let mut x = n(2, 2);
                x.hammer = true;
                x
            }]),
            q(vec![n(2, 4)]),
        ];
        b5[0].chord = Some("G".into());
        b5[0].dynamic = Dynamic::Mf;
        for b in b5.iter_mut().take(3) {
            b.hairpin = Hairpin::Crescendo;
        }
        let mut b6 = vec![
            e8(vec![n(4, 0), n(1, 3)]),
            e8(vec![n(1, 3)]),
            e8(vec![n(0, 2)]),
            e8(vec![n(0, 3)]),
            Beat {
                dur: Dur::Half,
                notes: vec![{
                    let mut x = n(0, 2);
                    x.vibrato = true;
                    x
                }],
                ..Beat::rest(Dur::Half)
            },
        ];
        b6[0].chord = Some("D".into());
        let mut b7 = vec![
            q(vec![n(5, 0), {
                let mut x = n(1, 5);
                x.slide = true;
                x
            }]),
            q(vec![n(1, 7)]),
            e8(vec![n(1, 5)]),
            e8(vec![n(1, 3)]),
            q(vec![{
                let mut x = n(2, 4);
                x.bend = 4;
                x
            }]),
        ];
        b7[0].chord = Some("Em".into());
        let mut b8 = vec![
            Beat {
                dur: Dur::Quarter,
                dotted: true,
                notes: vec![n(4, 3), n(2, 0), n(1, 1)],
                stroke: Stroke::Down,
                ..Beat::rest(Dur::Quarter)
            },
            e8(vec![n(1, 1)]),
            q(vec![n(1, 0)]),
            Beat::rest(Dur::Quarter),
        ];
        b8[0].chord = Some("C".into());
        bars.push(Bar::new(b5));
        bars.push(Bar::new(b6));
        bars.push(Bar::new(b7));
        bars.push(Bar::new(b8));
        // Outro: palm-muted rhythm and final chord.
        let pm = |s: u8, f: u8| {
            let mut x = n(s, f);
            x.palm_mute = true;
            x
        };
        for (root_s, root_f) in [(5u8, 3u8), (5, 0), (4, 3)] {
            let mut beats = vec![];
            for i in 0..8 {
                let mut bt = e8(vec![pm(root_s, root_f), pm(root_s - 1, root_f + 2)]);
                if i == 4 {
                    bt.notes[0].accent = true;
                }
                beats.push(bt);
            }
            bars.push(Bar::new(beats));
        }
        let mut last = Beat {
            dur: Dur::Whole,
            notes: vec![n(5, 3), n(4, 2), n(3, 0), n(2, 0), n(1, 0), n(0, 3)],
            stroke: Stroke::Down,
            ..Beat::rest(Dur::Whole)
        };
        for x in &mut last.notes {
            x.let_ring = true;
        }
        last.chord = Some("G".into());
        last.text = Some("rit.".into());
        last.fermata = true;
        bars.push(Bar::new(vec![last]));
        g.bars = bars;

        // Bass track.
        let mut b = Track {
            name: "Electric Bass".into(),
            instrument: Instrument::Bass,
            tuning: STANDARD_BASS.to_vec(),
            color: TRACK_COLORS[1],
            volume: 0.75,
            ..Track::default()
        };
        let roots: [(u8, u8); 12] = [
            (3, 3),
            (2, 5),
            (3, 0),
            (2, 3),
            (3, 3),
            (2, 5),
            (3, 0),
            (2, 3),
            (3, 3),
            (3, 0),
            (2, 3),
            (3, 3),
        ];
        b.bars = roots
            .iter()
            .enumerate()
            .map(|(i, &(s, f))| {
                if i == 11 {
                    Bar {
                        voices: vec![],
                        simile: Simile::None,
                        layout: None,
                        clef: None,
                        sound: None,
                        kept: None,
                        beats: vec![Beat {
                            dur: Dur::Whole,
                            notes: vec![n(s, f)],
                            ..Beat::rest(Dur::Whole)
                        }],
                    }
                } else if i < 4 {
                    Bar {
                        voices: vec![],
                        simile: Simile::None,
                        layout: None,
                        clef: None,
                        sound: None,
                        kept: None,
                        beats: vec![
                            Beat {
                                dur: Dur::Half,
                                notes: vec![n(s, f)],
                                ..Beat::rest(Dur::Half)
                            },
                            Beat {
                                dur: Dur::Half,
                                notes: vec![n(s, f)],
                                ..Beat::rest(Dur::Half)
                            },
                        ],
                    }
                } else {
                    Bar {
                        voices: vec![],
                        simile: Simile::None,
                        layout: None,
                        clef: None,
                        sound: None,
                        kept: None,
                        beats: vec![
                            q(vec![n(s, f)]),
                            e8(vec![n(s, f)]),
                            e8(vec![n(s, f)]),
                            q(vec![n(s, f)]),
                            q(vec![n(s - 1, f + 2)]),
                        ],
                    }
                }
            })
            .collect();
        song.tracks = vec![g, b];
        song.normalize();
        song
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_equalizer_preset_fits_its_knobs() {
        let mut names = std::collections::HashSet::new();
        for (_, name, values) in EQ_PRESETS {
            assert!(names.insert(name), "{name} twice");
            let made = eq_preset(values);
            for (k, value) in values.into_iter().enumerate() {
                // The defaults are written rounded.
                let is = eq_knob_value(k, made.knobs[k]);
                assert!(
                    (is - value).abs() <= value.abs() * 0.01 + 0.01,
                    "{name}: {is} {value}"
                );
            }
        }
    }

    #[test]
    fn lines_are_pinned_and_read_back() {
        let mut s = Song::new_blank();
        s.master = (0..12).map(|_| MasterBar::default()).collect();
        assert_eq!(
            s.explicit_lines(),
            None,
            "lines still fill as the page allows"
        );
        assert!(s.set_lines(&[4, 2, 5, 1]));
        assert_eq!(s.explicit_lines(), Some(vec![4, 2, 5, 1]));
        // A line of one bar each is pinned too, and so is one line of all the bars.
        assert!(s.set_lines(&[1; 12]));
        assert_eq!(s.explicit_lines(), Some(vec![1; 12]));
        assert!(s.set_lines(&[12]));
        assert_eq!(s.explicit_lines(), Some(vec![12]));
        // Numbers that don't fit change nothing.
        assert!(!s.set_lines(&[4, 4]) && !s.set_lines(&[6, 0, 6]));
        assert_eq!(s.explicit_lines(), Some(vec![12]));
        // A line break by hand alone doesn't pin the others.
        let mut t = Song::new_blank();
        t.master = (0..12).map(|_| MasterBar::default()).collect();
        t.master[3].line_break = true;
        assert_eq!(t.explicit_lines(), None);
    }

    #[test]
    fn alternate_endings_play_order() {
        let mut s = Song::new_blank();
        s.master = (0..4).map(|_| MasterBar::default()).collect();
        s.master[0].repeat_open = true;
        s.master[1].endings = 1;
        s.master[1].repeat_close = 2;
        s.master[2].endings = 2;
        s.normalize();
        assert_eq!(s.play_order(), vec![0, 1, 0, 2, 3]);
    }

    #[test]
    fn double_dot_length() {
        let mut b = Beat::rest(Dur::Quarter);
        b.double_dot = true;
        assert_eq!(b.ticks(), QUARTER * 7 / 4);
    }
}

/// Names of direction targets, by code.
pub const TARGET_NAMES: [&str; 6] = [
    "None",
    "Segno",
    "Segno Segno",
    "Coda",
    "Double Coda",
    "Fine",
];

/// Names of direction jumps, by code.
pub const JUMP_NAMES: [&str; 11] = [
    "None",
    "Da Capo",
    "Da Capo al Fine",
    "Da Capo al Coda",
    "Da Capo al Double Coda",
    "Dal Segno",
    "Dal Segno al Fine",
    "Dal Segno al Coda",
    "Dal Segno Segno",
    "Da Coda",
    "Da Double Coda",
];

/// Slot of each direction in a Guitar Pro 5 file's list of 19: targets
/// (Coda, Double Coda, Segno, Segno Segno, Fine) then jumps.
pub fn gp5_direction_slot(target: DirTarget, jump: DirJump) -> Option<usize> {
    if target != DirTarget::None {
        return match target {
            DirTarget::Coda => Some(0),
            DirTarget::DoubleCoda => Some(1),
            DirTarget::Segno => Some(2),
            DirTarget::SegnoSegno => Some(3),
            DirTarget::Fine => Some(4),
            _ => None,
        };
    }
    match jump {
        DirJump::DaCapo => Some(5),
        DirJump::DaCapoAlCoda => Some(6),
        DirJump::DaCapoAlDoubleCoda => Some(7),
        DirJump::DaCapoAlFine => Some(8),
        DirJump::DalSegno => Some(9),
        DirJump::DalSegnoAlCoda => Some(10),
        DirJump::DalSegnoAlFine => Some(12),
        DirJump::DalSegnoSegno => Some(13),
        DirJump::DaCoda => Some(17),
        DirJump::DaDoubleCoda => Some(18),
        _ => None,
    }
}

/// The direction (target, jump) for a Guitar Pro 5 slot.
pub fn gp5_direction_of_slot(slot: usize) -> (DirTarget, DirJump) {
    match slot {
        0 => (DirTarget::Coda, DirJump::None),
        1 => (DirTarget::DoubleCoda, DirJump::None),
        2 => (DirTarget::Segno, DirJump::None),
        3 => (DirTarget::SegnoSegno, DirJump::None),
        4 => (DirTarget::Fine, DirJump::None),
        5 => (DirTarget::None, DirJump::DaCapo),
        6 => (DirTarget::None, DirJump::DaCapoAlCoda),
        7 => (DirTarget::None, DirJump::DaCapoAlDoubleCoda),
        8 => (DirTarget::None, DirJump::DaCapoAlFine),
        9 => (DirTarget::None, DirJump::DalSegno),
        10 | 11 => (DirTarget::None, DirJump::DalSegnoAlCoda),
        12 => (DirTarget::None, DirJump::DalSegnoAlFine),
        13..=16 => (DirTarget::None, DirJump::DalSegnoSegno),
        17 => (DirTarget::None, DirJump::DaCoda),
        18 => (DirTarget::None, DirJump::DaDoubleCoda),
        _ => (DirTarget::None, DirJump::None),
    }
}

/// Short form shown on the score.
pub fn jump_label(jump: DirJump) -> &'static str {
    match jump {
        DirJump::DaCapo => "D.C.",
        DirJump::DaCapoAlFine => "D.C. al Fine",
        DirJump::DaCapoAlCoda => "D.C. al Coda",
        DirJump::DaCapoAlDoubleCoda => "D.C. al Double Coda",
        DirJump::DalSegno => "D.S.",
        DirJump::DalSegnoAlFine => "D.S. al Fine",
        DirJump::DalSegnoAlCoda => "D.S. al Coda",
        DirJump::DalSegnoSegno => "D.S.S.",
        DirJump::DaCoda => "To Coda",
        DirJump::DaDoubleCoda => "To Double Coda",
        DirJump::None => "",
    }
}

/// Splits lyrics into syllables: a space or hyphen ends a syllable, extra
/// spaces or hyphens leave a beat empty, "+" joins words, `[text]` is ignored.
pub fn split_lyrics(text: &str) -> Vec<String> {
    let mut clean = String::new();
    let mut depth = 0;
    for ch in text.chars() {
        match ch {
            '[' => depth += 1,
            ']' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            '\r' => {}
            _ => clean.push(ch),
        }
    }
    // Line breaks count as one space, however many there are.
    let mut flat = String::new();
    let mut prev_nl = false;
    for ch in clean.chars() {
        if ch == '\n' {
            if !prev_nl {
                flat.push(' ');
            }
            prev_nl = true;
        } else {
            flat.push(ch);
            prev_nl = false;
        }
    }
    let mut out = vec![];
    let mut cur = String::new();
    let mut after_sep = true;
    for ch in flat.trim().chars() {
        if ch == ' ' || ch == '-' {
            if !cur.is_empty() {
                if ch == '-' {
                    cur.push('-');
                }
                out.push(std::mem::take(&mut cur).replace('+', " "));
                after_sep = true;
            } else if after_sep && !out.is_empty() {
                out.push(String::new());
            }
        } else {
            cur.push(ch);
            after_sep = false;
        }
    }
    if !cur.is_empty() {
        out.push(cur.replace('+', " "));
    }
    out
}

#[cfg(test)]
mod direction_tests {
    use super::*;

    fn song(n: usize) -> Song {
        let mut s = Song::new_blank();
        s.master = (0..n).map(|_| MasterBar::default()).collect();
        s.normalize();
        s
    }

    #[test]
    fn da_capo_al_fine() {
        let mut s = song(4);
        s.master[1].direction_target = DirTarget::Fine;
        s.master[3].direction_jump = DirJump::DaCapoAlFine;
        assert_eq!(s.play_order(), vec![0, 1, 2, 3, 0, 1]);
    }

    #[test]
    fn dal_segno_al_coda() {
        let mut s = song(5);
        s.master[1].direction_target = DirTarget::Segno;
        s.master[2].direction_jump = DirJump::DaCoda;
        s.master[3].direction_jump = DirJump::DalSegnoAlCoda;
        s.master[4].direction_target = DirTarget::Coda;
        assert_eq!(s.play_order(), vec![0, 1, 2, 3, 1, 2, 4]);
    }

    #[test]
    fn lyrics_split() {
        assert_eq!(
            split_lyrics("Hel-lo my+friend  la"),
            vec!["Hel-", "lo", "my friend", "", "la"]
        );
        assert_eq!(split_lyrics("[Verse] one\n\ntwo"), vec!["one", "two"]);
    }
}

#[cfg(test)]
mod length_words_tests {
    use super::*;

    #[test]
    fn says_how_much_to_add_or_remove() {
        assert_eq!(
            length_advice(0, -(QUARTER as i64), 4),
            "Voice 1 is too short: add 1 beat (a quarter note)"
        );
        assert_eq!(
            length_advice(0, QUARTER as i64 / 2, 4),
            "Voice 1 is too long: remove \u{BD} beat (an eighth note)"
        );
        assert_eq!(
            length_advice(1, -(QUARTER as i64 * 3 / 2), 4),
            "Voice 2 is too short: add 1\u{BD} beats (a dotted quarter note)"
        );
        assert_eq!(beats_words(QUARTER * 2, 4), "2 beats");
        assert_eq!(beats_words(QUARTER / 2, 8), "1 beat");
    }
}

#[cfg(test)]
mod voice_tests {
    use super::*;

    #[test]
    fn swap_in_and_out() {
        let mut s = Song::new_blank();
        s.normalize();
        s.swap_in(0, 1);
        s.tracks[0].bars[0].beats = vec![Beat {
            notes: vec![Note::new(0, 5)],
            ..Beat::rest(Dur::Whole)
        }];
        s.swap_out_all();
        assert!(s.tracks[0].bars[0].voice_used(1));
        assert!(!s.tracks[0].bars[0].voice_used(0));
        assert_eq!(s.tracks[0].bars[0].voice(1)[0].notes[0].fret, 5);
        assert_eq!(s.tracks[0].swapped, 0);
        let j = serde_json::to_string(&s).unwrap();
        let back: Song = serde_json::from_str(&j).unwrap();
        assert!(back.tracks[0].bars[0].voice_used(1));
    }
}

/// Splits a length in ticks into standard (possibly dotted) note values, longest first.
pub fn split_ticks(mut t: u32) -> Vec<(Dur, bool)> {
    let mut cand: Vec<(u32, Dur, bool)> = vec![];
    for d in Dur::ALL {
        cand.push((d.ticks(), d, false));
        if d != Dur::SixtyFourth {
            cand.push((d.ticks() * 3 / 2, d, true));
        }
    }
    cand.sort_by_key(|c| std::cmp::Reverse(c.0));
    let mut out = vec![];
    while t >= Dur::SixtyFourth.ticks() {
        match cand.iter().find(|c| c.0 <= t) {
            Some(&(len, d, dot)) => {
                out.push((d, dot));
                t -= len;
            }
            None => break,
        }
    }
    out
}

/// A length in beats of the bar's time signature, in words: "1 beat", "½ beat", "2½ beats".
pub fn beats_words(ticks: u32, den: u8) -> String {
    let unit = QUARTER * 4 / den.max(1) as u32;
    let whole = ticks / unit;
    let rest = ticks % unit;
    let frac = match (rest * 4 + unit / 2) / unit {
        0 if rest == 0 => "",
        1 => "\u{BC}",
        2 => "\u{BD}",
        3 => "\u{BE}",
        _ => "",
    };
    if rest != 0 && frac.is_empty() || (rest != 0 && !(rest * 4).is_multiple_of(unit)) {
        let b = ticks as f32 / unit as f32;
        return format!("{b:.2} beats");
    }
    let n = if whole == 0 && !frac.is_empty() {
        frac.to_string()
    } else {
        format!("{whole}{frac}")
    };
    let plural = !(whole == 1 && frac.is_empty()) && !(whole == 0 && !frac.is_empty());
    format!("{n} beat{}", if plural { "s" } else { "" })
}

/// A length as note values, e.g. "a quarter note" or "a half note + an eighth note".
pub fn note_values_words(ticks: u32) -> String {
    let parts = split_ticks(ticks);
    let covered: u32 = parts
        .iter()
        .map(|(d, dot)| if *dot { d.ticks() * 3 / 2 } else { d.ticks() })
        .sum();
    if parts.is_empty() || covered != ticks || parts.len() > 3 {
        return String::new();
    }
    parts
        .iter()
        .map(|(d, dot)| {
            let name = d.name().to_lowercase();
            if *dot {
                format!("a dotted {name}")
            } else if name.starts_with('e') {
                format!("an {name}")
            } else {
                format!("a {name}")
            }
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

/// What to do about a voice that is too short or too long, in words.
pub fn length_advice(voice: usize, diff: i64, den: u8) -> String {
    let t = num::fit::<u32>(diff.unsigned_abs());
    let values = note_values_words(t);
    let values = if values.is_empty() {
        String::new()
    } else {
        format!(" ({values})")
    };
    if diff < 0 {
        format!(
            "Voice {} is too short: add {}{values}",
            voice + 1,
            beats_words(t, den)
        )
    } else {
        format!(
            "Voice {} is too long: remove {}{values}",
            voice + 1,
            beats_words(t, den)
        )
    }
}

/// Rests filling a length in ticks.
pub fn rests_for(t: u32) -> Vec<Beat> {
    split_ticks(t)
        .into_iter()
        .map(|(d, dot)| {
            let mut r = Beat::rest(d);
            r.dotted = dot;
            r
        })
        .collect()
}

#[cfg(test)]
mod move_voice_tests {
    use super::*;

    fn q(f: u8, s: u8) -> Beat {
        Beat {
            notes: vec![Note::new(s, f)],
            ..Beat::rest(Dur::Quarter)
        }
    }

    #[test]
    fn into_empty_voice() {
        let mut b = Bar::new(vec![q(0, 0), q(2, 0), q(3, 0), q(5, 0)]);
        b.pad_voices();
        let src = b.beats[2].clone();
        assert!(b.put_notes(1, 1920, &src, &[Note::new(5, 3)], 3840));
        // Rest (half) then the quarter note then a quarter rest.
        let v = b.voice(1);
        assert_eq!(v.iter().map(|x| x.ticks()).sum::<u32>(), 3840);
        assert_eq!(
            b.beat_start(1, v.iter().position(|x| !x.is_rest()).unwrap()),
            1920
        );
        assert!(b.voice_used(1));
    }

    #[test]
    fn join_existing_beat_and_block() {
        let mut b = Bar::new(vec![q(0, 0), q(2, 0), q(3, 0), q(5, 0)]);
        b.pad_voices();
        let src = b.beats[0].clone();
        assert!(b.put_notes(0, 0, &src, &[Note::new(4, 2)], 3840));
        assert_eq!(b.beats[0].notes.len(), 2);
        // Same string already used.
        assert!(!b.put_notes(0, 0, &src, &[Note::new(4, 5)], 3840));
        // Inside a note: not possible.
        let mut e = Bar::new(vec![Beat {
            notes: vec![Note::new(0, 1)],
            ..Beat::rest(Dur::Whole)
        }]);
        assert!(!e.put_notes(0, 960, &src, &[Note::new(2, 2)], 3840));
    }
}

#[cfg(test)]
mod tempo_tests {
    use super::*;

    #[test]
    fn gradual_tempo() {
        let mut s = Song::new_blank();
        s.master = (0..5).map(|_| MasterBar::default()).collect();
        s.tempo = 100;
        s.master[0].tempo_ramp = true;
        s.master[4].tempo = Some(140);
        assert_eq!(s.tempo_at(0), 100);
        assert_eq!(s.tempo_at(2), 120);
        assert_eq!(s.tempo_at(4), 140);
        s.master[0].tempo_ramp = false;
        assert_eq!(s.tempo_at(3), 100);
    }
}

#[cfg(test)]
mod note_error_tests {
    use super::*;

    fn note(string: u8, fret: u8, hammer: bool) -> Note {
        Note {
            string,
            fret,
            hammer,
            ..Default::default()
        }
    }

    #[test]
    fn finds_range_tuplet_and_hopo_mistakes() {
        let mut a = Beat::rest(Dur::Eighth);
        a.notes = vec![note(0, 30, false)];
        assert_eq!(Bar::new(vec![a]).note_errors(24), ERR_RANGE);

        let mut t = Beat::rest(Dur::Eighth);
        t.tuplet = 3;
        assert_eq!(
            Bar::new(vec![t.clone(), t.clone()]).note_errors(24),
            ERR_TUPLET
        );
        assert_eq!(Bar::new(vec![t.clone(), t.clone(), t]).note_errors(24), 0);

        let mut first = Beat::rest(Dur::Eighth);
        first.notes = vec![note(1, 5, true)];
        let mut second = first.clone();
        second.notes = vec![note(2, 7, false)];
        assert_eq!(
            Bar::new(vec![first.clone(), second]).note_errors(24),
            ERR_HOPO
        );
        let mut same = first.clone();
        same.notes = vec![note(1, 7, false)];
        assert_eq!(Bar::new(vec![first, same]).note_errors(24), 0);
    }
}

#[cfg(test)]
mod unreached_tests {
    use super::*;

    #[test]
    fn plain_and_repeated_songs_reach_every_bar() {
        let mut s = Song::new_blank();
        while s.master.len() < 4 {
            s.master.push(MasterBar::default());
        }
        assert!(s.unreached_bars().iter().all(|u| !u));
        s.master[1].repeat_open = true;
        s.master[2].repeat_close = 2;
        assert!(s.unreached_bars().iter().all(|u| !u));
    }
}

#[cfg(test)]
mod view_layout_tests {
    use super::*;

    fn song() -> Song {
        let mut s = Song::demo();
        s.tracks.truncate(2);
        s.master.truncate(6);
        s.normalize();
        s
    }

    #[test]
    fn a_track_shown_alone_lays_out_on_its_own() {
        let mut s = song();
        s.master[1].width_mm = 40.0;
        s.view.0 = View::Track(1);
        // With no layout of its own, the track shows the full score's.
        assert_eq!(s.layout_at(1).width_mm, 40.0);
        s.edit_layout(|s| {
            s.master[1].width_mm = 70.0;
            s.master[2].line_break = true;
        });
        assert_eq!(s.layout_at(1).width_mm, 70.0);
        assert!(s.layout_at(2).line_break);
        // The full score's layout is as it was; so is the other track's view.
        assert_eq!(s.master[1].width_mm, 40.0);
        assert!(!s.master[2].line_break);
        s.view.0 = View::Full;
        assert_eq!(s.layout_at(1).width_mm, 40.0);
        assert!(!s.layout_at(2).line_break);
        s.view.0 = View::Track(0);
        assert_eq!(s.layout_at(1).width_mm, 40.0);
        // Editing the full score leaves the track's alone.
        s.view.0 = View::Full;
        s.edit_layout(|s| s.master[3].line_break = true);
        s.view.0 = View::Track(1);
        assert!(!s.layout_at(3).line_break);
        assert!(s.layout_at(2).line_break);
    }

    #[test]
    fn the_view_does_not_make_songs_differ() {
        let mut a = song();
        let b = a.clone();
        a.view.0 = View::Track(1);
        assert_eq!(a, b);
    }

    #[test]
    fn a_tracks_layout_goes_through_json_and_moves_with_its_bars() {
        let mut s = song();
        s.view.0 = View::Track(0);
        s.edit_layout(|s| s.master[2].width_mm = 55.0);
        let back: Song = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(
            back.tracks[0].bars[2].layout.as_ref().unwrap().width_mm,
            55.0
        );
        // The layout is on the bar, so taking a bar out takes its layout with it.
        let mut t = s.tracks[0].clone();
        let gone = t.bars.remove(1);
        assert_eq!(gone.layout.as_ref().unwrap().width_mm, 0.0);
        assert_eq!(t.bars[1].layout.as_ref().unwrap().width_mm, 55.0);
    }
}

#[cfg(test)]
mod mix_change_tests {
    use super::*;

    fn four_beats() -> Track {
        let mut t = Song::new_blank().tracks[0].clone();
        t.volume = 0.5;
        t.bars = vec![
            Bar::new(vec![Beat::rest(Dur::Quarter); 4]),
            Bar::new(vec![Beat::rest(Dur::Quarter); 4]),
        ];
        t
    }

    #[test]
    fn a_change_over_several_beats_moves_a_step_a_beat() {
        let mut t = four_beats();
        t.bars[0].beats[1].fx.mix = Some(MixChange {
            volume: Some(16),
            over: 2,
            ..MixChange::default()
        });
        let vol = |bar, beat| t.mix_at(bar, beat).0;
        assert_eq!(
            [vol(0, 0), vol(0, 1), vol(0, 2), vol(0, 3), vol(1, 0)],
            [0.5, 0.5, 0.75, 1.0, 1.0]
        );
    }

    #[test]
    fn a_change_at_once_and_one_starting_from_another_change() {
        let mut t = four_beats();
        t.bars[0].beats[0].fx.mix = Some(MixChange {
            volume: Some(8),
            pan: Some(16),
            ..MixChange::default()
        });
        t.bars[1].beats[0].fx.mix = Some(MixChange {
            volume: Some(16),
            over: 4,
            ..MixChange::default()
        });
        assert_eq!(t.mix_at(0, 0), (0.5, 1.0));
        // Half way from 8/16 to 16/16 after two of four beats; the pan stays where it was set.
        assert_eq!(t.mix_at(1, 2), (0.75, 1.0));
        assert_eq!(t.mix_at(1, 3), (0.875, 1.0));
    }
}
