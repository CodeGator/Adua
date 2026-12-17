# Roadmap

**The one place for features and future work.** If it is something Adua could have, could do
better, or has been decided against, it is here and nowhere else. Other documents describe how
things work or why they were built that way; they hold no plans. Being listed here does not mean a
thing is agreed or planned: ask first (see `docs/handoff.md`). When something is built, take it off
this list; what is left of it stays as its own item. (Adopted 2026-12-14, as in Dunbrec; it replaced
`gp8-feature-gaps.md` and the lists of ideas in the handoff and the old `ai-design.md`, since
deleted.)

Where an item says how sure we are: **seen** means seen in a real file or in the app; **from the
code** means found by reading it and not tried; **believed** means less sure than that. Check the
code before starting an item, as one may be partly done.

Suggested first: nothing here is urgent. The Guitar Pro lists below are loose ends, most likely to
matter first; the other sections hold the bigger features. Anything under "Only if a file turns up"
waits for a file we don't have.

## Guitar Pro files

Checked 2026-12-14 against real files from alphaTab's `test-data` and PyGuitarPro's `tests`: 215
`.gp3` to `.gp` files, all of which open; none of them is in the repository (their licences are
unclear). What was checked in Guitar Pro 8, what it showed and how to repeat the check are in
`docs/gp-checks.md`. Put every file to open in `shots/`, references too.

### Gaps a user could meet (most likely first)

- [ ] Sound changes inside a bar: `.gp3` to `.gp5` cannot say where inside a beat a change falls (a `.gp` file's place is kept, even inside a bar's first beat); every drum kit (Jazz, Metal) plays as the one built-in kit, and a drum track cannot be given a kit from Guitar Pro 8's library (its "All Sounds" menu), only copies of its own (see `gp-checks.md`).
  A change to the sound a track already has is dropped when reading
  `.gp3` to `.gp5` (`place_sound_changes`), by design: it sounds the same, and old files may repeat
  the instrument on every mix-table change. None of the 22 `.gp5` files in `shots/old` has one
  (2026-12-17); to be counted again on real old files before deciding.
- [ ] Old files opened in the app: all 135 `.gp3` to `.gp5` files of alphaTab (96) and PyGuitarPro (39)
  were drawn (`--export`), turned into a playing schedule and into a MIDI file on 2026-12-17, with
  no failure, and about 45 of them were looked at by eye (effects, bends, harmonics, chords, keys,
  directions, staves, voices, ties, slides, strokes and the 12-track `nightwish.gp5`); they draw as
  they should (three flaws found there, a tempo and section name that overlapped, direction signs
  that collided and a track list that ran off the page, are fixed). The pitches scheduled were compared with the score's, bar by bar: 27 files differ in
  122 track-bars, all explained (harmonics, grace notes, tremolo picking, trills repeating a note);
  `Effects.gp3`/`4`/`5` bar 5 has a trill from fret 18 to a stored fret 1, which is what the file
  holds (read as alphaTab and PyGuitarPro do). Left: none was listened to;
  `fade-to-black.gp4` (10 tracks, 216 bars) isn't among the files fetched; alphaTab's
  `notes` and `fingering` files hold more beats than their bar's time signature (28 notes in one
  4/4 bar), which we draw in one bar and schedule past its end (Guitar Pro itself marks such a
  bar); and in `alternate-endings-section-error.gp5` the second bar is an "ending 2" with no repeat
  at all, which we skip (only 1 of 2 bars plays), not known to be what Guitar Pro does.

### Small or rare

- [ ] Mix table changes: chorus, reverb, phaser and tremolo are kept but not heard.
- [ ] Harmonics: pinch always sounds 19 above; an artificial harmonic written as 19 above may come
  back as 7 (same sound); a touch place between the table's frets is rounded; the score draws
  `<fret>` where Guitar Pro draws the touch point (`<17>`); the pitch of harmonics played was not
  listened to; not opened in Guitar Pro as a `.gpx`.
- [ ] Spelling: a `.gp` read back gives an automatically spelled note the spelling it was written
  with, not automatic.
- [ ] Chord diagrams: `.gp` writing not tried with a seven-string or other-tuned track. `.gp3` and
  the old `.gp4`/`.gp5` chord layout keep only the first fret: the formats have no room for more.
- [ ] Line breaks: `.gp` holds only a list of bars per line, so a "keep together" bar (from a `.gp5`)
  is not kept as such: with every line pinned the list is written, otherwise the lines are left to
  the page (before 0.27.0 one such bar made the whole song one line). Checked in Guitar Pro 8 2026-12-17: the converted file opens with four bars per line.
- [ ] Trills: GP8 always sets a speed (the owner knows no way to make one without), so a trill with
  none only comes from older Adua files or other programs and plays as thirty-second notes. A speed
  other than the four marks of GP8's slider (1/32 to 1/4) is read as the nearest; `.gp5` has no
  eighth or quarter notes (written as sixteenth), and `.gp` no sixty-fourth (written as thirty-second). Our `.gp` trills open in Guitar Pro 8 and look right (2026-12-17).
- [ ] Not compared with Guitar Pro 8: dynamics under the staff touching the numbered-notation
  lane; the Windows shortcuts for Action list and Expression text (Ctrl+Alt+E, Ctrl+Shift+E), ours
  by analogy with GP8's Mac ones; "Force 11-16" shows as on after reopening in Adua but not in GP8;
  chord kinds other than major, minor, dim, 7, maj7, m7, m(maj7), m7b5 and 7b5 have no `<Chord>`
  description, so GP8's Transpose doesn't rename them.

### Only if a file turns up

