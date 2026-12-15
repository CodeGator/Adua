# Roadmap

**The one place for features and future work.** If it is something Adua could have, could do
better, or has been decided against, it is here and nowhere else. Other documents describe how
things work or why they were built that way; they hold no plans. Being listed here does not mean a
thing is agreed or planned: ask first (see `docs/handoff.md`). When something is built, take it off
this list; what is left of it stays as its own item. (Adopted 2026-12-14, as in Dunbrec; it replaced
`gp8-feature-gaps.md` and the lists of ideas in the handoff and `ai-design.md`.)

Where an item says how sure we are: **seen** means seen in a real file or in the app; **from the
code** means found by reading it and not tried; **believed** means less sure than that. Check the
code before starting an item, as one may be partly done.

Suggested first: the Guitar Pro 8 checks under "Still to check" that are left: the sound change
a `.gpx` (needs Guitar Pro 6), the `.gp5` we write for a multi-track song with silent bars, and
the line fit noted under Still to check. Checked in GP8 already (2026-12-15): chord diagrams with
barres in `.gp5` and `.gp`, bends, the whammy bar, the drum tab lane, grace notes in `.gp`, sound
changes inside a bar, tuplets, lyrics and multi-track songs (the last two had faults: see Still to
check). Put every
file to open in `shots/`, references too.

Two things can't go further without a file saved from Guitar Pro 8 (alphaTab's `.gp` samples have
neither): one with a volume or pan change partway through a track (Mix table changes), and one with
a track's Show Diagrams turned off (Chord diagrams on a track).

## Guitar Pro files

Checked 2026-12-14 against real files from alphaTab's `test-data` and PyGuitarPro's `tests`: 215
`.gp3` to `.gp` files, all of which open; what they hold was compared with what alphaTab's own
tests assert. None of those files is in the repository (their licences are unclear, and
`tests/fixtures` is for files the owner made); how to repeat the check is in `docs/development.md`.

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
  sixteenth (an x) as written. A trill's speed is discarded (not looked at again).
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
  and written to MIDI files, and listed and edited in the Sound Changes window (by bar and beat). Left:
  a change to the sound a track already has is ignored; a drum track's changes are still
  kept as the file had them; the change is put on the first track voice's beat at or after its
  place, so one that falls between that voice's beats moves to the next; opened in Guitar Pro 8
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
### Saving, and opening then saving again

- [ ] Whammy bar: the beat keeps the bar's points (`BeatFx::whammy_points`), read from `.gp4`,
  `.gp5` and `.gp`, drawn as a small graph, played and saved (checked on `whammy-advanced.gp` and
  `tremolo.gp`). Left: Guitar Pro sees a bar of four or more points squeezed into three values
  (Adua gets the exact ones back from the hidden note); there is no window to draw or edit a
  shape, only the usual dip on and off; the curve is played over the note's length, not the
  beat's; `.gp3` keeps only that there is a bar; the units (25 to a quarter tone, as for bends)
  are taken from alphaTab and sound right but are not checked against Guitar Pro (believed).
