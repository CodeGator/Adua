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

- [ ] Drum kits: the built-in sound voices Jazz and Metal as its own approximations (`DrumKit`,
  `Voicing` in `synth.rs`, 2026-12-18; the + menu of a drum track adds them). Their numbers were set
  by reasoning, checked by tests (each kit differs from the standard one, as described), and heard
  in a drums-only file the owner found clear but subtle (2026-12-18). Guitar Pro 8 plays kits named
  Jazz or Metal as its standard kit, so there is nothing of its to match. Every other kit (Guitar Pro 8's "All Sounds" library: Kit Samba,
  Africa, Latino, Bongos N Congas) plays as the standard one, and a track can't be given those, only
  copies of its own (see `gp-checks.md`). A MIDI device plays the one kit (all three are program 0
  in Guitar Pro 8's files). More kits (electronic, brush, rock) are more rows of numbers.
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
- [ ] A long `.gpx` saved by Guitar Pro 8, to lift the size limit: a song too
  large for the format as Adua writes it (about 4 MB, roughly 200 to 600 bars) is refused with
  "Save it as .gp instead".
- [ ] 29 of the `.gp3` and `.gp4` files leave 4 unread zero bytes after the last bar: taken to be
  padding (every bar before lines up), not confirmed.
- [ ] A `.gp3` or `.gp4` with an alternate ending over two bars, ideally with the same song saved as
  `.gp5`: in the old formats each bar stores the ending's number, and a second bar restating the
  number of the ending before it (which is not closed by a repeat) probably continues that ending.
  `alternate_endings` in `gpimport.rs` gives such a bar no ending, so it plays on every pass. The
  reference library `slundi/guitarpro` continues it (its tests, read 2026-12-18); no real file of
  theirs or alphaTab's shows the case, so it is from the code only. Guitar Pro 8 can't save `.gp3` or
  `.gp4` (tried), so a file has to come from older Guitar Pro.
- [ ] A `.gp3` with a tremolo bar: its one number is read as how far the bar dips (100 a whole tone,
  as in a bend), from PyGuitarPro's description and a byte test, not from a real file.

## Other formats

- [ ] TablEdit import (`tef.rs`, format 3) leaves out chord diagrams, fingerings, tremolo and fade
  effects, quintuplets, and files protected with a password or from TablEdit's older layouts
  (refused with a message). Bars are read from TablEdit's reading list, so a repeat that jumps
  around in ways Adua has no sign for is read as the nearest repeat.
- [ ] Warn when saving as `.gp3`, `.gp4` or `.gp5` about what the format can't keep (idea from the
  reference library `slundi/guitarpro`, which reports it when writing older formats): for `.gp3`/`.gp4`
  every direction sign and any voice past the first, for `.gp5` any voice past the second, an ending
  whose passes the one stored number can't give back (passes 1 and 3), and in the old chord layouts the chord
  diagram's frets past the first. Check what the save already says before starting.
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

## Learning tools