- [ ] A file saved from Guitar Pro 8 with a volume or pan change partway through a track: `.gp`
  files don't keep mix table changes, and alphaTab's samples hold none to see how GP8 writes one.
- [ ] A file saved from Guitar Pro 8 with a track's Show Diagrams off: `.gp` files don't keep it
  (none of alphaTab's 49 `.gp` files has one).
- [ ] A file saved from Guitar Pro 8 with a thumb on a chord diagram: `.gp` writes a thumb as no
  finger, as the name GP8 uses for it isn't known.
- [ ] A `.gpx` saved by Guitar Pro 6 itself (a `.gpx` of ours opens in GP8).
- [ ] A `.gp5` 5.00 file: the 5.00 track header (15 bytes of sound bank, not 16) was worked out
  from `Demo v5.gp5` and has no test of its own.
- [ ] A long `.gpx` saved by Guitar Pro 8, to lift the size limit (see "Put aside").
- [ ] 29 of the `.gp3` and `.gp4` files leave 4 unread zero bytes after the last bar: taken to be
  padding (every bar before lines up), not confirmed.
- [ ] A `.gp3` with a tremolo bar: its one number is read as how far the bar dips (100 a whole tone,
  as in a bend), from PyGuitarPro's description and a byte test, not from a real file.

## Other formats

- [ ] TablEdit import (`tef.rs`, format 3) leaves out chord diagrams, fingerings, tremolo and fade
  effects, quintuplets, and files protected with a password or from TablEdit's older layouts
  (refused with a message). Bars are read from TablEdit's reading list, so a repeat that jumps
  around in ways Adua has no sign for is read as the nearest repeat.
- [ ] Power Tab import (`ptb.rs`, versions 1.5 and 1.7) leaves out rhythm slashes, chord diagrams,
  floating text, volume swells, tremolo bars, triplet feel, the bass score's own bar lines (its
  basses are read as if they lined up with the guitars' bars), and files older than 1.5.

## Playing and recording

- [ ] MIDI capture: real-time recording against the metronome isn't built. Note entry from a MIDI
  keyboard is written but has never been tried with a real device (the owner has none).
- [ ] Add Harmony: warnings outside a singing range.
- [ ] MIDI output: bends, slides and vibrato are sent as pitch bend (per channel, not per note) only
  when no other note of the channel sounds with them, so notes that move play on the track's 2nd
  channel; MPE (a channel per note) would lift that if people ask. A drum track's fret is the General
  MIDI drum note on channel 10 with no program change; imported files with another drum map are
  untried on a real synth. Linux and macOS are untried. A device keeps a lowered master volume if Adua is closed with it; the controller
  tops out at 127; a track's volume applies from the next note.
- [ ] MIDI output of bend and whammy curves (and the "Hear it" button in their windows): the pitch
  bend messages are built from the same curve the built-in sound follows, which is measured, but no
  MIDI device has heard them.
- [ ] Tracks added or removed during playback are heard from the next Play (a removed one plays on).

## AI assistant

The rules are in `docs/handoff.md` ("Decisions to keep"). Built: Suggest Chords, Ask about this
passage (the panel), and Help (answers from the user guide).

Trials that settled things (2026-11-27, one run each): chords for four short lyrics worked with
Claude Code `sonnet` (all four, about 2 s each, usable) but not with Ollama `qwen3.5:4b` (thinking
on: 2 of 4, 44 to 98 s; off: words garbled in 2 of 4). So Suggest Chords asks Claude only, and its
reply's words are never used: the chords are checked and put on the person's own lines. Tidying
pasted tab: four damaged copies of 75 beats; plain clean-up code read 75 in three, Claude 75, 54, 69
and 75 (errors imported without complaint), the local model at most 67, so the importer was taught
the clean-up rules instead (`textmidi.rs`; ragged columns are not handled). Ollama's thinking is left
on, and `qwen3.5:4b` then sometimes sends an empty answer.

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

The owner likes these but they aren't ready: don't start unless asked.

- [ ] Songwriting tools: a lyric view with syllable counts, a rhyme scheme and a rhyme finder. The
  CMU Pronouncing Dictionary (2-clause BSD) is American English only and has no word frequencies;
  none chosen.
- [ ] A chord chart from a song (File > New Chord Chart from Song; medium): a separate file with no
  link back to the score, so editing the score never changes the chart (settled 2026-12-09). It
  assumes a vocal track and a guitar track, bars marked with section names, and chord names already
  on the guitar beats (no guessing names from notes; `theory::identify` could later). Steps: cut
  sections at the markers, join lyric syllables into words, put each chord above the syllable on or
  after its beat, write singing-free bars as bar lines, write a repeated chord once, fill in key,
  time and title. Repeats go in the chart's map as extra entries, not by copying sections. Open:
  where a lyric line ends (the score has no lyric lines; a setting is likely) and verse 2 with
  different words.
- [ ] A lead sheet from a song (File > New Lead Sheet from Score; raised 2026-12-09 from a worship
  lead sheet the owner showed: melody on one treble staff, typeset chord symbols, two stacked lyric
  lines, boxed section labels, endings, cues, a key box). A one-off copy as an ordinary score with
  the melody track, the guitar's chord names copied onto it, the lyrics and a lead-sheet layout; it
  shares most work with the chord chart. Missing, biggest first: several lyric lines per track (a
  beat holds one syllable; Guitar Pro keeps several, check before relying on it), typeset chord
  symbols (they draw as plain text), a view showing another track's chord names over the vocal staff,
  and the page furniture. A single-verse version is far cheaper; the owner said not to tackle it yet.
- [ ] Chart playback, an idea recorder, drafts and spare lines, a song catalog (no notes beyond the
  names).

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
