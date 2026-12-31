# Effect pedals: design

How Adua's effect pedals work, why, and what a further pedal has to fit into. What is still to be
built is in `docs/roadmap.md` ("Sound and effects"), not here. Written 2026-12-30, after the first
pedal (a reverb). "Proposed" marks a choice the owner hasn't agreed yet.

## The model

- A chain belongs to a **sound**, not a track, as in Guitar Pro 8: a track that changes sound
  changes chain. `Track::effects` is the first sound's, `TrackSound::effects` each further one's
  (`sound_effects(k)` reads either). A copied sound copies its pedals.
- A pedal is an `Effect` (`adua-model`, `effects.rs`): its kind, whether it is on, and its knobs,
  each 0 to 100.
- The pedals are Adua's own, with their own names and drawings. Knob names are the ordinary ones.

## Sound

- Each sound of each track that has a pedal on gets a `Chain` (`adua-audio`, `effects.rs`), in this
  order: notes → the sound's chain → the track's equalizer and gain → master. A tail therefore
  rings on after the track has changed sound.
- The sound callback allocates nothing: a chain is built with its memory on the window's thread,
  and a replacement takes over what is ringing by swapping buffers.
- Exported audio includes the pedals. A MIDI device doesn't play them.
- Each track has a switch, Built-in or MIDI (`Track::plays_midi`, Guitar Pro's RSE and MIDI). A
  MIDI track has no equalizer or pedals (they are kept, not heard); with a MIDI output open only
  the device plays it.
- The reverb is Freeverb (public domain), 1.6 times its size, fitted to Guitar Pro 8's Ambience
  (below). Time raises the feedback; Decay eases the damping and raises the feedback a little.

## Guitar Pro files

A `<Sound>` holds `<RSE><SoundbankPatch/><EffectChain>` with one `<Effect id="...">` to a pedal, in
order: `<Parameters>` are its numbers, 0 to 1, and `<Bypass />` means off (from a file Guitar Pro
8.1.5 saved). The master chain spells it `<ByPass />`; on a sound Guitar Pro ignores that spelling
and plays the pedal. The song's mastering chain is `<MasterTrack><RSE><Master>`; its last effect,
`I01_VolumeAndPan`, holds the master volume (0.76 by default).

What `gpeffects.rs` does:

- Reads and writes only `M04_StudioReverbRoomAmbience` (Dry, Wet, Time, Colour, Decay),
  `M11_DelayTapeDelay` (D-Time, Regen, Tape, Mix), `E30_EqGEq` (100, 200, 400, 800 Hz, 1.6, 3.2,
  6.4 kHz, Level) and `M07_DynamicClassicDynamic` (Gain, Ratio, Level), one of each to a sound. Every other effect is
  left where it was, and the file's own numbers stay until a knob is moved. The pedals fill the
  places the file had for them in Adua's order, so one can't be moved past an effect Adua lacks.
- Guitar Pro 8 replaces a sound it doesn't know (our `Midi/...` names) and its chain with its own.
  So a Built-in track's sounds are written under Guitar Pro's names and soundbanks, and the track
  as RSE; a MIDI track keeps our names and is written as MIDI (`as_guitar_pros`).
- An electric guitar there is clean without an amp, so clean, overdrive and distortion are given
  what Guitar Pro 8.1.5 puts on a new one (pedal, amp and its G-EQ, from a file it saved,
  2026-12-31). Those aren't shown or played as Adua's pedals, whose own follow them. Checked on
  Guitar Pro 8's screen; not compared by ear.
- Before 0.38.0 a track without pedals was written as MIDI. Those files say `<GPVersion>7`, and
  their MIDI is not read as a choice; ours now say `7.0`.
- Guitar Pro puts its G-EQ and Classic compressor on a steel guitar; without them it is very quiet
  there. So the first pedal added to one brings those two with it (`usual_pedals`), where they are
  seen, heard and can be taken off; saving adds nothing of its own. Other instruments' chains are
  unknown.

### Other effects

Adua knows only the ids found in files Guitar Pro 8 saved, and shows an effect it doesn't play by
the words of its id. **Nothing is taken from Guitar Pro's program files** (the owner's rule,
2026-12-30): what Adua knows of it comes from its screen, the files it saves, its audio exports
and its public guide.

