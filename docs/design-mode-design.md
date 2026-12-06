# Design mode (design)

Source: <https://www.guitar-pro.com/docs/gp8/display-options/design-mode> (read 2026-12-06). The page
gives no shortcut; Ctrl+Alt+D comes from our gap list and is changeable in Preferences > Shortcuts.

## What GP8 does

1. Triangles above the ruler stretch or shrink a bar; red triangles mark changed bars.
2. Beats can be dragged left or right within a bar.
3. A yellow vertical line shows while dragging, to align bar lines with other systems.
4. + and - icons change the number of bars per system.
5. The cross beside a system, or View > Spacing Tools, resets bar widths and beat positions.
Works for single-track and multitrack scores. Opened from the Editing Palette icon or the View menu.

## What we have

`src/score.rs` (the loop around lines 900-1073) fills each system greedily at natural width, then scales
every bar by one factor `k` to fit. Only manual control: `MasterBar.line_break` (Force Break Line).

## Decisions (owner, 2026-12-06)

- Build in stages, bars first. Each stage usable alone:
  1. Bars per system (+/-) and bar-width triangles, red when changed, reset cross + View > Spacing Tools.
  2. Beat dragging and the yellow guide line.
  3. .gp read/write.
- Shortcut Ctrl+Alt+D.
- Before building, get GP8 sample files so the model matches what GP8 keeps (see below). Saved in .gc
  by us either way.

## Samples needed from Guitar Pro 8 (all saved from one small song, 8+ bars, 2 tracks)

- `design-base.gp`: untouched.
- `design-width.gp`: bar 2 stretched and bar 3 shrunk, nothing else.
- `design-beats.gp`: one beat in bar 1 dragged right, nothing else.
- `design-perline.gp`: + used on system 1 (more bars on it), - used on system 2, nothing else.
- `design-reset.gp`: width file, then reset with the cross.

## Built so far

Stage 1 (2026-12-06): model `MasterBar.stretch` (1.0 natural) and `line_join`; the layout fits lines
at natural widths and then shares each line's room by `stretch`, so stretching never moves a bar to
another line. The first +/- freezes every line (last bar `line_break`, others `line_join`) as GP8
keeps an explicit list. The yellow line is already drawn while a triangle is dragged. A triangle
moves width between its bar and the next, so the last bar of a line has none (as the owner found in
GP8). Stage 2 (2026-12-06): `MasterBar.beat_shift` holds (tick, shift in layout units at zoom 1);
the layout moves only the column's x (notes sit at x + 0.35 of the column width, so they move by
exactly the shift); a beat can't be dragged past its neighbours. Ruler, hover-only triangles and
buttons follow the owner's GP8 pictures. Stage 3 (.gp) is open: GP8 keeps a beat offset as
`(7, 2)` and a float in the bar's entry of the score view; 7 is probably the beat's place in the
bar (bar 1 of the sample has eight eighth notes) but the 2 and the float's unit are unknown. A second
sample would settle it: two beats moved by a known amount, in different bars and tracks.

## Stage 3a: bars per line in .gp (2026-12-06)

Decided by the owner: the song has one layout, read from the full score's `ScoreSystemsLayout` and
written for the score and copied to every track's `SystemsLayout`; bars per line first, widths and
beat offsets later. GP8 keeps a layout for each view (the full score and each track), so a file edited
only in a track view (the samples) shows no change here. `Song::set_lines` / `explicit_lines` turn the
list into per-bar flags and back (every line pinned, the last bar of the song ending its line). On
saving, lines equal to the file's leave its own data (and views) alone; others are written, and the
file's view records are dropped (the same as when a bar is added). Seen and left alone: our writer
numbers its full-score view 0 and the tracks 1.., GP8 numbers them 1 and 2..; the reader looks for
`0.gpsv` for the hidden tracks, so GP8's own full-score view isn't read for that.

## Found in the samples so far (design-base.gp vs design-width.gp, 2026-12-06)

Only `Content/ScoreViews/2.gpsv` (the full-score view; `score.gpif` is byte-identical) differs. The
per-bar entry (field 3 of the view) gains a field 4 holding `1: float32 width` and, sometimes,
`2: varint 1`:

| bar | width | flag |
|---|---|---|
| 1 | 83.398 | 1 |
| 2 (the one stretched) | 58.208 | 1 |
| 3 (last on its line) | 48.394 | none |

The three widths sum to 190.000, so widths look relative within one system (the rest of the line
takes up what the stretched bar gains). The flag is probably the red triangle ("changed by hand");
bar 3 has a width but no flag, so a bar that only gave up room isn't marked. Not yet explained: why
bar 1 is flagged. The owner found a bar at the edge of the page can't be shrunk.

Rest of the samples (all five in `shots/`; `design-reset` has the same score view as the base, and its
`score.gpif` equals `design-beats`', so those gpif differences from the base are just re-saving):

- **Bars per system** is a count per system, in `Content/score.gpif`: `<SystemsDefautLayout>3` and
  `<SystemsLayout>3 3 3 3` became `4 2 3 3` (+ on system 1, - on system 2). The score view
  (`2.gpsv`) repeats it in its system records (field 11 = bars on that system, field 10 = first bar),
  so both must change together. We already carry this as `bars_per_line` in `gpkeep.rs` and write it in
  `gpifwrite.rs`; so Force Break Line and the +/- control are two views of the same thing.
- **Width** (`design-width`): see the table above; sum per system 190.000, so relative within a
  system. Reset puts the file back exactly (no widths at all).
- **Beat offset** (`design-beats`): bar 1's entry (field 6) gets `1 { 1 { 1: 7, 2: 2 }, 2: 0.9494 }`:
  something identified by (7, 2) and a float 0.949. Likely beat 7's offset, but 7 and 2 aren't yet tied
  to a beat id, voice or staff, and the unit of 0.949 isn't known. Needs the beat the owner dragged and
  roughly how far (stage 2).

## Still open

- Why bar 1 carries the flag when only bar 2's triangle was dragged (owner confirmed that).
- What (7, 2) names in the beat offset, and its unit (stage 2).
- Whether a bar's width exists for each system alone or the sum is always 190 (check with a 4-bar system).
