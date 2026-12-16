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

Suggested first: nothing here is urgent. The Guitar Pro lists below are loose ends, most likely to
matter first; the other sections hold the bigger features. Anything under "Only if a file turns up"
waits for a file we don't have.

## Guitar Pro files

Checked 2026-12-14 against real files from alphaTab's `test-data` and PyGuitarPro's `tests`: 215
`.gp3` to `.gp` files, all of which open; none of them is in the repository (their licences are
unclear; how to repeat the check is in `docs/development.md`). What was checked in Guitar Pro 8,
and what it showed, is in `docs/gp-checks.md`. Put every file to open in `shots/`, references too.

### Gaps a user could meet (most likely first)

- [ ] Fermatas: one placed between the first track's beats is dropped; one made in Adua is always
  the medium kind; `.gp5` has none (believed).
- [ ] Chord diagrams: `.gp` writes a thumb as no finger (the name Guitar Pro 8 uses isn't known;
  needs a file with one).
- [ ] Stem directions, per-beat pickup volume and tone, and bar `XProperties` are kept on the song,
  track, master bar and bar but not on beats and notes (`gp-keep-design.md` lists them; small
  playback and drawing differences).
- [ ] Bends and the whammy bar: the player follows at most 8 points of a curve; the whammy curve
  plays over the note's length, not the beat's; `.gp3` keeps only that there is a whammy bar;
  the whammy units (25 to a quarter tone) are from alphaTab, not checked against Guitar Pro
  (believed); the curve windows have no playback preview.
- [ ] Sound changes inside a bar: a change to the sound a track already has is ignored; a drum
  track's are kept as the file had them; a change between a voice's beats moves to the next beat.
- [ ] Drum files: the drum-tab line of a sound Guitar Pro 7 didn't use is 0; a kit with its own
  lines (`drum-custom-lines.gp`) comes back with the table's; the drum files' other property counts
  differ (not looked into).
- [ ] Old files opened in the app: none of the 215 was played and drawn, only loaded; compared by
  eye, not exhaustively (`fade-to-black.gp4`, 10 tracks and 216 bars, wasn't checked bar by bar).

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
- [ ] Line breaks: whether `.gp` keeps `line_join` hasn't been looked at; "keep together" tested
  on our own files only.
- [ ] A grace note's trill speed is discarded.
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
- [ ] A `.gpx` saved by Guitar Pro 6 itself (a `.gpx` of ours opens in GP8).
- [ ] A `.gp5` 5.00 file: the 5.00 track header (15 bytes of sound bank, not 16) was worked out
  from `Demo v5.gp5` and has no test of its own.
- [ ] A long `.gpx` saved by Guitar Pro 8, to lift the size limit (see "Put aside").
- [ ] 29 of the `.gp3` and `.gp4` files leave 4 unread zero bytes after the last bar: taken to be
  padding (every bar before lines up), not confirmed.
- [ ] Drum kits' instrument (sound) changes.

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
