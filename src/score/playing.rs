//! How what is playing now is marked in the score: a glow or a box on each note, rest or sign
//! being played, or arrows at its place. (The playback line, and the old column, are drawn with
//! the other highlights in `score.rs`.)

use super::*;

/// One thing to mark: where it is, half its width and height, and which staff it is on.
struct Spot {
    at: Pos2,
    r: Vec2,
    staff: u8,
}

const STD: u8 = 0;
const TAB: u8 = 1;
const NUM: u8 = 2;

/// The beat of a voice that is sounding at `tick` of its bar.
pub(super) fn beat_at(beats: &[Beat], tick: f32) -> Option<usize> {
    let mut at = 0;
    for (j, beat) in beats.iter().enumerate() {
        let end = at + beat.ticks();
        if tick >= at as f32 && tick < end as f32 {
            return Some(j);
        }
        at = end;
    }
    None
}

/// What one track's bar shows of the beats playing now.
fn spots(v: &SystemView<'_>, bl: &BarLay, k: usize, tick: f32) -> Vec<Spot> {
    let (o, z, y0, song, st) = (v.o, v.z, v.y0, v.song, v.st);
    let blk = &v.sys.blocks[k];
    let g = blk.g;
    let track = &song.tracks[blk.ti];
    let bar = &track.bars[bl.bar];
    let key = song.master[bl.bar].key;
    let std_r = Vec2::splat(g.ls * 0.95);
    let tab_r = Vec2::splat(g.ts * 0.62);
    let num_r = Vec2::splat(8.0 * z);
    let rest_r = Vec2::new(g.ls * 0.9, g.ls * 1.6);
    let mut out = vec![];

    // A repeat sign, or a multirest, stands for the notes: mark it.
    if bar.simile != Simile::None || bl.run > 1 {
        let first_note = bl
            .beats_x
            .get(k)
            .and_then(|x| x.first())
            .copied()
            .unwrap_or(bl.x + 20.0 * z);
        // The one sign of a two-bar repeat is on the bar line between its bars.
        let second = bar.simile == Simile::Two
            && track.bars[..bl.bar]
                .iter()
                .rev()
                .take_while(|b| b.simile == Simile::Two)
                .count()
                % 2
                == 1;
        let kbar = v.sys.bars.iter().position(|b| b.bar == bl.bar).unwrap_or(0);
        let x = if bl.run > 1 {
            o.x + bl.x + bl.w * 0.5
        } else if second && kbar > 0 {
            o.x + bl.x
        } else if bar.simile == Simile::Two
            && !second
            && v.sys.bars.get(kbar + 1).is_some()
            && track
                .bars
                .get(bl.bar + 1)
                .is_some_and(|b| b.simile == Simile::Two)
        {
            o.x + bl.x + bl.w
        } else {
            o.x + (first_note + bl.x + bl.w) * 0.5 - 4.0 * z
        };
        let r = Vec2::new(13.0 * z, g.ls * 1.7);
        for (sy, _) in g.std_staves() {
            out.push(Spot {
                at: Pos2::new(x, y0 + sy + 2.0 * g.ls),
                r,
                staff: STD,
            });
        }
        if g.tab {
            out.push(Spot {
                at: Pos2::new(x, y0 + g.tab_top + (g.strings as f32 - 1.0) * g.ts * 0.5),
                r,
                staff: TAB,
            });
        }
        if g.num {
            out.push(Spot {
                at: Pos2::new(x, y0 + g.num_y()),
                r: num_r,
                staff: NUM,
            });
        }
        return out;
    }

    let multi = (1..STORED_VOICES).any(|n| bar.voice_used(n));
    let any = (0..STORED_VOICES).any(|n| bar.voice_used(n));
    for voice in 0..STORED_VOICES {
        // An empty bar shows voice 1's rest.
        if !bar.voice_used(voice) && (any || voice > 0) {
            continue;
        }
        let beats = bar.voice(voice);
        let Some(j) = beat_at(beats, tick) else {
            continue;
        };
        let beat = &beats[j];
        let xs = if voice == 0 {
            bl.beats_x[k].clone()
        } else {
            bl.voice_xs(beats).0
        };
        let Some(&bx) = xs.get(j) else { continue };
        let x = o.x + bx;
        if beat.is_rest() {
            if g.std {
                let shift = match (multi, voice.is_multiple_of(2)) {
                    (false, _) => 0.0,
                    (true, true) => -2.0 * g.ls,
                    (true, false) => 2.0 * g.ls,
                };
                for (sy, _) in g.std_staves() {
                    out.push(Spot {
                        at: Pos2::new(x, y0 + sy + 2.0 * g.ls + shift),
                        r: rest_r,
                        staff: STD,
                    });
                }
            } else if g.tab && !(multi && voice > 0) {
                out.push(Spot {
                    at: Pos2::new(x, y0 + g.tab_top + (g.strings as f32 - 1.0) * g.ts * 0.5),
                    r: rest_r,
                    staff: TAB,
                });
            }
        } else {
            for n in &beat.notes {
                if g.std {
                    let pos = draw::note_staff_pos(
                        track,
                        track.clef_at(bl.bar),
                        beat,
                        key,
                        n,
                        st.capo_affects_std,
                    );
                    out.push(Spot {
                        at: Pos2::new(x, y0 + g.pos_y(pos)),
                        r: std_r,
                        staff: STD,
                    });
                }
                if g.tab && g.tab_row(track, n) < g.strings && (!n.tie || st.tied_in_tab) {
                    out.push(Spot {
                        at: Pos2::new(x, y0 + g.string_y(g.tab_row(track, n))),
                        r: tab_r,
                        staff: TAB,
                    });
                }
            }
        }
        // The numbered lane shows voice 1.
        if g.num && voice == 0 {
            out.push(Spot {
                at: Pos2::new(x, y0 + g.num_y()),
                r: num_r,
                staff: NUM,
            });
        }
    }
    out
}

