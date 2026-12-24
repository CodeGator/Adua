//! Marks this app has that it doesn't yet write in Guitar Pro's own way (the
//! palette's newer tools: further note and beat marks, bar repeat signs, free
//! time). They travel with the song inside the score file as a hidden note
//! that Guitar Pro skips, so files stay readable by Guitar Pro 8.

use crate::model::*;
use serde::{Deserialize, Serialize};

/// Track, bar, voice, beat, string, bend amount and points (see `Extras::bends`).
pub type BendEntry = (usize, usize, usize, usize, u8, u8, Vec<(u8, i16)>);

/// Marks the model holds that a Guitar Pro file has no place for, saved beside the score.
#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Extras {
    /// Track, bar, voice, beat, string and the note's marks.
    pub notes: Vec<(usize, usize, usize, usize, u8, NoteFx)>,
    /// Track, bar, voice, beat, string, the bend's amount in quarter tones and its exact points:
    /// a `.gp` holds only three values of a bend.
    pub bends: Vec<BendEntry>,
    /// Track, bar, voice, beat and the beat's marks.
    pub beats: Vec<(usize, usize, usize, usize, BeatFx)>,
    /// Track, bar and its repeat sign.
    pub similes: Vec<(usize, usize, u8)>,
    /// Bars in free time.
    pub free_time: Vec<usize>,
}

impl Extras {
    /// Whether there is nothing to save.
    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
            && self.bends.is_empty()
            && self.beats.is_empty()
            && self.similes.is_empty()
            && self.free_time.is_empty()
    }
}

/// Everything of the song that only this app keeps.
pub fn collect(song: &Song) -> Extras {
    let mut x = Extras::default();
    for (ti, t) in song.tracks.iter().enumerate() {
        for (bi, bar) in t.bars.iter().enumerate() {
            if bar.simile != Simile::None {
                x.similes.push((ti, bi, bar.simile.into()));
            }
            for v in 0..STORED_VOICES {
                for (j, b) in bar.voice(v).iter().enumerate() {
                    // Wah is written the Guitar Pro way (see gpifwrite).
                    let fx = BeatFx {
                        wah: 0,
                        arpeggio: 0,
                        arp_len: 0,
                        arp_falls: 0.0,
                        golpe: 0,
                        scrape: 0,
                        timer: false,
                        ..b.fx.clone()
                    };
                    if fx != BeatFx::default() {
                        x.beats.push((ti, bi, v, j, fx));
                    }
                    for n in &b.notes {
                        // A .gp holds three values of a bend: what it can't, the note keeps.
                        if n.has_own_shape() || n.bend_points.len() > 4 {
                            x.bends
                                .push((ti, bi, v, j, n.string, n.bend, n.bend_points.clone()));
                        }
                        // Legato is written the Guitar Pro way (see gpifwrite).
                        let fx = NoteFx {
                            legato: false,
                            shift_slide: false,
                            slide_out_up: false,
                            slide_in_above: false,
                            lh_finger: 0,
                            rh_finger: 0,
                            ..n.fx.clone()
                        };
                        if fx != NoteFx::default() {
                            x.notes.push((ti, bi, v, j, n.string, fx));
                        }
                    }
                }
            }
        }
    }
    x.free_time = song
        .master
        .iter()
        .enumerate()
        .filter(|(_, m)| m.free_time)
        .map(|(i, _)| i)
        .collect();
    x
}

/// Puts the marks back on a song read from a file.
pub fn apply(song: &mut Song, x: &Extras) {
    for &(ti, bi, s) in &x.similes {
        if let Some(bar) = song.tracks.get_mut(ti).and_then(|t| t.bars.get_mut(bi)) {
            bar.simile = Simile::from(s.min(2));
        }
    }
    for (ti, bi, v, j, fx) in &x.beats {
        if let Some(b) = beat_mut(song, *ti, *bi, *v, *j) {
            // Keep what was read the Guitar Pro way.
            let wah = if b.fx.wah != 0 { b.fx.wah } else { fx.wah };
            let arpeggio = if b.fx.arpeggio != 0 {
                b.fx.arpeggio
            } else {
                fx.arpeggio
            };
            let (arp_len, arp_falls) = (b.fx.arp_len, b.fx.arp_falls);
            let golpe = if b.fx.golpe != 0 {
                b.fx.golpe
            } else {
                fx.golpe
            };
            let scrape = if b.fx.scrape != 0 {
                b.fx.scrape
            } else {
                fx.scrape
            };
            let timer = b.fx.timer || fx.timer;
            let read_whammy = b.fx.whammy.then(|| b.fx.whammy_shape());
            b.fx = fx.clone();
            // The whammy bar Guitar Pro shows is the one that counts; ours, with its exact points,
            // only fills in a bar of the same depth, which Guitar Pro holds in three values.
            if let Some(read) = read_whammy {
                let depth = |p: &[(u8, i16)]| p.iter().map(|q| q.1).min();
                if !(fx.whammy && depth(&fx.whammy_shape()) == depth(&read)) {
                    b.fx.whammy = true;
                    b.fx.whammy_points = if read == WHAMMY_DIP { vec![] } else { read };
                }
            }
            b.fx.wah = wah;
            b.fx.arpeggio = arpeggio;
            b.fx.arp_len = arp_len;
            b.fx.arp_falls = arp_falls;
            b.fx.golpe = golpe;
            b.fx.scrape = scrape;
            b.fx.timer = timer;
        }
    }
    for (ti, bi, v, j, s, fx) in &x.notes {
        if let Some(n) = beat_mut(song, *ti, *bi, *v, *j).and_then(|b| b.note_on_mut(*s)) {
            // Keep what was read the Guitar Pro way.
            let keep = n.fx.clone();
            n.fx = fx.clone();
            n.fx.legato = keep.legato || fx.legato;
            // Harmonics are written the Guitar Pro way now; files saved before had tapped and semi
            // ones only here.
            n.fx.art_harmonic = if keep.art_harmonic != 0 {
                keep.art_harmonic
            } else {
                fx.art_harmonic
            };
            n.fx.shift_slide = keep.shift_slide || fx.shift_slide;
            n.fx.slide_out_up = keep.slide_out_up || fx.slide_out_up;
            n.fx.slide_in_above = keep.slide_in_above || fx.slide_in_above;
            n.fx.lh_finger = if keep.lh_finger != 0 {
                keep.lh_finger
            } else {
                fx.lh_finger
            };
            n.fx.rh_finger = if keep.rh_finger != 0 {
                keep.rh_finger
            } else {
                fx.rh_finger
            };
        }
    }
    for (ti, bi, v, j, s, amount, points) in &x.bends {
        if let Some(n) = beat_mut(song, *ti, *bi, *v, *j).and_then(|b| b.note_on_mut(*s)) {
            // Only while the bend is still the amount that was saved: if it was changed in Guitar
            // Pro, what it shows is what counts.
            if n.bend == *amount {
                n.set_bend_points(points);
                n.bend = *amount;
            }
        }
    }
    for &bi in &x.free_time {
        if let Some(m) = song.master.get_mut(bi) {
            m.free_time = true;
        }
    }
}

