# Keeping a Guitar Pro file's own settings

Built in `crates/adua-formats/src/gpkeep.rs` (plan agreed 2026-11-27, finished and checked in
Guitar Pro 8; per-beat settings added 2026-12-16 in `.gp` and `.gpx`). This is the contract: what
is kept, and when a kept setting stops being written. Change a rule here and in the code together.

## The problem

Adua reads a `.gp` file into its own model and writes a new file from that model, so whatever the
model doesn't hold is gone: the stylesheet (most of it), fonts, view settings, master effects, track
sounds and effects, bars per line, automations, header and footer text, the pickup bar and more. A
song that goes to Adua and back to Guitar Pro would come back with its notes but not as it was.

## Goals

1. Open a `.gp` file, save it without changes, and lose nothing Guitar Pro uses.
2. Edit it, and lose only what the edit makes wrong (dropped silently: owner's decision).
3. Never write a file Guitar Pro can't open. A lost setting is better than a broken file.

Not goals: showing or editing the kept settings in Adua; keeping them in `.gp5`, MIDI or MusicXML
exports.

## The approach

Holding the original XML and patching it on save was rejected (every edit would have to map back
onto it, and Guitar Pro shares identical notes and beats between places); so was adding every Guitar
Pro setting to our model (huge, and never complete). Instead **the song, each track, each master
bar and each bar carry an optional block of kept settings** (`kept: Option<Arc<Kept...>>`, skipped
by serialization). Because it sits on the object, it goes wherever the object goes: undo and redo,
moving, duplicating and deleting tracks, deleting bars, copying. `Arc` keeps the undo history small.

## Rules

Each kept item is written back **until the thing it depends on changes**; the block records what our
model held when the file was read.

| Kept item | Owner | Written back while | Otherwise |
|---|---|---|---|
| `Preferences.json`, `meta.json`, `MultiVoice`, an empty title | Song | Always (the title while unchanged) | |
| Stylesheet entries | Song | Setting by setting: the original value, unless ours differs from what it was on opening | Our value |
| Header and footer text | Song | Our header and footer settings are unchanged | Ours |
| Master effects | Song | Always; their changes over time are on the master bars | |
| Pickup bar | Master bar (`pickup`) | It is still the first bar | Off |
| Sound engine, sounds, effects, `UseOneChannelPerString`, MIDI channels | Track | The instrument is unchanged. Further sounds are the song's own (`sounds.rs`); the file's words for each are kept | Ours (MIDI); further sounds are written |
| Instrument set, notation, transposition, tuning of an instrument without strings | Track | The instrument is unchanged (a drum kit: while it has every sound used) | Ours |
| Mixer strip numbers | Track | Number by number: volume, pan and equalizer only if changed | Ours |
| Mixer, effect and sound automations | Bar, or master bar for master effects (they name a bar) | They move with their bar and go when it is deleted. A change at the very start of the song stays at the start, until a bar's own change comes to that place. A moved mixer control loses its changes; a change to a sound the track doesn't have is left out | Dropped |
| Flats or sharps choice | Master bar | The key is unchanged | Ours |
| Clefs and octave signs of a grand staff | Bar | The track has a grand staff; a bar added later takes the clef before it | Ours |
| A chord's `<Item>`: fingering and description | Track | Fingering: the diagram's frets are unchanged. Description: the chord keeps its name | Ours (a description for the kinds we can make) |
| Bar and beat settings (bar `XProperties`; per-beat pickup volume and tone, stem directions) | Bar, beat | The object exists; stem directions only while its notes are unchanged | Left out |
| Bars per line | Song and track | The number of bars is unchanged | Ours |
| Zoom | Song | Always | |
| Score views, view stylesheets, layout and part configuration | Song | The same number of bars, and the same tracks in the same order with the same names, instruments and staves shown; the score's own newer stylesheet also needs unchanged style settings | Ours |

Special cases:

- **A new bar** made from its neighbour (Insert Bar) starts with nothing kept, as it already starts
  without the neighbour's section name and repeats.
- **A duplicated track** keeps its sound and automations.
- **Bars pasted from another song** keep their bar settings, not automations that name a sound the
  track doesn't have.
- **Hidden marks:** the stylesheet and extra marks Adua already stores in the file
  (`style_from_xml`, `extras.rs`) stay as they are and win over kept values.
- **Saving more than once** needs nothing special: the song keeps what was read from the file it was
  opened from, and the rules go on comparing with that.

## Testing

- `gpkeep.rs` has a round-trip test that saves each fixture unchanged and lists every difference
  against an accepted list (`ACCEPTED`); the list should only shrink.
- Unit tests for each rule: unchanged keeps it, the change it depends on drops it. Edit tests:
  delete, insert, paste and move bars and tracks, then check the file still reads and its
  automations sit on the right bars.
- Fixtures must be files the owner made (`tests/fixtures/gp8/`). **No copyrighted song goes into the
  repo.**

## Risks

- **Mixed content.** We write revision 12025; Guitar Pro 8 writes 13008. Guitar Pro has accepted
  kept GP8 settings so far.
- **Order of XML elements** may matter to Guitar Pro: kept elements go back in their original places.
- **Sounds of new tracks.** We write instruments other than drums as `Midi/<name>`; what Guitar Pro
  8 does with each has not been checked one by one (it once swapped our drum sound name for a piano;
  fixed).
