# Guitar Pro checks

A record of what was checked in Guitar Pro 8 (and against alphaTab's and PyGuitarPro's files) for
each Guitar Pro feature, what was found, and what was fixed. **It holds no plans:** what is still
to do is in `docs/roadmap.md`, one line each. Moved here from the roadmap on 2026-12-16, with the
wording as it was. Put every file to open in `shots/`, references too.

Two things can't go further without a file saved from Guitar Pro 8 (alphaTab's `.gp` samples have
neither): one with a volume or pan change partway through a track (Mix table changes), and one with
a track's Show Diagrams turned off (Chord diagrams on a track).

## Guitar Pro files

Checked 2026-12-14 against real files from alphaTab's `test-data` and PyGuitarPro's `tests`: 215
`.gp3` to `.gp` files, all of which open; what they hold was compared with what alphaTab's own
tests assert. None of those files is in the repository (their licences are unclear, and
`tests/fixtures` is for files the owner made); how to repeat the check is at the end of this file.

### Reading `.gp3` to `.gp5`

- [ ] Chord diagrams: the frets, the first fret, the barres and the fingers are read in `.gp4`,
  `.gp5` and `.gp` (`ChordLook` on the beat). Checked on alphaTab's `chords.gp5` and `chords.gp`,
  which now read as the same chords. In `.gp` a barre is one finger on two strings at a fret
  (`<Fingering>`), and it is written that way. Opened in Guitar Pro 8 (2026-12-15): the `.gp5` we
  write shows its barres and the "5fr" on the fifth-fret chords; the `.gp` we wrote at first showed the
  first fret but no barres; with barres written (same day) it shows them too. The score uses the
  first fret and draws the barres. Left: the fingers are kept but not drawn on our score (the diagram
  has no room under it); omitted strings and a thumb are not kept; `.gp3` and the old `.gp4`/`.gp5`
  layout keep only the first fret; `.gp` writing was not tried with a seven-string or other-tuned
  track (six strings only).
- [ ] Line breaks: a bar a `.gp5` marks "keep together" (2) is read as `line_join` (keep the next bar
  on the line) and written back as 2; tested on our own files only, as no real file with a 2 has been
  looked for. Left: whether `.gp` keeps `line_join` hasn't been looked at.
- [ ] Grace notes keep their fret, length, dynamic, how they move into the note, whether they are
  dead and whether they fall on the beat in `.gp4`, `.gp5` and `.gp`. In `.gp` they are on the beat
  as `<GraceNotes>OnBeat</GraceNotes>`, the length as the grace beat's value (a sixteenth for 3,
  else a thirty-second, so a 24th comes back as the usual), the dynamic as its `<Dynamic>` (kept
  only when it differs from the beat's), dead as a dead note, and the move on the grace note itself:
  a legato slide, a hammer-on (`HopoOrigin`), or a bend up to the note's pitch. The slide matches
  alphaTab's `grace.gp` (seen: it reads as `grace.gp5` does); the hammer-on and the bend are written
  as Guitar Pro 7 writes them on any note, not seen on a grace note in a real file. Opened in
  Guitar Pro 8 (2026-12-15): alphaTab's `grace` saved as `.gp` shows both grace notes before the
  beat, the second sliding in; a file of our own (`check-grace-variants.gp`) shows a hammer-on
  slur, a bend ("full") up into the note, a grace note on the beat (no slash), and a dead
  sixteenth (an x) as written. A trill's speed is read, kept, written back and played, and set in the Trill window
  (2026-12-17). In `.gp` the note has `<Trill>` (the other pitch, in MIDI numbers) and, for the
  speed, the note's extra property 688062467 (`Int`). GP8's Trill window (press N on a note) has a
  slider with marks for a thirty-second, sixteenth, eighth and quarter note, left to right; the
  owner's `Trill speeds.gp` has one note at each mark, stored as 30, 117, 238 and 480 (the slider
  looks continuous, so other numbers are read as the nearest mark). `.gp` reading dropped trills
  before this. `.gp3` to `.gp5` have sixteenth, thirty-second and sixty-fourth only; a speed
  with no place in the other format goes to the nearest one.