- [ ] CAGED chords up and down the neck: a tool that shows how the five shapes (C, A, G, E, D) of
  a chord link along the neck, for a chosen root and type, on the guitar and also on the banjo and
  mandolin (and other tunings, as the fretboard views already follow a track's tuning). Not built;
  the Chords and Scales window (`chordscales.rs`) shows one chord or scale on a fretboard, and
  `fretboard.rs` draws the guitar, bass, mandolin and banjo necks, but nothing there knows the five
  shapes or lays them end to end. Open points: CAGED is a guitar idea in standard tuning, so on a
  banjo (open G, short fifth string) and a mandolin (fifths) the "shapes" would be the movable
  shapes of that tuning, found by search from the tuning rather than from a table (believed, not
  tried).

## Messages and errors

Today an error or warning (`notice.rs`: `error`, `warning`, `refuse`, `failed`) is queued as a box
and shown one at a time; once dismissed it is gone, and the status bar only repeats the last one.
Nothing carries where the problem is. Idea from the owner (2026-12-20); not built.

- [ ] A Messages window: a log of every error and warning (time, kind, text; capped at about 200)
  that `notice.rs` appends to, opened from the Help menu or by clicking the status bar text, with
  Copy and Clear buttons. Small. Build the log entry with an optional target from the start (below),
  as adding it later means changing every entry.
- [ ] Double-click a message to go to the cause: an optional target on each entry (a bar on a track, a
  track, a panel or Preferences page, or a file) and one `goto(target)` on `App`. Start with
  errors that know a score location (a bar that doesn't add up, a note out of range, a tie with no
  partner, import warnings; the same target would serve a future MCP server's refusals) and select
  and scroll to that bar. The existing Go To Bar code is believed to do the selecting (not
  checked). Later, one at a time: "Sound unavailable" opening Preferences on the audio page (needs a
  way to open a given page, not checked), and "Show in folder" for a failed save (`actions.rs` has
  an open-folder action). Errors with no place (a failed update, an Ollama timeout) stay plain text
  and do nothing on double-click.
- [ ] Many errors in one run (batch conversion, a folder of files) raise one box each: show one
  summary box ("12 files failed, see Messages") instead. Not known to be a problem yet; how
  batch and jobs report errors was not checked, so try a batch with several bad files first.

## Markup and Adua's own file

Three linked ideas from the owner (2026-12-20); none is built or started. Guitar Pro files have no
place for any of it, so 1 and 3 can only be saved through 2.

- [ ] A custom file format for what Guitar Pro files can't hold (markup, highlighting, lyric colours,
  and whatever comes later). Open points: whether it is a companion file beside the score (a score
  moved or renamed without it loses the extras) or a container holding the score and the extras
  (one file, but Guitar Pro can't open it); how an extra finds its place again if the score is edited
  elsewhere (by bar and beat, with a check that the score is the same one); a version number and
  unknown parts kept untouched, so an older Adua doesn't drop what a newer one wrote. A plain,
  documented format (JSON or similar) in `docs/development.md`.
- [ ] A markup layer: highlight or mark up a score (colour over notes, bars or ranges, perhaps pen or
  text notes) on a layer of its own that never changes the music. Full undo and redo; clear the
  whole layer at any time (with a way back, as one undo step); show or hide it; kept in the custom
  file. Open points: that printing and PDF export say whether the markup is included; that the
  layer is not written into a `.gp` file, and saving as `.gp` says so.
- [ ] Colour in the lyrics (a word, a syllable or a line), kept in the custom file. Open points: that
  the colour follows the lyric if the lyrics are edited, and what the Lyrics tool and any export
  (ChordPro, text) do with it: the text stays as it is, the colour is dropped, and the save says so.

## MCP server

- [ ] An MCP server (a separate stdio mode, such as `adua --mcp`, so the window and its tests are
  untouched) that lets the person's own AI client work with a score. Not built; nothing in the code
  is started. Decided with the owner (2026-12-20):
  - **Read and analyse first:** open a file, list tracks, bars, chords and key, run the Chords &
    Scales, key and capo tools, and the Guitar Pro compatibility checks.
  - **Then validated writes, never garbage:** narrow operations (add notes, set a chord, transpose a
    range), not "here is a whole file". Each goes through the checks AI answers already get (parse,
    then validate against the model) plus musical ones (bar lengths add up, notes in range and
    playable on the tuning and capo, ties consistent). A failure is refused with a plain message the
    caller can act on; nothing is half-applied. Work on a copy and save only when every check passes;
    with Adua open the change is one undo step, with it closed a new file is written beside the
    original. Prove two or three operations on `samples/Morning Walk.gp`, opened in Guitar Pro 8,
    before adding more.
  - **Off by default:** a Preferences switch for the server, and a separate one for writes; the
    README, the guide and the privacy policy must say what it exposes.
  - **Never the AI assistant:** no tool calls `ai_send` or any provider (Ollama, Claude Code, a key),
    and none reads the panel's history. The model is the caller's own, under the caller's own
    account and terms; Adua must not act as a gateway to someone's Claude sign-in. Don't add it.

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