fn beat_mut(song: &mut Song, ti: usize, bi: usize, v: usize, j: usize) -> Option<&mut Beat> {
    let bar = song.tracks.get_mut(ti)?.bars.get_mut(bi)?;
    if v >= STORED_VOICES {
        return None;
    }
    bar.pad_voices();
    bar.voice_mut(v).get_mut(j)
}

/// Marks the hidden note in score.gpif; the JSON follows in hexadecimal.
pub const MARK: &str = "AduaExtras:";
/// The mark in files saved under the app's old name.
const OLD_MARK: &str = "GuitarCraftExtras:";

/// The hidden note for the score, or nothing when the song has no such marks.
pub fn comment(song: &Song) -> Option<String> {
    let x = collect(song);
    if x.is_empty() {
        return None;
    }
    let json = serde_json::to_string(&x).ok()?;
    let hex: String = json.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    Some(format!("<!--{MARK}{hex}-->\n"))
}

/// Reads the hidden note back from a score's XML.
pub fn from_xml(xml: &str) -> Option<Extras> {
    let start = [MARK, OLD_MARK]
        .iter()
        .find_map(|m| Some(xml.find(m)? + m.len()))?;
    let end = start + xml[start..].find("-->")?;
    let digits = xml[start..end].trim().as_bytes();
    let bytes: Option<Vec<u8>> = digits
        .chunks(2)
        .map(|c| {
            std::str::from_utf8(c)
                .ok()
                .and_then(|t| u8::from_str_radix(t, 16).ok())
        })
        .collect();
    serde_json::from_slice(&bytes?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_marks_survive_saving() {
        let mut song = Song::demo();
        song.tracks[0].bars[0].beats[0].fx.arpeggio = 2;
        song.tracks[0].bars[0].beats[0].fx.timer = true;
        let s = song.tracks[0].bars[0].beats[0].notes[0].string;
        song.tracks[0].bars[0].beats[0].notes[0].fx.legato = true;
        song.tracks[0].bars[0].beats[0].notes[0].fx.lh_finger = 3;
        song.tracks[1].bars[2].simile = Simile::One;
        song.master[3].free_time = true;
        let data = crate::gpifwrite::export_gp(&song).unwrap();
        let back = crate::gpif::import_gp(&data).unwrap();
        assert_eq!(back.tracks[0].bars[0].beats[0].fx.arpeggio, 2);
        assert!(back.tracks[0].bars[0].beats[0].fx.timer);
        let n = back.tracks[0].bars[0].beats[0].note_on(s).unwrap();
        assert!(n.fx.legato);
        assert_eq!(n.fx.lh_finger, 3);
        assert_eq!(back.tracks[1].bars[2].simile, Simile::One);
        assert!(back.master[3].free_time);
        // The score stays well-formed XML.
        assert!(roxmltree::Document::parse(&crate::gpifwrite::gpif_xml(&song)).is_ok());
    }

    #[test]
    fn hidden_notes_saved_under_the_old_name_are_still_read() {
        let mut song = Song::demo();
        song.style = crate::style::Stylesheet::jazz();
        song.tracks[0].bars[0].beats[0].notes[0].fx.legato = true;
        song.master[3].free_time = true;
        let now = crate::gpifwrite::gpif_xml(&song);
        assert!(now.contains(MARK) && now.contains(crate::gpifwrite::STYLE_MARK));
        // As version 0.14.0 and earlier wrote them.
        let old = now
            .replace(MARK, "GuitarCraftExtras:")
            .replace(crate::gpifwrite::STYLE_MARK, "GuitarCraftStylesheet:");
        assert!(!old.contains(MARK) && !old.contains(crate::gpifwrite::STYLE_MARK));
        for xml in [&now, &old] {
            assert!(from_xml(xml).is_some());
            assert_eq!(
                crate::gpifwrite::style_from_xml(xml),
                Some(crate::style::Stylesheet::jazz())
            );
        }
    }
}