- [ ] Mix table changes: volume and pan are read, played and saved in `.gp3` to `.gp5` (from the
  beat they sit on, until the next one). A change that takes several beats now moves in even steps,
  one a beat, from the level before it (a track's level is set at each note, so it is a staircase,
  not a smooth fade). Left: chorus, reverb, phaser and tremolo are kept but not heard, and `.gp`
  files don't keep any of it (no `.gp` file with a mix change was found to see how Guitar Pro 8
  writes one; the samples hold only `Tempo`, `Sound` and effect-parameter automations).
- [ ] Chord diagrams on a track: a track's "Show diagrams" switch (`Track::hide_diagrams`, bit
  0x0040 of the `.gp5` track flags, checked on `hide-diagrams.gp5`) is read, drawn, saved to `.gp5`
  and set in the track panel. Left: `.gp` files don't keep it. The property was looked for in
  alphaTab's 49 `.gp` files (2026-12-15) and none has one: none hides its diagrams, so it needs a file
  saved from Guitar Pro 8 with Show Diagrams off.
- [ ] Sound changes inside a bar are kept in `.gp3` to `.gp5` and `.gp` (on the beat,
  `BeatFx::sound`; in `.gp` a `Sound` automation counts quarter notes into the bar, and each beat
  carries a `Variation` naming the sound that plays it, as in a file saved by Guitar Pro 8), played
  and written to MIDI files, and listed and edited in the Sound Automations window (a first sound's Name is written inside CDATA, as Guitar Pro 8 does: without it GP8's Sound Automations list showed the first row's name blank, with it "Steel Guitar"; checked 2026-12-17) (by bar and beat). Left:
  a change to the sound a track already has is ignored; a drum track's kits are its sounds, as in Guitar Pro 8 (its Track panel lists Drumkit, Jazz, Metal as sounds 1 to 3 of alphaTab's `sound-drum-kits.gp`, all MIDI program 0, and its A button opens the same sound changes): listed by name in the Sound Automations window, changed by hand and saved (a test on that file); the built-in sound voices a kit named Jazz or Metal (also "Jazz(1)") as our own approximation (`DrumKit`, `synth.rs`; heard in `drum-kits-ab.wav` 2026-12-18: clear but subtle), any other name as the standard kit; a kit added with the + menu's "Jazz kit"/"Metal kit" is written as GP8 names it (`Drums/Drums/Drumkit;Jazz;Factory`, with the kit's name as its Label, which GP8 lists it by; a test; opened in GP8 2026-12-18: its Track panel lists all three as "DrumKit", its Sound Automations window as Drum Kit, Jazz and Metal, and all three play as its one standard kit, since they share the soundbank patch `Drumkit-Master`; so GP8 has no Jazz or Metal sound to match); the + menu offers "Copy sound from…" as GP8's does (a copy is the same element named "Jazz(1)", "Jazz(2)"…, as GP8 saved in `kit-samba.gp`, 2026-12-17; a test; our copy of Jazz opens in GP8's Track panel as sound 4, "Jazz(1)", and its Sound Automations lists the change to it at bar 3, position 1, in place of the Metal one, the same day), but not its "All Sounds" library (Drums: Drumkit, Bongos N Congas, Kit Samba, Kit Africa, Kit Latino, each opening a list; Idiophone and Membranophone Percussion). A library kit has its own path and soundbank patch: Kit Samba is `Drums/Drums/Kit Samba`, patch `Kit-Samba`, which the file keeps and rewrites as it was; a change that falls between the first voice's beats is kept where it falls (`BeatFx::sound_offset`, ticks into its beat; written back as the same quarter-note `Position`, played and exported from that tick; a test), also inside a bar's first beat (stored on that beat, with an offset above 0; the Sound Changes window lists it at beat 1, and setting beat 1 there replaces it; a test; opened in GP8 2026-12-17); in `.gp3` to `.gp5` it can only be on a beat; opened in Guitar Pro 8 (2026-12-17, two files with a second voice of eighth notes, a change at 1.5 and at 2.5 quarters) it plays the change from where it falls: 3 and 5 eighths before it, as here; opened in Guitar Pro 8
  (2026-12-15, a bar with two changes): it lists the track's own sound (acoustic guitar), then
  trombone, then flute, and plays them in that order.
