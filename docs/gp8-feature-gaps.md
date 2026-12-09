# Guitar Pro 8 features not yet in Adua

Compiled 2026-11-20 from the Guitar Pro 8 user guide
(<https://www.guitar-pro.com/docs/gp8/basics>); trimmed 2026-12-09 to what is still open. Every
other feature in that guide is built (see `docs/handoff.md` and the user guide for what each does).
Check the code before starting work on an item, as one may be partly done.

## Still open

- **TablEdit import** (`tef.rs`, format 3) leaves out: chord diagrams, fingerings, tremolo and
  fade effects, quintuplets, and files protected with a password or from TablEdit's older layouts
  (refused with a message). Bars are read from TablEdit's reading list, so a repeat that jumps
  around in ways Adua has no sign for is read as the nearest repeat.
- **Power Tab import** (`ptb.rs`, versions 1.5 and 1.7) leaves out: rhythm slashes, chord diagrams,
  floating text, volume swells, tremolo bars, triplet feel, the bass score's own bar lines (its
  basses are read as if they lined up with the guitars' bars), and files older than 1.5.
- **MIDI capture.** Real-time recording against the metronome isn't built. Note entry from a MIDI
  keyboard is written but has never been tried with a real device (the owner has none).
- **Instrument (sound) changes.** Not done: changes within a bar (kept on saving, not listed or
  played; no file of ours has one, so how Guitar Pro 8 writes its position is unknown), `.gp5`,
  drum kits.
- **Design mode.** A separate layout for each view, as Guitar Pro 8 has, is left out.
- **`.gpx` size.** A song too large for the format as Adua writes it (about 4 MB for one file,
  roughly 200 to 600 bars) is refused with "Save it as .gp instead". Dropped by the owner
  (2026-12-09): it needs a long `.gpx` saved by Guitar Pro 8, which we lack.

## Not doing

- **File password protection** (decided 2026-11-23).
- **Showing a grand staff's clef changes** (decided 2026-12-09): the notes don't remember their
  staff, so it would mean reworking how grand staves are stored. They are kept on saving a `.gp`.
- **Numbered notation in `.gpx` and `.gp5`** (decided 2026-12-09): those formats have no place for
  the setting (`.gp` keeps it). Drums have none, as in Guitar Pro 8.
- **Drum stick/brush stroke types** and own sounds for percussion sharing one noise (dropped
  2026-12-04).

## Probably never (sound production, per the README)

- Recorded sound banks (RSE), song mastering, signature sounds, amps and effects (pedalboard),
  saved sound presets
- Line-in, audio tracks / backing tracks
- Fretlight guitar support
- mySongBook (Arobas's online score store)