- [ ] Bends and the whammy bar: both keep their points and have a window with a graph to draw them
  in (`curveedit.rs`), and are read, drawn, played and saved as drawn (checked on the 92 alphaTab
  files, `whammy-advanced.gp` and `tremolo.gp`). Left: Guitar Pro sees a `.gp` curve of four or more
  points squeezed into three values (Adua gets the exact ones back from the hidden note, unless the
  amount was changed in Guitar Pro); the player follows at most 8 points of a curve; the whammy
  curve is played over the note's length, not the beat's; `.gp3` keeps only that there is a whammy
  bar; the whammy units (25 to a quarter tone, as for bends) are taken from alphaTab and sound right
  but are not checked against Guitar Pro (believed); the windows have no playback preview and were
  tried by hand only in a few places; the `.gp` writing hasn't been opened in Guitar Pro (seen, in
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
  over the six lines by drum. Left: the line of a sound GP7 didn't use is 0; a kit with its own lines
  (`drum-custom-lines.gp`, where the kick is on lines 1 to 4) comes back with the table's; the drum
  files' other property counts differ (not looked into). Also seen: the original's last bar holds
  one quarter note in 4/4, which GP8 pads with a rest when it opens the `.gp5` and shades red in
  our `.gp`, which keeps the notes as they are (the file's own, not a saving fault).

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
  doing when it converts a `.gp5`, not something we write. What hasn't been checked: a
  `.gpx` of ours. Files made for these on 2026-12-15, a `.gp`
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

## Other formats

- [ ] TablEdit import (`tef.rs`, format 3) leaves out chord diagrams, fingerings, tremolo and fade
  effects, quintuplets, and files protected with a password or from TablEdit's older layouts
  (refused with a message). Bars are read from TablEdit's reading list, so a repeat that jumps
  around in ways Adua has no sign for is read as the nearest repeat.
- [ ] Power Tab import (`ptb.rs`, versions 1.5 and 1.7) leaves out rhythm slashes, chord diagrams,
  floating text, volume swells, tremolo bars, triplet feel, the bass score's own bar lines (its
  basses are read as if they lined up with the guitars' bars), and files older than 1.5.
- [ ] Instrument (sound) changes: drum kits. (Changes inside a bar are under Guitar Pro files.)

## Playing and recording

- [ ] MIDI capture: real-time recording against the metronome isn't built. Note entry from a MIDI
  keyboard is written but has never been tried with a real device (the owner has none).
- [ ] Add Harmony: warnings outside a singing range.
- [ ] MIDI output: a device keeps a lowered master volume if Adua is closed with it; the controller
  tops out at 127; a track's volume applies from the next note.
- [ ] Tracks added or removed during playback are heard from the next Play (a removed one plays on).

## AI assistant

The rules are in `docs/ai-design.md` (which also keeps each idea's design). Built: Suggest Chords,
Ask about this passage (the panel), and Help (answers from the user guide).

- [ ] Lyrics syllables: paste plain lyrics and split them into syllables for the Lyrics tool; the
  syllables must rejoin to the same words (small; not built as far as I can see).
- [ ] Name the sections: suggest Intro, Verse and Chorus markers from the repeat structure and the
  chords (small).
- [ ] Fix messy tab: the model tidies pasted ASCII tab, then the existing importer reads it, so the
  AI never writes the score (medium).
- [ ] Practice material: "a 4-bar blues lick in A", returned as bars and shown as a preview; needs a
  validator that also repairs (large).
- [ ] Alternative fingerings: mostly a search the app can do itself, perhaps without AI (medium).
- [ ] Explain a notation warning: low value on its own (small).
- [ ] Slow local answers: about 100 s per answer from Ollama on an 8 GB card (RTX 3060 Ti). Options
  not tried: an 8K context, a smaller model, `think: false` for qwen3.

## Shelved ideas

The owner likes these but they aren't ready: don't start unless asked. The notes are in
[chart-from-song.md](chart-from-song.md).

- [ ] Songwriting tools: a lyric view with syllable counts, a rhyme scheme and a rhyme finder.
- [ ] A chord chart from a song (File > New Chord Chart from Song): a separate file with no link
  back to the score (settled 2026-12-09).
- [ ] A lead sheet from a song (File > New Lead Sheet from Score): needs several lyric lines per
  track and typeset chord symbols; a single-verse version is far cheaper.
- [ ] Chart playback, an idea recorder, drafts and spare lines, a song catalog.

## Put aside (decided against, don't propose again)

- File password protection (23 November 2026).
- Showing a grand staff's clef changes (9 December): the notes don't remember their staff, so it
  would mean reworking how grand staves are stored. They are kept on saving a `.gp`.
- Numbered notation in `.gpx` and `.gp5` (9 December): those formats have no place for the
  setting (`.gp` keeps it). Drums have none, as in Guitar Pro 8.
- Lifting the `.gpx` size limit (9 December): a song too large for the format as Adua writes it
  (about 4 MB for one file, roughly 200 to 600 bars) is refused with "Save it as .gp instead". It
  needs a long `.gpx` saved by Guitar Pro 8, which we lack.
- Drum stick and brush stroke types, and own sounds for percussion sharing one noise (4 December).
- A violin view.
- Signing the installer (not anytime soon).
- Grouping the last loose fields of `App` (M9 is otherwise done).
- Asking the owner to try Suggest Chords; the `*` once seen right after opening a file; a test with
  Claude through an API key (it needs prepaid credits the owner won't buy).
- Natural language in the command palette (dropped 27 November 2026: a box that takes any request
  promises more than it can do).
- Writing a whole song or arrangement with AI, anything that listens to audio, and training or
  tuning on the person's files.
- Sound production, per the README: recorded sound banks (RSE), song mastering, signature sounds,
  amps and effects (pedalboard), saved sound presets; line-in; audio tracks and backing tracks;
  Fretlight guitar support; mySongBook (Arobas's online score store).