- [ ] Harmonics: natural, artificial (A.H.), tapped, pinch and semi are told apart in every format
  (checked on alphaTab's `harmonics` files in `.gp4`, `.gp5`, `.gpx` and `.gp`, which agree), and
  saved as themselves. A natural harmonic sounds above the open string by its fret (12 the octave,
  7 and 19 an octave and a fifth, 5 and 24 two octaves, as alphaTab's table; it used to add an
  octave to the fretted note at every fret) and is written to `.gp` with its own fret. An
  artificial, tapped or semi harmonic keeps where it is touched (`NoteFx::harmonic_fret`, frets
  above the note, 12 unset): read from `.gp4` (codes 15, 17 and 22), `.gp5` (the pitch bytes; the
  tapped byte is the fret tapped at, as `harmonics.gp5` and `harmonics.gp` agree) and `.gp`
  (`HarmonicFret`), played by the same table, and written back. Left: pinch always sounds 19 above;
  an artificial harmonic written as 19 above may come back as 7 (the same sound); a place between
  the table's frets (such as 2.7) is rounded; the score still draws `<fret>` where Guitar Pro
  draws the touch point (`<17>`); `effects.gp` and `effects.gpx` hold two A.H. and no T.H. where `effects.gp5` has one of each; the
  `.gp`'s own XML says `Artificial` for both (seen), so that is the file and not the reading. Opened in Guitar Pro 8 (2026-12-15,
  `.gp`, one note per bar): natural, A.H., T.H., P.H. and S.H. each draw as their own type, with
  the touch point as 17 on a 5; the `.gp5` we write shows the same. Not opened: the same in a
  `.gpx`; the pitch of the harmonics played (listening files in `shots/`).
- [ ] **Hidden tuning in `.gp5`** (2026-12-17, from alphaTab's reading, not seen in Guitar Pro): bit 128 of a
  track's first byte says whether its tuning is written above the score. Of the 96 tracks in
  alphaTab's `.gp5` files 22 have it, and its `hide-tuning.gp5` has one track each way; in the 53
  tracks of its `.gp3` and `.gp4` files it is never set (the formats have no such setting), so only
  `.gp5` uses it. Read, drawn and written as `tuning_label_visible`, which a `.gp` file already
  kept (`LabelVisible`). A `.gp5` saved by an older Adua, which never wrote the bit, opens with
  its tunings hidden.

### Saving, and opening then saving again

- [ ] Whammy bar: the beat keeps the bar's points (`BeatFx::whammy_points`), read from `.gp4`,
  `.gp5` and `.gp`, drawn as a small graph, played and saved (checked on `whammy-advanced.gp` and
  `tremolo.gp`). Left: Guitar Pro sees a bar of four or more points squeezed into three values
  (Adua gets the exact ones back from the hidden note); there is no window to draw or edit a
  shape, only the usual dip on and off; `.gp3` keeps only that there is a bar; the units (25 to a quarter tone, as for bends)
  are taken from alphaTab and sound right but are not checked against Guitar Pro (believed).
- [ ] Bends and the whammy bar: both keep their points and have a window with a graph to draw them
  in (`curveedit.rs`), and are read, drawn, played and saved as drawn (checked on the 92 alphaTab
  files, `whammy-advanced.gp` and `tremolo.gp`). Left: Guitar Pro sees a `.gp` curve of four or more
  points squeezed into three values (Adua gets the exact ones back from the hidden note, unless the
  amount was changed in Guitar Pro); the player follows at most 16 points of a curve (the window's
  limit); the whammy curve is spread over the beat's length (a shorter, tied-on or tremolo-split
  note takes its part of it: checked by rendering the sound and measuring its pitch, in
  `whammy_heard_tests` in `audio.rs`); `.gp3` has one number, how far the bar
  dips (read as a dip of that depth, with the number taken from PyGuitarPro, not tried on a real
  `.gp3` with a bar); the windows have a "Hear it" button that plays the curve as drawn (built-in
  sound and MIDI output; the built-in sound is measured in the same tests, the MIDI curve is
  checked as numbers only, with no device to hear it on); the whammy units (25 to a quarter tone, as for bends)
  are checked against Guitar Pro 8 (2026-12-17: Effects > Tremolo Bar..., the default Dive, saved
  as `.gp` is `destinationValue` -100 for one whole tone, which we read as -100; `shots/whammy-dive-1tone.gp`);
  the windows were tried by hand only in a few places; the `.gp` writing hasn't been opened in Guitar Pro (seen, in
  `bends-advanced.gp`).
