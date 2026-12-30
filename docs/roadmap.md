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

## Comparing scores

- [ ] A diff view of two scores (idea, 2026-12-29). Not built. It compares the music, not the files:
  File > Compare With... opens another score (`.gp` or anything else Adua reads) against the current
  one; a list of differences in plain words ("Steel Guitar, bar 7, beat 2: fret 3 → 5") jumps to
  the bar clicked; changed bars are tinted in the score, with next and previous. Read-only. The hard
  part is lining up: bars have to be matched as a text diff matches lines, so an inserted bar reads
  "bar 5 added" and not every later bar as changed, and tracks paired when one is added, renamed or
  moved. The list has to stay readable when there are hundreds of small changes. Only what Adua
  reads is compared, so it doesn't replace opening a saved file in Guitar Pro. Not in this first
  form: scores side by side with linked scrolling, layout and stylesheet differences, copying a bar
  across, merging.

## Fingering

- [ ] Re-finger, what is left (built in 0.36.0: Tools > Re-finger, `refinger.rs`): its costs were set
  by reasoning and tried on two small pieces, not by a player and not against a body of good tabs
  (strip their places, re-finger, see what differs). On `Morning Walk.gp` it opens one fretted E in bar 7 to make a
  shift, which a player may not want for the sound. Not built: the same placing on import (today
  pitches are placed beat by beat, lowest fret first: `place_pitches` in `textmidi.rs`), pinning
  notes and recalculating around them, which finger to use, a look at where the other voices hold
  the hand, and bowed instruments (violin).

- [ ] Violin fingerboard view (idea, 2026-12-29): a read-only view of the four strings, without
  frets, lighting each note as the song plays with its string, position and finger, worked out as
  it is viewed, so the file doesn't change. Finger numbers already in the score come first. It can
  build on `refinger.rs` (a violin is tuned as a mandolin), which still needs: a first placing
  from pitches alone, with no leaning towards a written one; which finger, by position and high or
  low placing; double stops on neighbouring strings; a preference for first position, fewer open
  strings in slow passages, and bowing. Label it a suggestion, and compare it with a published
  fingered edition (Bach's Preludio, BWV 1006) before relying on it.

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

## Sound and effects

Ideas from the owner and from talking them through (2026-12-30), after Guitar Pro 8's sound engine
(RSE) and its effect chain. Adua's instruments are modelled in code (`synth.rs`), with no
recordings. The effects need none either. How they work: `docs/effects-design.md`. The pedals are to be Adua's own, with their own names
and drawings, not copies of Guitar Pro's.

- [ ] Effect chain (begun 2026-12-30: a reverb and a tape delay to a sound, in the Track panel, heard in the
  built-in sound; saved in `.gp` as Guitar Pro 8's Ambience (`gpeffects.rs`), its only effect read; checked there for a
  steel guitar, under Guitar Pro's own sound name; not checked for other instruments or `<ByPass />`
  as "off"; only the steel guitar gets Guitar Pro's EQ and compressor with it (others may be quiet
  there); an overdriven guitar stays on MIDI, and orchestral further sounds keep our names): simulated effect pedals on a sound, in an order, each added, removed, moved,
  switched off and adjusted. As in Guitar Pro 8 it belongs to a sound, not the whole track, so a
  track that changes sound can change chain. Reverb, chorus, delay and EQ first (`synth.rs` already
  applies an `Equalizer`); distortion, compressor, phaser, tremolo, wah and pitch could follow, and
  guitar and bass amps (the electric sounds' overdrive and cabinet are built in today and could
  become pedals). Edited in the Track panel as slots under the sound, each with a picker, on/off
  and a menu, with a row of small icons when closed. Before designing it, look at what a `.gp`
  from Guitar Pro 8 stores for its chain, and whether pedals can carry over either way.
- [ ] Pedalboard window: floats, opened on demand. A full editor of the same chain as the Track
  panel: drawn pedals whose knobs and switches work, add from a shelf of pedals, remove, reorder,
  copy and paste, for each track's sounds. A change in either place shows in the other. Needs the
  effect chain.
