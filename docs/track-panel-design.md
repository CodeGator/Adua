# The rest of Guitar Pro 8's track panel: design

Status: 2026-11-28. The owner pointed out the gap, asked for this write-up and **approved the
stages, their order and what is left out** (headings below still say "proposed"). **Stage 1 is
built** (`Track::transpose`, `written_key`, More/Less in `side.rs`; the notation, the key
signature on each staff, numbered notation and `.gp` files follow it; the tuning is written
without octave numbers). Files with transposing instruments (trumpet, saxophone) now show their
written notes, where they showed the sounding ones. Drums and grand staves ignore it. **Checked
by the owner (2026-11-28):** a file saved here with "C played as" B flat showed the same in GP8
(three sharps, the notes a step higher, the tab unchanged), and its bass showed in the right
place. Very low notes then ran into "let ring"
and the tablature; fixed the same day (`staff_room` in `score.rs`: each line of music makes room
for notes far above or below a staff, as it did for drums).

**Stage 2 is built** (2026-11-28; `Track::midi`, `midi::connections` and `midi::playing`,
`midi_rows` in `side.rs`). **Checked by the owner in GP8 (2026-11-28):** the ports and channels of
a file saved here showed the same there. GP8 showed "Force 11-16" off although the file had it on;
switched on there and saved, its file held the same MIDI settings as ours, and it showed off again
on reopening that file. So GP8 doesn't bring the setting back from its own file either, at least
here, where the other track was set to channels 13 and 14 (whether that clash is the reason wasn't
tested). We do bring it back. From a file the owner saved in GP8:
`MidiConnection` holds the port (from 0), `PrimaryChannel` and `SecondaryChannel` (from 0) and
`ForeOneChannelPerString`, which is "Force 11-16" (the channels stay as they were, greyed out; its
information button says "Use a channel by string"). Port lists four ports named for the device; a
channel list reads "1: used by track 1", "5: not used", "10: drum tracks only". Our choices, not
GP8's as far as we know: notes with bends, slides or vibrato play on the 2nd channel; "Force
11-16" puts the highest string on 11 and so on down (strings past the sixth share 16); every port
goes to the one output, moving channels apart where two ports use the same ones (and giving up the
second channels if more than 15 are wanted); new and duplicated tracks take the next two free
channels. MIDI export uses the same channels (it writes no bends, so only the first). Stages 3 and
4 are covered below.

**Stage 3 is built** (2026-11-28; `Track::patch`, `gm.rs`, `sound_rows` in `side.rs`). **Checked
by the owner in GP8** the same day: sounds chosen here showed there, in a file of ours and in one
GP8 had saved, and so did the label, in its box and nowhere on the score. From the owner's check:
the sound list is the sixteen General MIDI
families ("[024-032] Guitar") with a submenu each; under the sound, "MSB: 0 - LSB: 0" opens
"Displayed label on score", "Bank", MSB and LSB. Choosing sound 27 changes the sound only, not the
track's name, icon or notation, and is saved as `Program` in the sound's `MIDI` element (GP8 left
`Name` and `Label` empty). **The speaker button is not a preview:** its tooltip is "Click to force
this sound. It will ignore other sounds and automations", saved as `ForcedSound`. With one sound on
a track and no changes of sound played, it would do nothing here, so it is left out (a file's
value is kept) unless the owner wants it. Our choices: the instrument list moved up under the
track's name; the built-in sound plays the nearest of its own to the sound chosen; the label is
kept but not drawn on the score; a stringed track read from a file is now the instrument its
instrument set says, whatever its sound. Stage 4 is covered below.

**Stage 4 is built** (2026-11-28; `Track::stringed`). **Checked by the owner in GP8** the same day:
the switches set here (off on the guitar, on on the bass) showed the same there. This finishes the
four stages. From the owner's check beforehand: the switch has no tooltip, starts on in a new score and was off in a file of ours;
switching it on changed nothing visible, and no difference was heard in three bars of let ring. It
is saved as an empty `<UseOneChannelPerString />` element in the track when on (before `IconId`).
In ours, on a stringed instrument: on, a note (let ring too) ends when another starts on its
string, in MIDI output as well as the built-in sound; off, it rings on until the same pitch sounds
again. A new track starts with it on; a file without the element opens with it off, as in GP8. The
guide's sorting of a beat's notes by string or by pitch isn't done. Greyed for other instruments,
whose value from a file is kept. The sample files were made again (`--convert demo`).

## The problem

Guitar Pro 8's TRACK settings (the Inspector's TRACK tab) have controls ours lack. From the
owner's pictures of Guitar Pro 8.1.5 (a steel guitar, MIDI sound engine):

| Section | Guitar Pro 8 | GuitarCraft today |
|---|---|---|
| Information | Colour, icon, name, short name | The same |
| Musical Notation | Notation buttons, one staff or grand staff | The same |
| | Tuning as "E A D G B E", play button | Tuning with octave numbers, play button |
| | **More** / **Less**: "Transposition tonality", with "C played as" (C) and "Octave" (One octave lower) | Missing |
| Sounds | **RSE** / **MIDI** switch, **+**, **A** | An instrument list only |
| | The sound: "1. [25] - Acoustic Guitar...", a **⋮** menu, a preview (speaker) button | The instrument list shows "1. Acoustic Steel Guitar" |
| | Bank: "MSB: 0 - LSB: 0" | Missing |
| Interpretation | Playing style, palm mute, accentuation, auto let ring, auto brush | The same |
| | **Stringed** switch | Missing |
| MIDI Settings | Port, 1st channel, 2nd channel, **Force 11-16** with an information button | Missing |