- [ ] Fermatas: a beat keeps its fermata's type (`Beat::fermata_kind`: short, medium or long, as
  Guitar Pro 7 draws them) and length (`fermata_len`), read from `.gp` and `.gpx`, written back
  and played longer or shorter by the length. The offset counts quarter notes from the bar's start
  (as alphaTab reads it); it was read and written as whole notes, so only fermatas on a bar's first
  beat came right (fixed). Left: a fermata sits on the first track's beats only, so one placed
  between its beats (`1/2` and `1/8` in `fermata.gp`, over the second track's eighths) has no beat
  to sit on and is dropped; Guitar Pro 8 writes all three kinds as `Medium` and tells them apart
  by length (seen), so a fermata made in Adua is always a medium one (0.5); `.gp5` has none
  (believed).
- [ ] Chord diagrams: `chords.gp` (alphaTab's `guitarpro7`) has 20 `<Diagram>` elements: 8 in the
  track's collection and 12 in its working set (the chords the author keeps at hand, which beats
  don't refer to). The saved file now holds the same 20 (same names, frets, fingerings and bar
  states), and GP8 draws it like the original (seen 2026-12-15, `check-chords.gp`). Left: GP8 has no
  list of a track's stored chords that I could find, so the working set can't be seen there.
- [ ] Spelling: a note's flat or sharp (`Note::spell`) is written in `.gp` and `.gpx` as it was
  chosen (seen on `chords.gp`, where the Cm chord's E flat came back as D sharp; fixed, and GP8 now
  draws the flat, 2026-12-15). A note with the automatic spelling is written as a flat in a key
  with flats and a sharp otherwise, as the score draws it (checked in GP8 in E flat major). Left: a
  `.gp` read back gives such a note the spelling it was written with, not automatic.
- [ ] Settings kept on beats and notes, not only on the song, track, master bar and bar:
  stem directions, per-beat pickup volume and tone, bar `XProperties` (`gp-keep-design.md` lists
  them; small playback and drawing differences).
- [ ] Drum files: a drum note's `Fret` is its MIDI number and its `String` the line of the drum tab
  it sits on (`drums::tab_line`: 0 the kick and most sounds, 1 low toms, 2 high toms, 3 snare, 4
  hi-hat, 5 cymbals; both read from every note of alphaTab's `drum-tabs.gp`), and a drum track's
  staff and part configuration are written as Guitar Pro 8 writes them (checked against the owner's
  `Drum check.gp`), so GP8 shows the drum tab lane. Seen in GP8 (2026-12-15, `percussion-all`):
  opened from the `.gp5` GP8 draws that lane (all the numbers on one row, as a `.gp5` has no lines),
  and our `.gp` had none before this; with it, GP8 draws the lane with the same numbers, spread
  over the six lines by drum. The line of a sound GP7 didn't use is 0, as GP8 itself writes it:
  `Drum check.gp` (saved by GP8 8.1.5) holds a note of every sound and `tab_line` matches all of
  them (a test, 2026-12-17). A note's own line is kept (2026-12-17): in
  `drum-custom-lines.gp` the line is a property of each note, not of the kit (one kick, MIDI 36,
  on lines 4, 3, 2 and 1, one per beat), so `NoteFx::drum_line` holds it where it differs from the
  table's and the writer gives it back (tests, including one on that file when it is in `shots/`).
  Opened in GP8 (2026-12-17): the original and our saved copy show the four kicks on the same four lines. The stems are up in both. Adua draws the strip too (2026-12-17; `Geom::drum`, six lines, each drum's number on its line, it is on or off for the track: GP8's drum track has a tab button, the first of its Notation buttons, and bit 2 of the track's byte in `Content/PartConfiguration` is its state (`Drum check.gp` has 1, tab off; alphaTab's `drum-custom-lines.gp` has 3), read and written as for any track's tablature; seen 2026-12-17; our copies with it off and on open in GP8 with the button and the strip to match; the Notation buttons are pictures as in GP8 (drum tab, standard, slash), and a drum track shows no numbered or grand-staff button): a click on a line selects the note there, and `Alt+Up` / `Alt+Down` move a drum note to the line above or below, which `.gp` keeps. Seen working in the app, and the moved note in GP8. The tab-only view shows the strip alone (our belief of what GP8 does, not yet compared with it). Not tried: how the strip looks with several voices. `.gp5` has no lines to keep. The drum files' other differences were looked into (2026-12-17,
  `drum-tabs.gp`, `drum-custom-lines.gp` and `sound-drum-kits.gp` opened and saved, tags and
  properties counted): the per-beat pickup volume and tone and stem orientation (listed above),
  blank bars (fixed: see the next item), a drum staff's `TuningFlat` and tuning name `C C C C C C`
  (in files that came from GP7; the GP8-saved `Drum check.gp` has neither, so Adua leaves them out),
  and `AutoAccentuation` (GP leaves it out when 0, on every track; Adua now does the same). Nothing
  else differs. Also seen: the original's last bar holds
  one quarter note in 4/4, which GP8 pads with a rest when it opens the `.gp5` and shades red in
  our `.gp`, which keeps the notes as they are (the file's own, not a saving fault).
- [x] Empty bars: a bar with no beats in a `.gp` file (voices `-1 -1 -1 -1`) is read as a whole rest, and
  `KeptBar::blank` remembers it was empty; saved again with only its one rest, it is written with no
  beats, as the file had it. Opened in GP8 (2026-12-17): `drum-custom-lines.gp` and `sound-drum-kits.gp`
  (eight blank bars) match their originals. Not done for piano (grand staff) tracks, which write their
  staves differently, nor tried with an empty bar in one.

### Still to check

- [ ] A `.gp5` we write opens in Guitar Pro 8 (seen 2026-12-15, `Morning Walk`) and keeps its
  dynamics (heard in GP8 on `check-dynamics.gp5`, not drawn: GP8's stylesheet hides them by default and a `.gp5` has none; the
  `.gp` we write turns them on; the same for alphaTab's `accentuations.gp5`). A `.gp5` has no place
  for hairpins or fermatas (believed), so those are lost; the `.gp` keeps them.

These are checks, not features; the method was a tag count before and after, which is crude, so
treat a difference as a lead until it has been looked at.

- [ ] No `.gp5` 5.00 file to test with: the 5.00 track header (15 bytes of sound bank, not 16) was
  worked out from `Demo v5.gp5` and has no test of its own.
- [ ] A `.gpx` saved by Guitar Pro 6 itself. A `.gp5` and `.gp` we wrote have been opened in Guitar
  Pro 8 (2026-12-15: `Morning Walk`, dynamics, the five harmonic types, fermatas, chord diagrams and
  note spelling, each listed above); bends and the whammy bar (alphaTab's `bends` and `tremolo`
  saved as `.gp`: the same in GP8 as the originals, 2026-12-15), drum notes (`percussion-all`
  saved as `.gp`: every note on the same line with the same head) and tuplets (`tuplets` saved as
  `.gp`: the triplet and the quintuplet with their brackets and frets; GP8 pads the first bar's
  missing two beats with a rest when it opens the `.gp5`, which the file itself doesn't hold). Lyrics
  (2026-12-15): lyrics typed in the Lyrics Editor were in GP8's editor but not on the score of a `.gp`
  we wrote; GP8 draws them once each syllable is also written on its beat (`<Lyrics><Line>`, as in
  alphaTab's `beat-lyrics.gp`), which they now are, and then shows all of them under the right notes
  (the staff-level `Staff/hideLyrics` keys were added first and did not change it alone). In a
  `.gp5` the editor's text is all there is (a `.gp` read back keeps a syllable per beat, which a
  `.gp5` can't hold). Multi-track
  songs (2026-12-15): alphaTab's `staves` saved as `.gp` shows each of its three tracks with its own
  notation, as the original does; `serenade` (4 tracks, 78 bars, 6/8) showed every silent bar red in
  GP8, because a `.gp5` marks a silent bar with one empty beat that we read as a quarter rest (the
  model takes a voice with one rest as a placeholder of any length) and wrote as that quarter rest;
  it is now written as long as the bar, and GP8 shows a full-bar rest (the `.gp5` we write has the
  same quarter rest; its silent bars show as the original's do). Also seen: the Rhythm track fits
  nine bars to a line when GP8 opens the original `.gp5` or our `.gp5`, and four when it opens a
  `.gp`, ours or the one GP8 itself saves from the original (checked by swapping in its layout
  lists, view files, stylesheet and multi-bar rest, none of which changed it), so that is GP8's
  doing when it converts a `.gp5`, not something we write. A `.gpx` of ours (2026-12-16, opened
  in GP8, as GP6 isn't here): `Morning Walk` fine; `serenade` showed all 4 tracks, and its silent
  bars were red from a build older than the silent-bar fix, then full-bar rests with a current
  build (the `.gpx` writer shares the `.gp` one). Files made for these on 2026-12-15, a `.gp`
  and a `.gp5` of each, from alphaTab's `guitarpro5` files, waiting to be opened in Guitar Pro 8:
  `shots/check-chordlook` (chord first fret and barres), `check-bends`, `check-whammy` and
  `check-drums`.
- [ ] Opened in the app, played and drawn: none of the old files was; they were only loaded.
- [ ] Compared by eye, not exhaustively: chord diagrams, drum tracks, multi-track songs and lyrics
  in `.gp3` to `.gp5`, and `.gpx` and `.gp` contents beyond opening. `fade-to-black.gp4` (10
  tracks, 216 bars) opens but wasn't checked bar by bar.
- [ ] 29 of the `.gp3` and `.gp4` files leave 4 unread zero bytes after the last bar: taken to be
  padding (every bar before lines up), not confirmed.
- [ ] Not compared with Guitar Pro 8: dynamics under the staff touching the numbered-notation lane;
  the Windows shortcuts for Action list and Expression text (Ctrl+Alt+E, Ctrl+Shift+E), which are
  ours by analogy with GP8's Mac ones; GP8 doesn't show "Force 11-16" as on after reopening, even
  from its own file, and ours does; chord kinds other than major, minor, dim, 7, maj7, m7, m(maj7),
  m7b5 and 7b5 have no `<Chord>` description, so GP8's Transpose doesn't rename them (its wording
  hasn't been seen).

## Finger numbers on chord diagrams (2026-12-16)

Fingers were read and saved but not drawn. They are now drawn under each diagram (1 to 4, T for a
thumb) when the chord's "show fingers" switch is on, on the diagrams at the top of the score and on
those over the beats (which get a taller slot). Seen on `check-chordlook.gp5` in both places; the
numbers of neighbouring diagrams run together in a tight bar. Accepted as it is by the owner.

## Stem directions and pickup settings on beats (2026-12-16)

A stem forced in Adua was lost on saving to `.gp`. Guitar Pro 8 records a forced stem as
`UserTransposedPitchStemOrientation` (Upward or Downward) on the beat; `TransposedPitchStemOrientation`
is its own automatic choice and is not a forced one (writing the forced direction there did
nothing in GP8). In GP8 a forced stem acts on the whole beamed group, so forcing the 5th note down
flips the 5th and 6th together and writes both beats; Adua now does the same: forcing a stem in the editor sets it on
every beat of the beamed group, and a forced stem on any beat of a group is the group's when drawn. Seen: a file edited in GP8 (the first bar's pairs forced up, down and up) reads as
those stems, and the same stems written by Adua show the same in GP8. The beat's pickup volume and
tone are written by GP8 on every beat at 0.5 and were 0.5 in all 19 GP8 files here; they are kept
when they differ and not heard. A `.gp5` has no place for either.

## Design mode: what GP8 keeps (2026-12-06 to 2026-12-09)

Source: <https://www.guitar-pro.com/docs/gp8/display-options/design-mode>. GP8 has triangles above
the ruler that stretch or shrink a bar (red when changed), beats that drag left or right, a yellow
guide line while dragging, + and - for bars per system, and a cross or View > Spacing Tools to reset.
Adua has all of it (`src/app/designmode.rs`), built in stages and checked by the owner in GP8; the
shortcut Ctrl+Alt+D is ours. Found in samples saved from one small song (`shots/design-*.gp`,
`design2-*.gp`, `design4-fixed.gp`):

- **Bars per system** is a count per system in `Content/score.gpif` (`<SystemsLayout>3 3 3 3`
  became `4 2 3 3`), repeated in the view's system records (field 11 = bars, field 10 = first
  bar); both must change together. The first + or - freezes every line (the last bar gets
  `line_break`, the rest `line_join`), as GP8 keeps an explicit list. A triangle moves width between
  its bar and the next, so the last bar of a line has none.
- **Widths** are millimetres, kept in the view's bar entries (field 4: `1` float32 width, `2` the
  "changed by hand" flag). A line's widths sum to the printed line (190 mm on A4 with 10 mm margins);
  every bar of a line gets a width, only the dragged one is flagged. Reset puts the file back with
  no widths at all.
- **A beat offset** is keyed by the beat's time in the bar in quarter notes as a fraction (field 1
  numerator, 2 denominator; `(7, 2)` is the eighth eighth note) and holds the beat's place, not the
  distance moved: 0 at the bar's first beat, 1 at the end of its beats. Assumed, not seen: the 0 point
  when a bar's first beat is itself moved, and where "1" is (Adua uses 4 layout units past the last
  column); the owner checked that dragged widths and places look the same in GP8.
- **Views.** GP8 keeps a layout for the full score and one for each track shown alone, numbered from
  0 in files it saves (ours too; the earlier numbering from 1 made GP8 show the track's own view
  instead). The full score's hidden tracks are in the lowest numbered view, not only `0.gpsv`. For a
  one-track song GP8 shows the track's view, so Adua writes the spacing in both. A per-track layout
  (`Bar.layout`, read by `gpkeep::read_own_layouts`, kept only where it differs from the full score's)
  is built but **not yet checked in GP8**.
- The 0.23.0 fields `MasterBar.stretch` and `beat_shift` are still read from `.gc` and drawn but are
  not written to `.gp`.

## The track panel: what GP8 does (2026-11-28)

All four stages (transposition, MIDI settings, the sound row, Stringed) are built and were checked
by the owner in GP8 (Inspector > TRACK, GP8 8.1.5). Left out on purpose: several sounds on a track
(the **+** and **A** buttons and Rename, Move, Remove, Copy and Paste on the sound's menu), RSE and
Save as User Sound Preset (both decided against).

- **Transposition** ("C played as" and "Octave", under More / Less) is one amount: semitones from
  written to sounding = `Chromatic + 12 * Octave` (`Transpose` in the track; choosing B flat saved
  `Chromatic -2, Octave 0`). It changes only the written notation and key signature, not the sound or
  the tab. Drums and grand staves ignore it. Very low notes make each line of music make room
  (`staff_room` in `score.rs`).
- **MIDI Settings** are `MidiConnection`: `Port`, `PrimaryChannel`, `SecondaryChannel` (all from 0)
  and `ForeOneChannelPerString` ("Force 11-16"). GP8 doesn't bring Force 11-16 back from its own file
  either; Adua does. Our own choices, as far as we know not GP8's: notes with bends, slides or vibrato
  play on the 2nd channel; Force 11-16 puts the highest string on 11 and so on down (strings past the
  sixth share 16); every port goes to the one output, moving channels apart where two ports clash;
  new and duplicated tracks take the next two free channels; MIDI export uses the same channels
  (first only, since it writes no bends).
- **The sound** list is the sixteen General MIDI families with a submenu each; the bank is MSB and
  LSB; choosing a sound changes only the sound (saved as `Program` in the sound's `MIDI` element),
  not the track's name, icon or notation. The label is kept but not drawn on the score. **The speaker
  button is not a preview:** its tooltip says it forces the sound and ignores other sounds and
  automations (`ForcedSound`); it would do nothing with one sound, so it is left out (a file's value
  is kept). A stringed track read from a file is the instrument its instrument set says.
- **Stringed** (`UseOneChannelPerString`, an empty element when on, before `IconId`): starts on in a
  new track, and a file without the element opens with it off. On a stringed instrument, on, a note
  ends when another starts on its string; off, it rings until the same pitch sounds again. The
  guide's sorting of a beat's notes by string or pitch isn't done. Greyed for other instruments.

## Files the MCP server saved

Checked by the owner in Guitar Pro 8 on 2027-01-01, each a copy of `samples/Morning Walk.gp`
changed by one of the server's writing tools, asked for through Claude Code: chord names set over
bars 5 and 7 (Am7, Cmaj7); the whole song transposed up 2 half steps (notes, chord names and key
signatures); a piano track added with a held chord in each of bars 5 to 8. All three looked right.
To repeat it, see "The MCP server" in `docs/development.md` and save the copies in `shots/`.

Also checked that day, from the tools added in 0.41.0: a drum track added (crash, hi-hat, kick and
snare), and two bass bars rewritten with palm mutes, accents and a slide. Both looked right.

## How to repeat the check against real files

The readers and writers were first tested only on files Adua wrote itself, which hid faults (a
final byte every real `.gp5` leaves off). On 2026-12-14 they were checked against real files; what
that found is below and in `docs/roadmap.md`. To repeat it:

- **Where the files are:** shallow clones of `CoderLine/alphaTab` (`packages/alphatab/test-data`,
  folders `guitarpro3` to `guitarpro7`, one small file per feature in each version) and
  `Perlence/PyGuitarPro` (`tests`). **Don't copy them into the repository:** their licences are
  unclear, and `tests/fixtures` is for files the owner made. Keep them outside it.
- **A throwaway loader:** a small cargo project outside the repository that depends on
  `adua-formats` by path, calls `fileio::load_song` on each file and prints what it holds (bars,
  tracks, tempo and, for each beat, its notes and marks). Nothing from it is committed.
- **What to compare:** the same feature file across versions (`notes.gp3`, `.gp4`, `.gp5`, `.gpx`);
  alphaTab's own assertions for each file (`test/importer/Gp3Importer.test.ts` and its siblings, and
  `GpImporterTestHelper.ts`); and, for `.gp3` to `.gp5`, whether reading ends exactly at the end of
  the file, the strongest sign the layout is followed throughout.
- **A `.gp` opened and saved again:** load each file, save it, and compare what Adua holds before
  and after, then the XML inside (`Content/score.gpif`). A count of tags before and after is only a
  lead; look at each difference by eye. Opening the saved file in Guitar Pro is the real test.