### The delay, as measured

From Guitar Pro 8's audio export of one steel guitar with short notes, 2026-12-30:

- Mix crossfades: the note is scaled by 1 − Mix and the first echo by Mix. Adua does the same.
- Each repeat is the one before times Regen × 0.9 (about). Adua does the same.
- D-Time is 49.6 ms × e^(4 × knob), within 1%: 111 ms at 0.2, 367 ms at 0.5, 2.7 s at 1.
  Adua does the same.

### The reverb, as fitted

Adua's reverb fed with the dry note of the same export, against Guitar Pro's loudness over time
(31 ms steps): about 2 dB off with the usual knobs, 3 dB with Time or Decay at 80 (3 to 11 dB
before). Known differences:

- With Dry at nothing it is 9 dB off, nearly all at each note's start: Guitar Pro's room is silent
  for about the first 40 ms, ours less so. With the dry note there, that is hidden.
- Only Time 40 and 80, Decay 20 and 80, Colour 50 and two Dry and Wet settings were measured. What
  Colour does, and the knobs' ends, are guesses.

## A further pedal

Each one needs: a kind with its knob names and defaults; its processing, with all memory taken when
built and a way to carry on from the one it replaces; controls in the Track panel; and, when it has
a Guitar Pro counterpart, the id and what each number means, matched by screenshot in Guitar Pro 8.

## The chain

- A pedal has up to `EFFECT_KNOBS` knobs (8); its kind says how many it uses. The 10-band
  equalizer saves 13 numbers: raise the constant for it (saved songs with fewer still load).
- In the Track panel, "+ Add effect" lists the pedals the sound lacks, and each pedal's menu moves
  it up or down or takes it off.
- **Effects Adua lacks** are listed in their places, marked "not played" and not editable:
  `gpeffects::chains` reads them from what would be saved, so the list is never more than the file
  will hold. A pedal can't be moved past one.

### The compressor, as fitted

From Guitar Pro 8's audio export (five settings of one riff soft, middling and loud), 2026-12-30:
within 0.5 dB, where two like sections of the export differ by 0.4.

- Below the threshold it adds 5.8 dB, plus 36 dB across Gain's travel and 24 dB across Level's.
- Threshold -26 dB of full. Adua: -19, its ff notes coming in about 7 dB louder. Its dynamics are
  closer together than Guitar Pro's (pp to ff 10 dB, against 32 dB in that export), so no one
  threshold matches at every dynamic; this one matches the loud end.
  Above it, Ratio 0,
  50 and 100 take away 0.33, 0.55 and 0.63 of each decibel. Attack 0.4 ms, release 0.75 s.

### The equalizer, as fitted

From a second export with one band moved at a time (800 Hz at five places, 100 Hz at two, 6.4 kHz
at two), each fitted within 0.2 dB:

- Level is ±15 dB, exactly.
- A band is a peak filter, a cut the mirror of a boost. Knob 0.6 gives 2.6 dB at Q 0.32, 0.75
  gives 5.6 at 0.41, 0.87 about 9.2 at 0.42, and 1 gives 18.7 at 1.06 (not the 15 the screen's
  scale reads). Between 0.87 and 1 is not measured.
- The 6.4 kHz band is different: a very broad rise centred above its label (2.3 dB at knob 0.6,
  12.6 at 1). Its cuts are taken to mirror it.
- Checked on the steel guitar's setting, which the rules weren't fitted to: 0.55 dB off on average.

## Known gaps

- Changing a track's instrument drops the kept chain, so effects Adua lacks are lost on saving.
- `.gp5` and other formats hold no pedals, and saving to one doesn't say so.
- Under Guitar Pro's sound names only the steel guitar has been opened in Guitar Pro 8; further
  orchestral sounds keep our names, so their pedals are lost there.
- Not known: how Guitar Pro stores a chain longer than it shows, or its default chain for any
  instrument but the steel guitar.
