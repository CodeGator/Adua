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
- The reverb is Freeverb (public domain), 1.6 times its size, fitted to Guitar Pro 8's Ambience
  (below). Time raises the feedback; Decay eases the damping and raises the feedback a little.

## Guitar Pro files

A `<Sound>` holds `<RSE><SoundbankPatch/><EffectChain>` with one `<Effect id="...">` to a pedal, in
order: `<Parameters>` are its numbers, 0 to 1, and `<Bypass />` means off (from a file Guitar Pro
8.1.5 saved). The master chain spells it `<ByPass />`; on a sound Guitar Pro ignores that spelling
and plays the pedal. The song's mastering chain is `<MasterTrack><RSE><Master>`; its last effect,
`I01_VolumeAndPan`, holds the master volume (0.76 by default).

What `gpeffects.rs` does:

- Reads and writes only `M04_StudioReverbRoomAmbience` (Dry, Wet, Time, Colour, Decay) and
  `M11_DelayTapeDelay` (D-Time, Regen, Tape, Mix), one of each to a sound. Every other effect is
  left where it was, and the file's own numbers stay until a knob is moved. The pedals fill the
  places the file had for them in Adua's order, so one can't be moved past an effect Adua lacks.
- Guitar Pro 8 replaces a sound it doesn't know (our `Midi/...` names) and its chain with its own.
  So a sound with pedals is written under Guitar Pro's name and soundbank, and its track set to RSE.
  Overdriven and distorted guitars stay on MIDI: their tone there is from amps we don't write.
- A steel guitar also gets the two effects Guitar Pro puts ahead of its reverb (`E30_EqGEq`,
  `M07_DynamicClassicDynamic`); without them it is very quiet. Other instruments' chains are unknown.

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

## Changes the chain needs before it grows

1. **Knobs** are a fixed five. A graphic equalizer has eight numbers or more: make them a list
   whose length the kind sets.
2. **The Track panel** has one "+ Reverb" button. Make it a picker, with each pedal's menu to move
   it up or down and take it off, and up to six to a sound, as Guitar Pro shows.
3. **Order in the file.** A reverb is appended to a chain. Once pedals can be moved, the chain must
   be written in Adua's order, with the effects Adua lacks keeping their places.
4. **Effects Adua lacks** are listed in their places, marked "not played" and not editable (built
   2026-12-30, agreed by the owner with the other three): `gpeffects::chains` reads them from what
   would be saved, so the list is never more than the file will hold.

## Known gaps

- Changing a track's instrument drops the kept chain, so effects Adua lacks are lost on saving.
- `.gp5` and other formats hold no pedals, and saving to one doesn't say so.
- Under Guitar Pro's sound names only the steel guitar has been opened in Guitar Pro 8; further
  orchestral sounds keep our names, so their pedals are lost there.
- Not known: how Guitar Pro stores a chain longer than it shows, or its default chain for any
  instrument but the steel guitar.
