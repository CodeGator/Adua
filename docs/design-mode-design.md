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

**Corrected 2026-12-07:** `2.gpsv` is the first track's view ("Steel Guitar"), not the full score
(`1.gpsv`), so these samples were edited in a track view; "score view" below means that track view.
The width sum of 190 equals the printed line in mm (210 wide less two 10 mm margins, page scale 1),
so widths are very likely millimetres. To be confirmed with full-score samples.

Only `Content/ScoreViews/2.gpsv` (`score.gpif` is byte-identical) differs. The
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

## Full-score samples (`shots/design2-*.gp`, 2026-12-07)

All changes are in `1.gpsv` (full score), in the bar entries.

- **Widths are millimetres.** A 4-bar line with bar 2's triangle dragged: 58.24, 68.5496 (flag 1),
  17.4904, 45.72 = 190.000. Every bar of the line gets a width; only the dragged one is flagged.
- **A beat offset is keyed by its time in the bar, in quarter notes, as a fraction** (field 1:
  numerator, field 2: denominator): (7, 2) is the eighth eighth note, (2, 1) beat three, (3, 1) beat
  four. beat-one: bar 1 (2, 1) 0.8545. beat-two: bar 2 (2, 1) 0.7678, bar 5 (3, 1) 0.6458.
- **The float is the beat's place, not the distance moved:** 0 at the bar's first beat, 1 at the end
  of its beats. The owner's pictures agree for all three: bar 1 0.85, bar 2 0.76, bar 5 0.64.

## Stage 3b: widths and beat places in .gp (2026-12-07)

Built the GP8 way: `MasterBar.width_mm` and `width_by_hand`, and `beat_pos` (tick, place). A line
uses its widths when every bar on it has one; dragging a triangle gives the whole line widths and
pins the lines; + and - drop the widths of the two lines they change. Read from the full score's view
(the lowest numbered) and written into it, keeping the rest of the view as it was. The 0.23.0 fields
(`stretch`, `beat_shift`) are still read and drawn from .gc but are not written to .gp.

The three `design2` samples keep their spacing entries exactly through Adua, and draw like GP8's
pictures. Assumed, not seen: the 0 point when a bar's first beat is itself moved, and where exactly
"1" is (we use 4 layout units past the last column). Checked by the owner 2026-12-07: widths and beat
places dragged in Adua (including a bar's first beat) look the same in GP8. Design mode is done.

## Left out

- The older `stretch` and `beat_shift` fields are the full score's only; a track's own layout holds
  just lines, widths and beat places.

## A layout for each view (2026-12-09)

GP8 keeps one layout for the full score and one for each track shown alone. Adua now does too. The
full score's stays on the `MasterBar` (its flat fields); a track shown alone may have `Bar.layout`
(a `BarLayout`: line break and join, width, hand-dragged flag, beat places). `Song.view` says which
view is on screen (set each frame from the single-track setting); `layout_at` reads the shown view's
layout, and `edit_layout` runs a Design edit on it, giving the track a copy of the full score's the
first time and swapping it into the master fields while the edit runs. A track with no layout of its
own follows the full score. Reading (`gpkeep::read_own_layouts`) takes each track's `<SystemsLayout>`
and view for a file with several tracks, and keeps a layout only where it differs from the full
score's. Writing patches the track's view and writes its `<SystemsLayout>` when its lines changed;
a track without one gets the full score's spacing in its view. Not yet checked in Guitar Pro 8.

## Seen while checking, fixed 2026-12-07

Adua looked for the full score's hidden tracks only in `0.gpsv` (its own numbering), so a track
hidden in GP8's multitrack view (`1.gpsv`) showed. It now reads the lowest numbered view. GP8's own Morning Walk files hide the
guitar there, so they now open showing the bass.

Also fixed: a normal save wrote view files only when a track was hidden, so widths and beat places
were lost for a song with no views kept from a file (made in Adua, or its lines changed). They are
now written whenever there is spacing to hold.

**One track (owner's check, 2026-12-07):** GP8 then shows the track's own view, not the full score's,
even from a file of ours; spacing only in the full score didn't show. For a one-track song Adua now
writes the spacing in both views and reads it, and the lines, from the track's. The copy that showed
was also numbered from 1; GP8 has saved views numbered from 0 (`Instruments.gp`, `Piano clef.gp`), so
ours still start at 0. Confirmed by the owner 2026-12-07: `shots/design4-fixed.gp` looks correct in GP8.