The **⋮** menu has Rename, Move up, Move down, Remove, Copy, Paste and Save as User Sound
Preset. With one sound on the track, all but Copy and Save were greyed out.

## What GuitarCraft keeps today

A `.gp` file's own values survive saving (`src/gpkeep.rs`, `KeptTrack`) while the track keeps
its instrument: `Transpose`, `Sounds`, `MidiConnection`, `AudioEngineState`,
`UseOneChannelPerString` and the changes of sound (`Automations`). They are stored as the file's
own XML: the model doesn't hold them, so they can't be shown or changed. Each control built here
needs a field in `Track`, read from and written to `.gp`, and saved in `.gc`; the kept XML must
then give way to the field once it is changed here.

From a file saved by Guitar Pro 8 (the demo's steel guitar):

```
<Transpose><Chromatic>0</Chromatic><Octave>-1</Octave></Transpose>
<MidiConnection><Port>0</Port><PrimaryChannel>0</PrimaryChannel>
  <SecondaryChannel>1</SecondaryChannel>
  <ForeOneChannelPerString>false</ForeOneChannelPerString></MidiConnection>
<Sounds><Sound><Name/><Label/><Path>Stringed/Acoustic Guitars/Steel Guitar</Path>
  <Role>Factory</Role><MIDI><LSB>0</LSB><MSB>0</MSB><Program>25</Program></MIDI>...</Sound></Sounds>
```

For MIDI output GuitarCraft assigns channels itself: one for each track in turn, drums on 10
(`midi::channel_for`), and it opens one output device.

## What the guide says

- [Transposition](https://www.guitar-pro.com/docs/gp8/score/track-settings/tonality-transposition):
  the first list picks "the note heard for a C displayed"; the octave is the same, one or two
  lower, or one or two higher. The notation adjusts. It doesn't say whether playback changes.
- [MIDI](https://www.guitar-pro.com/docs/gp8/audio/midi): up to four ports; by default two
  channels a track, so that effects don't disturb other notes (it doesn't name the "2nd channel"
  as the effects one); "force 11-16" uses one MIDI channel per string; percussion is on channel
  10; tracks sharing channels on a port share their instrument, volume and pan. MSB and LSB (0 to
  127) choose a bank on the MIDI device.
- [Sounds](https://www.guitar-pro.com/docs/gp8/audio/soundsetup/sound-settings): **+** adds a
  sound from the library, **A** opens the sound automations, and the three dots rename, move,
  delete, copy, paste or save a sound.
- [Interpretation](https://www.guitar-pro.com/docs/gp8/score/track-settings/track-interpretation):
  "Stringed Instrument" mode sorts a beat's notes by string (otherwise by pitch), lets notes of
  the same pitch sound together, and stops a note ringing past another on its string.

## What the owner's check of transposition showed (2026-11-28)

Choosing "C played as" B flat on a guitar changed only the written notation: the sound and the tab
stayed, the notes were written a whole step higher, and the key signature went from one sharp to
three. GP8 saved `Chromatic -2, Octave 0`: the two lists are one amount, the semitones from
written to sounding being `Chromatic + 12 * Octave`; "C played as" is that amount's note and
"Octave" its octave, rounding down (-2 is B flat, one octave lower; -12 is C, one octave lower).
The lists: C to B in flats; two octaves higher to two octaves lower.

## Proposed stages

Each is checked by the owner in Guitar Pro 8 and committed on its own.

1. **More / Less.** The two transposition choices, read and written as `Transpose`, and the
   notation following them. The tuning written without octave numbers.
2. **MIDI Settings.** Port, both channels and Force 11-16, read and written, and used by MIDI
   output. We would keep the port number but send every port to the one output chosen in
   Preferences.
3. **The sound row.** Number and name, MSB and LSB, and the speaker button (since found not to be a
   preview, see above), for one sound.
4. **Stringed.** The switch and its effect on playback.

## Proposed to leave out

- **Several sounds on a track** (**+**, **A**, and Rename, Move, Remove, Copy and Paste): this
  is instrument change automation, listed on its own in `gp8-feature-gaps.md`.
- **RSE** (recorded sound banks) and **Save as User Sound Preset** (saved sound presets): both
  "probably never" in `gp8-feature-gaps.md`.

## Open points

- Whether a change of transposition changes playback, and how it shows on each kind of staff,
  numbered notation included: try it in Guitar Pro 8 before stage 1.
- When GP8 shows a sound's label on the score, if ever: not with one sound on the track. (Its
  family and Guitar sound names match ours: the owner's picture, 2026-11-28.)

## Testing

For each stage, fixtures saved by Guitar Pro 8 with one setting changed (in
`tests/fixtures/gp8/`, listed in its README); a test that we read it and write it back; the
check that saving an opened file loses nothing new (`gpkeep.rs`); and the owner opening a file of
ours in Guitar Pro 8.