/// A soft light around a spot, strongest in the middle.
fn glow(p: &Painter, spot: &Spot, color: Color32) {
    for (size, alpha) in [(1.7, 22), (1.4, 32), (1.1, 44), (0.8, 52)] {
        let r = spot.r * size;
        p.rect_filled(
            Rect::from_center_size(spot.at, r * 2.0),
            r.x.min(r.y),
            tinted(color, alpha),
        );
    }
}

/// Marks what is playing in this line of music, over the notes.
pub(super) fn draw_system_playing(v: &SystemView<'_>) {
    let (p, dc, o, z, sys) = (v.p, v.dc, v.o, v.z, v.sys);
    let Some((pb, tick)) = dc.play_tick else {
        return;
    };
    if matches!(dc.play_note, PlayNote::Column | PlayNote::None) {
        return;
    }
    let Some(bl) = sys
        .bars
        .iter()
        .find(|b| (b.bar..b.bar + b.run.max(1)).contains(&pb))
    else {
        return;
    };
    if dc.play_note == PlayNote::Arrows {
        let k = bl
            .cols_t
            .partition_point(|&t| t as f32 <= tick)
            .saturating_sub(1);
        let (Some(&cx), Some(&cw)) = (bl.cols_x.get(k), bl.cols_w.get(k)) else {
            return;
        };
        let x = o.x + cx + cw * 0.35;
        let (w, h) = (6.0 * z, 10.0 * z);
        for (tip, back) in [(v.y0 + 20.0 * z, -h), (v.y0 + sys.h - 18.0 * z, h)] {
            let points = vec![
                Pos2::new(x, tip),
                Pos2::new(x - w, tip + back),
                Pos2::new(x + w, tip + back),
            ];
            p.add(egui::Shape::convex_polygon(
                points,
                dc.play_color,
                PStroke::NONE,
            ));
        }
        return;
    }
    for k in 0..sys.blocks.len() {
        let found = spots(v, bl, k, tick);
        if dc.play_note == PlayNote::Glow {
            for spot in &found {
                glow(p, spot, dc.play_color);
            }
            continue;
        }
        // One box around what is marked on each staff.
        for staff in [STD, TAB, NUM] {
            let area = found
                .iter()
                .filter(|s| s.staff == staff)
                .map(|s| Rect::from_center_size(s.at, s.r * 2.0))
                .reduce(|a, b| a.union(b));
            if let Some(area) = area {
                p.rect_stroke(
                    area.expand(1.5 * z),
                    3.0 * z,
                    PStroke::new(1.8 * z, dc.play_color),
                    egui::StrokeKind::Outside,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beat_marked_is_the_one_sounding() {
        let beats = vec![Beat::rest(Dur::Quarter), Beat::rest(Dur::Half)];
        assert_eq!(beat_at(&beats, 0.0), Some(0));
        assert_eq!(beat_at(&beats, QUARTER as f32 - 0.5), Some(0));
        assert_eq!(beat_at(&beats, QUARTER as f32), Some(1));
        // A long note stays marked while it sounds, and nothing is once the voice has ended.
        assert_eq!(beat_at(&beats, 2.5 * QUARTER as f32), Some(1));
        assert_eq!(beat_at(&beats, 3.0 * QUARTER as f32), None);
    }
}