- [ ] Mastering chain: one chain over the whole song (Guitar Pro 8's "Mastering" beside "Current
  track"), for instance a shared room reverb. Needs the effect chain.
- [ ] SoundFont (`.sf2`) instruments: recorded instruments from a bank, for sounds closer to real
  ones (piano, drums and orchestral most of all). The built-in sound stays the default. Open: ship
  a bank (its licence must allow it, and good ones can be hundreds of MB) or only let people choose
  their own file.

## Learning tools

- [ ] Chord fingerings for strings other than six, outside Chords & Scales: the chord search
  (`chordshape.rs`, `voicings_n`), Chords & Scales (with its CAGED tab and Put on beat) take any
  number of strings (tried on the seven-string guitar, bass, ukulele, mandolin and banjo) and know a
  banjo's short string (played open, never fretted, in a diagram; a moved CAGED shape plays it open
  only if its note is in the chord). A score draws a beat's diagram from its notes for any string
  count, so Put on beat gives a mandolin, banjo or bass beat its name, notes and diagram (kept in
  `.gp` files in a test; not looked at in Guitar Pro 8). Left: a *chosen* fingering kept apart from
  the notes, `Beat.chord_frets`, is exactly six frets (the chord editor and chord library set it;
  `gp5write.rs`, `gpif.rs` and `gpifwrite.rs` store it for six-string tracks), so those stay
  six-string; a fingering for another string count is a change to the file formats and needs a
  check in Guitar Pro 8. Chord charts (`chart::shape`) and the Circle of Fifths' hover diagram and
  Play are six-string too (the circle is not a file-format matter, so it could follow the track).
  Add Harmony not checked. Never tried by a player: all of it on the instruments other than the
  guitar (the tests check that every chord type on every root sounds exactly its notes, that G, C,
  D, A and Em match the usual mandolin and banjo chords, and that each CAGED shape is its chord);
  nobody has heard them play. Chords with five or more different notes (9b5, alt) have no shape on
  the four-string instruments, so the window says none was found.

## Markup and Adua's own file

Three linked ideas from the owner (2026-12-20). Guitar Pro files have no place for them, so
lyric colour can only be saved through the file format (the first item), whose design is settled
but not written in code. The markup layer (second item) is built in its first form and is not
saved at all, so it needs no file format.

- [ ] A custom file format for what Guitar Pro files can't hold (lyric colours,
  and whatever comes later; not the markup layer, which is never saved). **Decided and written down 2026-12-20**: a JSON companion file beside
  the score, `<score file name>.adua`, written with the score only when there is something in it,
  with a version, a fingerprint of the score's music and a shape check on opening, and unknown or
  newer parts kept untouched (the format and the opening rules are in "Adua's own file" in
  `docs/development.md`). Not built: the `companion` module in `adua-formats`, its tests, and the
  saving and opening in the app (a message for each opening case). Left open: what a person sees
  when extras exist but the score has changed (a window or only the status line), and whether
  Preferences needs a switch to stop companion files being written.
- [ ] Markup layer, what is left (decided 2026-12-20: **never saved**, so no companion file for it).
  Built in 0.33.0 (`markup.rs`, `markupui.rs`, the Markup tab): freehand ink over the pages, with
  a red, blue, green and orange pen (four widths), a highlighter (five colours) and an eraser that
  need no selecting, Show/Hide, Clear, and undo and redo of their own; it prints and exports while
  it shows; with the markup shown and a tool in hand the app is in markup mode (the mouse draws, the
  panels are hidden and the other ribbon tabs shut, the score has a border and a note with Done,
  the keyboard doesn't edit; playing, zoom, layout and the Tracks panel still work; Esc leaves it); it never touches the file,
  the music's undo or the "modified" mark, stays with its tab and is gone when the score closes.
  Ink belongs to a page and a place on it, so it doesn't move when the score is changed. Not built:
  text notes, straight lines and shapes, a warning on closing a score that has markup (only a
  status line when a tool is picked), shortcuts, a stylus's pressure. Tried by the owner with a
  mouse, printed on paper with a score, and with floating panels (0.34.0 hides them in markup
  mode); a pen tablet and a touch screen are not wanted (the owner uses a mouse). Chord charts have
  no markup.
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
