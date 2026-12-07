# Handoff

Written 2026-11-27; last updated 2026-12-06, after releasing 0.23.0 and starting `version-0.24.0`.
Read this first, then `docs/gp8-feature-gaps.md` (what is left to build) and `docs/ai-design.md`
(the AI rules and ideas).

## Where things stand

- **Released:** v0.23.0, published 2026-12-06
  (https://github.com/CodeGator/Adua/releases/tag/v0.23.0), from PR #34: Design mode (bar widths,
  bars per line, beat dragging) and the first-run tour. MSI and portable zip, unsigned. CI first
  failed on three clippy errors in the Design mode code (fixed before merging). The downloads
  weren't checked against their checksums or installed by hand.
- **Before it:** v0.22.0, published 2026-12-04
  (https://github.com/CodeGator/Adua/releases/tag/v0.22.0), from PR #33: saving a Guitar Pro file
  keeps more (grand staff clefs, chord diagrams and fingerings, eight voices), the mixer follows
  moved tracks, the master volume with MIDI, the screen stays on in stage mode. MSI and portable
  zip, unsigned, with GitHub's generated notes. The downloads matched their checksums; the MSI
  wasn't installed by hand.
- **Before it:** v0.21.0, published 2026-12-04
  (https://github.com/CodeGator/Adua/releases/tag/v0.21.0), from PR #32: chord names in Guitar
  Pro 8, the audit's remaining fixes, dependency updates, the sound callback and the live mixer
  controls. MSI and portable zip, unsigned, with GitHub's generated notes. The downloads matched
  their checksums; the MSI wasn't installed by hand.
- **Earlier:** v0.20.0, published 2026-12-02
  (https://github.com/CodeGator/Adua/releases/tag/v0.20.0), from PR #31: the installer fix below.
  MSI and portable zip, unsigned, with GitHub's generated notes under one added line about the
  fix. The downloads matched their checksums; **tested:** the owner installed the released MSI and it
  worked. Before it, the same day, v0.19.0 (PR #30: what "The instrument views"
  and "Playing note highlight" below describe).
- **Installer fix** (0.20.0): the owner's updates failed with "Error writing file". Cause: up to
  0.19.0, **Only for me** in the wizard ran elevated and gave the files to SYSTEM. Now the
  package says it is for either scope (`Scope="perUserOrMachine"`), and the wizard runs the
  search for older versions itself (without that, an update left two copies). The step of
  `package.ps1` that changed the MSI after WiX is gone. See "What the installer does" in
  `docs/releasing.md`. Tested with renamed copies of the installer ("Adua Test"), clicked through
  by script: fresh installs, updates, and an update over a SYSTEM-owned copy with an emptied exe
  on D: (as the owner's was) all left one copy owned by the user. **Tested for real**
  (2026-12-02): the owner's broken 0.18.0 took the local 0.20.0 build, then the released MSI over
  it; both succeeded and `adua.exe` belongs to the user. The owner said to mark it all as tested.
  Everyone on this computer was never run (it needs an administrator), should it ever misbehave.
  Left over in the owner's install folder from the failed updates: three SYSTEM-owned `*.rbf`
  files.
- **A write-up of the installer problem** for the owner's other repositories is a Claude Doc:
  https://claude.ai/artifact/Pzdxd4tQevGEGFYvXgpoSK
- **Working branch:** `version-0.23.0`, made from `main` after 0.22.0 was published; version bumped
  to 0.23.0. First feature on it: the first-run tour (below), committed 2026-12-06 (`4f5f913`), not
  pushed.
- **Branches on GitHub:** `main`, `release` and `version-0.24.0`.
- **Rust here matches CI's:** the owner had the default set to 1.100.1 (2026-12-04), as `ci.yml`,
  after the older default let through lints that CI refused. When raising CI's version, change
  the default with it (`rustup default X`). `release.yml` still builds with the newest stable.
- **Moving tracks during playback, fixed** (2026-12-04, on `version-0.22.0`): the mixer,
  equalizers, Focus, MIDI pan and fretboard views follow each track (`TrackId` in `model.rs`, kept
  by clones and not saved; `Slot` in `state.rs`). A copy of a track made by new code needs a new
  `id`. A track added during playback is heard from the next Play; a removed one plays on until
  then. The owner said it sounds good (2026-12-04).
- **Master volume with a MIDI output, fixed** (2026-12-04, on `version-0.22.0`): both sliders send
  channel volume (controller 7) to all 16 channels, at once (`set_master` in `midi.rs`); the
  default still sends 100. The controller tops out at 127, so the slider's last bit adds nothing.
  Left over: a device keeps a lowered volume if Adua is closed with it. The owner tried it: "sounds
  good" (2026-12-04).
- **Claude Code terms, rechecked before 0.21.0** (2026-12-04): the page now allows an end user to
  sign in to the unmodified program with their own subscription, but still doesn't say whether an
  app starting the user's own copy counts as routing requests. Still unclear for us.
  **The owner's decision (2026-12-04): they are satisfied it's fine** (other apps they know of use
  Claude Code). Don't recheck or raise it before releases unless Adua's use of Claude changes.
  This replaces "Check again before a release" under "The AI features".
  Later the same day the owner said they had checked: the integration complies with the terms,
  usage policies and applicable laws.
- **Drafts:** releases 0.1.0 to 0.15.0 are all unpublished drafts.
- **Tests** (2026-12-02, before releasing 0.19.0): `cargo test --workspace` passes in debug and
  release:
  447 in the four crates (285 in the app), 7 more ignored live tests that need a model, a key or a
  Claude Code sign-in, and the 9 of `xtask`. `cargo clippy --workspace --all-targets -- -D warnings`
  is clean.
  The three debug `dock` tests that failed since 2026-11-27 are fixed.

### New in 0.17.0 (released)

All asked for by the owner on 2026-11-29, who hasn't yet reported on how any of it works.

- **The app icon before the name** on the start screen (`icon_texture` in `src/app/home.rs`),
  the two centred together. It is scaled from `adua-256.png` to the screen's scale. The icon's
  dark tile is close to the background; a thin outline was offered.
- **Help > Help Center is gone.** It opened the same window as **User Guide...**, which now shows
  F1. **F1 differs by screen** (as before): the user guide with a score showing, Keyboard
  shortcuts on the start screen and in a chord chart, so the menu's F1 is wrong on the start
  screen. Making F1 open the guide everywhere was offered.
- **Pitch trainer** (the **Pitch** tab of **Tools > Ear Training**;
  `src/pitch.rs`, `src/app/pitchui.rs`; the guide's "Pitch trainer"): plays one note, named with
  a button or on the fretboard, with a score. It was its own window in 0.17.0; the owner then
  asked for it to be a tab of Ear Training. Choices of ours: a score apart from the one
  Intervals and Chords share; the window opens on the tab last shown; piano; notes from the C below middle C to the B
  above middle C; any octave counts; starts with the seven notes without a sharp or flat (saved
  as `pitch_notes`); after an answer the fretboard shows where the heard note can be played. A
  **Hear C** reference button was offered. Pictured with `--show pitch`
  (`docs/readme/pitch.png`). Nobody has listened to it yet, as far as we know.
- **MIDI page turning** (the guide's "Stage mode"; `Control` in `crates/adua-model/src/midimap.rs`, `switch_row` and
  `midi_message` in `src/app/prefs.rs`): two switches, Previous and Next, learned in
  **Preferences > Audio & MIDI > Page turning** (the owner agreed to Preferences). They turn
  pages in stage mode and move the selection in the Set List window. A switch may send a
  controller, program change or note. Choices of ours: whole pages, not columns or smooth
  scrolling (both were described to the owner, who agreed to pages); a controller counts when it
  reaches 64 or more, with **Toggle switch** for one that sends on and off by turns. Also fixed:
  notes played during stage mode could be typed into a score afterwards (found by reading the
  code). **Never tried with a real device:** the owner has none, and the tests only simulate
  messages. Bluetooth MIDI devices may not show up on Windows (not checked). A device plugged
  in after Adua starts has to be chosen again.

### Open after 0.17.0

- **Not yet reported on by the owner:** the 0.17.0 work above; from 0.16.0, stage mode and set
  lists (no foot pedal tried), how ear training sounds, the Sound Changes screens, and the user
  guide's contents and pictures.
- **The installer** wasn't installed by hand before publishing. A copy is at
  `shots/adua-0.17.0-windows-x64.msi` (same checksum as the public one). A published release is
  never changed, so a fix goes in a new version.
- **Fuller release notes** for 0.17.0 were offered, as GitHub's say only "Version 0.17.0"; not
  yet decided ("use the fuller notes" would mean replacing GitHub's with these):
  - **Pitch trainer:** hear a note and name it.
  - **MIDI page turning:** turn stage mode pages and move through a set list with a footswitch or
    other MIDI control. Not yet tried with a real device.
  - The start screen shows the app icon beside the name.
  - Help Center is gone from the Help menu; User Guide opens the same window.
  - Notes played on a MIDI input during stage mode are no longer typed into the score.
- **The owner's other app** got its release files from this repository before they were
  rewritten. A brief for a Claude session there is in `shots/release-handoff/` (ignored by git; it
  warns about the installer's UpgradeCode). We haven't heard whether it was used.

### Earlier releases

- **v0.16.0**, published 2026-11-29
  (https://github.com/CodeGator/Adua/releases/tag/v0.16.0), from PR #27: the first published Adua
  release, with the five new features below, among them instrument changes during a song, which
  Guitar Pro 8 opens; also the README without its Development section, and (the owner's wish) no
  "Free software" line or "All rights reserved" in Help > About, whose License tab still gives the
  GPL. MSI and portable zip, unsigned, with GitHub's generated notes (fuller ones were offered,
  not taken up). The public downloads matched their checksums; the MSI wasn't installed by hand.
- **v0.14.0**, published 2026-11-28
  (https://github.com/CodeGator/GuitarCraft/releases/tag/v0.14.0), from PR #25: **Tools > Circle of
  Fifths**; Esc no longer locks up the app in Chords & Scales; scales and arpeggios play one note
  at a time. MSI and portable zip, unsigned. The MSI wasn't installed by hand; only the checksums
  were checked (they match).
- **v0.13.0**, published 2026-11-28
  (https://github.com/CodeGator/GuitarCraft/releases/tag/v0.13.0), from PR #24: **Back** on the
  start screen; numbered notation kept in `.gp` files and shown alone; Guitar Pro's zoom choices;
  the drum view finished; clefs; `.gp` pitches no longer an octave low; the rest of the track panel
  (transposition, MIDI Settings, sounds and banks, Stringed); room for notes far off a staff. MSI
  and portable zip, unsigned. The MSI wasn't installed by hand; only the checksums were checked
  (they match).
- **v0.12.0**, published 2026-11-27
  (https://github.com/CodeGator/GuitarCraft/releases/tag/v0.12.0), from PR #23: the Contributors
  tab, shaded buttons in Chords & Scales and the README's pictures of that tool. MSI and portable
  zip, unsigned. The MSI was never installed by hand; only the checksums were checked. v0.11.0,
  published the same day, brought the drumkit view, Audio Note Settings, Guitar Pro files keeping
  more through saving, the **Claude Code** AI provider, **Suggest Chords** in chord charts and an
  AI Assistant that **only answers** (see "The AI features" below).

## The app is now Adua (2026-11-29)

There is already a GuitarCraft on the market, so the owner renamed the repository to
`CodeGator/Adua` and asked for the app to be renamed. On `version-0.15.0`: the name throughout,
a single eighth note as the app icon in place of the guitar pick (the owner: the app isn't
really just about guitars any more), and the carry-over for existing users listed under "The old
name" in `docs/releasing.md`. Help > About keeps the CodeGator crocodile. Releases 0.1.0 to
0.14.0 were turned into drafts the same day (tags kept). Notes below say "GuitarCraft" where
they record what happened under that name. The local folder is still under `GuitarCraft`.

Checked: tests; pictures of the start screen, About and a 0.14.0 chart; the settings copy with a
made-up old folder. **Not tried:** installing over 0.14.0, and the move of a saved API key.

**The build, packaging and release files were rewritten the same day.** The owner didn't want
copies of storytold's files (their `release.yml` came from a repository with no license file
found). A fresh agent wrote `release.yml`, `packaging/windows/`, `xtask/src/`, the Windows part
of `build.rs` and `docs/releasing.md` from a list of requirements, without the old files or
storytold's. Compared afterwards with six storytold repositories, only a few standard lines
matched. **Don't copy from them again.** `install-policy.wxi` and `cargo xtask ico` are gone;
the signing variables are now `ADUA_SIGN_*` (none are set). Git history and the old tags still
hold the old files.

Checked: tests, a local package (Windows PowerShell 5.1), and the new MSI's tables beside the
old one's. The owner then ran the new installer: "works great" (they didn't say whether it was
over GitHub's 0.14.0, or about uninstalling). Committed and pushed (`94955a9` onwards). The
GitHub environment `release` lets only the `release` branch use it, so the workflow asks for it
only on that branch (the owner's choice); test runs elsewhere are unsigned.

**Test run passed** (2026-11-29, run 46277815564 on `version-0.15.0`, `e8c83d3`): PowerShell 7
build and package; the downloaded files match their checksums and the MSI's tables match the
local build's. The first run failed because `wix extension list` errors on a machine with no
extensions (fixed). The draft-release job (it runs only on `release`) has run since; signing is
still untried.

**0.15.0, the first Adua build, was drafted and never published** (2026-11-29); 0.16.0, the first
Adua release to be published, holds everything in it. Release tests
passed (334 and the 9 of `xtask`; clippy as before). PR #26 into `main`, then `main` pushed to
`release` (`e663efb`); run 46279081496 drafted `Adua v0.15.0`, whose files match their
checksums. Its draft is still there.

## Five new features (the owner agreed 2026-11-29; released in 0.16.0)

From a list we suggested, in this order. The first four were built and committed the same day:

1. **ChordPro import and export** (`src/chordpro.rs`; the guide's "ChordPro files"). An imported
   file opens as an unsaved chart. Choices of ours: comments naming a section head one; a section
   that reads like an earlier one is that one played again; tabs are left out; only the first song
   of a file. Tested on made-up files only, none from another program.
2. **Number charts** (`src/chartnum.rs`; the guide's "Number charts"): Nashville numbers or Roman
   numerals, saved per chart (`chords_as`); only the pages change. Choices of ours: Nashville
   counts a minor key from the relative major, Roman from its tonic; "5(7)" keeps a seventh from
   reading as 57; chord diagrams keep names.

The owner tested 1 and 2: "it all looks good".

3. **Stage mode and set lists** (`src/app/stage.rs`, `setlistui.rs`, `src/setlist.rs`; the
   guide's "Stage mode and set lists"). The plan the owner approved: full screen, large type on
   dark, pages turned by arrows, Space or Page Up/Down (for pedals), a saved set list that runs
   on to the next song; no automatic scrolling. Choices of ours: repeats are written out again;
   a section that fits a column isn't split; clicking turns too; a list saves every change at
   once (unnamed: in the settings folder); all songs are read before playing starts. Pictured
   with `--show stage` and `--show setlist`; **the owner has not reported on it**, and no foot
   pedal has been tried. Since 2026-12-04 the screen stays on while on stage (`src/awake.rs`,
   Windows only; a screen saver still starts); the owner tried it: the screen stayed on (2026-12-04).

4. **Ear training** (`src/ear.rs`, `src/app/earui.rs`; the guide's "Ear training"). From our
   proposal, which the owner answered with "proceed": intervals and chords, answered with buttons
   or (intervals) on the fretboard, with a score; what is practised is saved in preferences.
   Choices of ours: piano sound; first notes from E3 to E4; the fretboard shows the first note
   everywhere it can be played; starts with five intervals and major and minor chords. The window
   resizes and its contents grow with it, up to 2.5 times (the owner's wish). Pictured
   with `--show ear`. Tests make no sound; the owner asked for the resizing and then said "that's
   fine", without saying how it sounds.

The user guide covers each tool and shows pictures (`GUIDE_PICTURES` in `tools.rs`; files in
`docs/readme/`, which the README shows too, and in `docs/guide/`). The owner then asked for a
**table of contents** and more pictures: the contents are a column on the left of the guide (the
section being read is marked), and most sections now have a picture. Moving around, MIDI, Views,
ChordPro files and Preferences have none. How to retake them is in `docs/development.md`. The
owner has not reported on it. The README then got a **How Adua started** section (the owner's
wish: a clean-room clone of Guitar Pro 8 made with Craft Anything, with all changes and
additions made afterwards). All of this was released in 0.16.0.

All five suggested features are built. How the files for the last one were got:

- Step 1, done 2026-11-29: `shots/Two sounds.gp` (GP8 8.1.5, our demo song) and a picture of its
  track panel (SOUNDS: RSE/MIDI, **+**, **A**, one row per sound). The track's `<Sounds>` holds
  both: the added one has `Name` "Trombone", `Label` "Solo", `Role` User, `MIDI` program 57; the
  first has an empty `Name` and `Role` Factory. Adding it made no new automation: only the one at
  bar 0, `<Value>` "Path;Name;Role" of the first sound.
- Step 2, done: changes made through **Edit > Sounds** (Trombone at bar 5, back at bar 9) and a
  picture of the **A** window (Bar, Position (ticks), Sound; "Add an automation at the cursor").
  The file is now the fixture `tests/fixtures/gp8/Sound change.gp`.

5. **Instrument changes, built 2026-11-29** (`crates/adua-model/src/sounds.rs`, `src/app/soundchanges.rs`; the
   guide's "Changing instruments during a song"; details and what's left in the gap list).
   GP8 writes a `Sound` automation per change (`<Value>` "path;name;role") and `<Variation>` n on
   every beat played with sound n. Choices of ours: changes only at the start of a bar; a sound
   chosen here is saved with the path "Midi/<General MIDI name>", so only a file's *first* sound
   now tells our files from GP8's. The owner has
   not reported on the editing screens.
   **GP8 check, 2026-11-29:** the owner reports `Adua sounds.gp` opens without warnings and the
   trombone is heard in bars 5-8. Their first picture of the Sound Automations window showed only
   a starting row (probably the bass's); with Steel Guitar selected it shows all three (bars 1, 5,
   9) and both sounds. **Passed.** In the copy GP8 saved (`shots/Adua sounds from GP8.gp`) our
   "Midi/..." paths are replaced by GP8's own ("Orchestra/Winds/Trombone"), and Adua opens and
   re-saves that copy with the same sounds, changes and `<Variation>` marks.

## Circle of Fifths (2026-11-28, for 0.14.0; the owner's idea)

`src/app/circle.rs`, with the key spelling in `theory.rs` ("keys, for the circle of fifths"). Built
from a mock-up the owner approved. Keys are spelled by their signature (E♯, C♭). Chords & Scales keeps that spelling for a scale
or chord opened from the wheel (since 2026-12-04; `written` in `chordscales.rs`), and clicking
its chosen root again takes the other spelling; otherwise it still spells by pitch. Choices of ours:
**Set bar** changes the key up to the next key change and leaves the notes; vii° is not marked on
the wheel; the song buttons are greyed on the start screen and in chord charts. Resting the pointer
on a chord shows its diagram (the chord window's, `paint_fingering`). `--show circle` pictures it.

**Two bugs found while building it.** Asking egui anything from inside `ctx.input(..)` deadlocks:
Esc with Chords & Scales open locked up every release from 0.3.0 to 0.13.0. Use
`widgets::escape_pressed`. A test that hangs with almost no CPU is probably this. And preview
notes all rang for 1.3 seconds, so scales ran together (`preview_secs` in `chordscales.rs`). The
owner has not reported on how the new playback sounds.

## The start screen's Back link (2026-11-28, for 0.13.0)

From the owner's picture of Guitar Pro 8's "Back to Scores": while a score or chord chart is open,
the start screen has **Back** at its top left, returning to the file last shown (`back_link` in
`home.rs`, `back_from_home` in `tabs.rs`). It says only "Back", since either kind may be open
(owner). Ctrl+B (`Act::Browse`, now `Global`) goes both ways, from charts too. **Esc does nothing
on the start screen:** GP8 has no Esc action there (owner), and ours showed an empty score when
nothing was open. A picture check with a file open showed the link; the owner was asked to try it
and has not reported on it.

## Numbered notation, finishing it (started 2026-11-28, for 0.13.0)

The owner isn't familiar with this GP8 feature: **give them GP8 steps one at a time.** Done:
`.gp` files carry the setting (value 8 beside 1 notation and 2 tablature in
`Content/PartConfiguration`, from three files the owner saved in GP8 8.1.5), and it
can be shown alone (`Geom::num_only` in `score.rs`), compared by picture with the owner's GP8
screenshot. GP8 ignores the setting unless the file's `GPRevision` requires 12026, so we write
that when a track has it; the owner opened two copies of a file of ours raised that way, and both
showed numbers only (2026-11-28). Fixed: rests drew no 0.

**Typing in numbers alone** (`num_digit` in `cursor.rs`, from two files the owner typed in and
saved in GP8): 1 to 7 is that note of the key, replacing the whole beat, on the lowest fret; the
octave is that of the note replaced (on a rest, of the note before), and where that can't be
played, the octave written without dots. Up does nothing there. Ours by choice, not seen in GP8: 0 makes
a rest, the order of further octaves, Down doing nothing, and a rest with no note before. The
owner tried it in GuitarCraft (2026-11-28): their screenshot at 200% shows the expected digits and
dots after typing in bars 1 and 3.

**No numbered notation files are kept in the repository** (owner, 2026-11-28); make the check
file again when wanted.

**Compared with the check file** (`--convert demo:numbers`, the owner's GP8 pictures,
2026-11-28) and fixed: numbers follow the written letter (an F natural in G major is a flat 7);
a bar repeat sign is drawn in the numbered lane too; the lane moves down for a track's low notes;
`.gp` files mark both ends of a tie (only the second was marked, and GP8 drew no curve; the
owner's GP8 now draws it, and also an arc over the two tied numbers, which we draw too. The old
note below that a tie draws nothing in the lane came from our faulty files). The stylesheet now
says whether dynamics are hidden (`StandardNotation/hideDynamics`); GP8 showed none until it did,
and now shows p and f (the owner, 2026-11-28). (GP8 drew our guitar notes an octave low, which
was our bug: see "Guitar Pro files had every pitch an octave low".) GP8 hides no notes under
a repeat sign if a file has them (ours does; its own files have none there).

**One row, voice 1 only** (compared with GP8 2026-11-28: with voice 2 chosen, its row stayed
voice 1's, greyed). Ours by choice, not seen in GP8: numbers typed in numbers-only view while
another voice is chosen are refused.

**No chord names or text in numbers alone** (2026-12-04, the owner's GP8 pictures): with no
staff or tab showing, GP8 draws no chord names and no beat text (the "rit." over bar 12), and
does draw section names, dynamics, hairpins, accents and fermatas; with a staff the names are
there. We match. Hiding the diagrams over beats too is our assumption (none was pictured), and
the diagrams at the top of the score are left as they were.

## Zoom (2026-11-28, for 0.13.0)

The score's zoom box now has the list in the owner's picture of GP8 (`src/app/zoom.rs`): Fit to
Width, Fit to Page, 25 to 800% and Custom, with a tick on the choice. Zoom In and Out step
through the list. Ours by choice, not seen in GP8: a fit follows the window until another size
is chosen (with the split view it fits the upper view). Custom is a box with up and down arrows,
25 to 800 (the owner's wish; the same box as in Audio Note Settings). The small slider under
GP8's box is not wanted (owner). Chord charts keep their own zoom. The owner tried it
(2026-11-28): all good but Custom, changed since.

## The rest of the track panel (2026-11-28, for 0.13.0)

The owner pointed out what GP8's TRACK settings had that ours lacked. All four stages in
`docs/track-panel-design.md` are built, each checked by the owner in GP8: **transposition** (More;
changes the notation only), **MIDI Settings** (each track now has two channels, notes whose pitch
moves on the second), **the sound row** (any General MIDI sound, bank and label; the instrument
list moved under the track's name) and **Stringed**. That document says what GP8 saves for each and
which behaviour is our own choice. Left out: several sounds on a track, RSE, saved sound presets
and the speaker button (it forces a sound; it isn't a preview). Differences seen: GP8 doesn't
show "Force 11-16" as on after reopening, even from its own file; ours does. Not heard by the owner:
the new MIDI channels, and Stringed off. Transposing instruments (trumpet, saxophone) now show
written notes. Notes far above or below a staff now get room on their line of music.

## Clefs (started 2026-11-28, for 0.13.0; the owner asked for clef support)

Before this, a clef changed in Guitar Pro was ignored and lost on saving. **Stage 1, built:** a
bar can have its own clef (`Bar::clef`, `Track::clef_at` and `set_clef` in `model.rs`): treble,
bass, alto or tenor, with 8va, 15ma, 8vb or 15mb. GP8 keeps `<Clef>` (G2, F4, C3, C4) and
`<Ottavia>` on every bar of a track, a change running until the next one; read and written so.
A clef is drawn where it changes, with the key signature again; new bars carry on in the last
clef. Drums keep their own. A grand staff's clef changes from a `.gp` file are kept and written back,
though not shown or editable (2026-12-04, `read_grand_clef` in `gpkeep.rs`; the owner's GP8 shows
the change in a copy saved here of their `Piano clef.gp`). And
MusicXML export writes only the instrument's clef. **Stage 2, built:** a clef window like
GP8's (`popups.rs`; clef, octave sign, Transpose, on as it opens) from the palette and a click on
a clef, and clefs in Expression text; `change_clef` in `cursor.rs` (with Transpose off, a note
that can't be played in its place stays as it was). The owner's test: an 8va with Transpose on
keeps frets and sound and writes the notes an octave lower, as ours. Not explained: in the
owner's first check file only the change at bar 9 moved the pitches, though bars 3 and 7 were
also to be set with Transpose off, and under that 8va GP8 stored pitches an octave above the
frets. **Checked (2026-11-28):** the owner set a bass clef from bar 3 and a treble 8va from bar
5 in GuitarCraft; GP8 showed both clefs from the saved file with the tab unchanged. The pitches under the 8va are
explained by "Guitar Pro files had every pitch an octave low": GP8 rewrote the notes it moved
correctly, while ours stayed an octave low.

## Guitar Pro files had every pitch an octave low (found and fixed 2026-11-28)

A GP8 file numbers middle C as **C5**; we wrote C4 in `ConcertPitch` and `TransposedPitch`
(keyboards and orchestra were already right). GP8 plays from string and fret, so it sounded
right, but it draws from these pitches: our guitars and basses showed an octave low, and files
GP8 saved from ours kept the wrong values. Found when a new guitar file made in GP8 showed its
open high E in the top space. Fixed in `gpifwrite.rs`; files saved by older versions are put
right by opening and saving them here. Both sample `.gp` files were remade. **This undermines
earlier staff comparisons with GP8**, and explains what had been put down to GP8 showing sounding
pitch, and the triplet stems (checked 2026-12-04).
**Likely also wrong: numbered notation's octave dots.** They were matched to GP8 reading our low
files; on a correct file GP8 probably shows one dot fewer under guitar notes than we do (GP8
showed one dot on notes it wrote itself, where ours showed two). **Confirmed and fixed the same
day:** the owner's GP8 drew the corrected sample in the right place with one dot under its first
number, so numbers and dots now come from the written pitch. GP8 also shows **mf** at the start
of that file now that dynamics aren't hidden; we show it too since 2026-12-04.

## Drumkit view (2026-11-27, in 0.11.0)

Built from the owner's picture of Guitar Pro 8 (`src/app/drumview.rs`; names, numbers, staff
positions and noteheads in `crates/adua-model/src/drums.rs`). The owner called it good for now (2026-11-27). It changed
where many drum notes are written in the score to match Guitar Pro. Drum notes keep Guitar Pro's
sound numbers (91 = rim shot) and play and export to MIDI and GP5 as the sound Guitar Pro gives
them (`Track::sound`). `crates/adua-formats/src/gpkit.rs` is Guitar Pro's kit definition, which `.gp` and `.gpx`
saving now writes; it was read from a drum file of the owner's saved by **Guitar Pro 7** (revision
12019). That file is **copyrighted: never copy it or its music into the repo**.

**Checked with Guitar Pro 8 (2026-11-27):** a file of ours with all 95 sounds and one- and
two-bar repeats opened and played there; the copy GP8 saved (revision 13008) kept every note,
text, section, repeat sign and the kit definition, renaming only the six bongo articulations
("Hand (hit)" became "Bongo high (hit)" and so on), and GuitarCraft reads that copy the same. GP8
writes `String` and `Fret` on drum notes; it doesn't need them from us. The owner heard that the
two don't sound exactly alike but generally play the same: ours are synthesized, and timbales,
agogo, whistles, guiro, cuica, castanets, surdo and the other sounds without a voice in
`synth.rs` share one plain noise. Not seen: a drum track created in GP8 itself (its picture has
"Tinkle Bell", which this kit lacks; it has an orchestral snare, 121, instead). Picture check:
`--show band,drums`.

**Finishing the drum view (2026-11-28, for 0.13.0), from the owner's GP8 pictures of bars 13-32
of `gp8/Drum check.gp`:** sounds far off the staff are written at their own height (`drum_room`
in `score.rs` makes room on the lines of music that need it; each `SysLay` now has its own track
places and height), drum stems reach the middle line, drum stems, single or beamed, follow the
height of their notes as on other tracks (bars 1-8 pictured too), and the bow and golpe signs
are drawn. Compared by picture of ours. A two-bar repeat has one sign across the bar line, as
in the owner's picture. **GP8.1.5's own kit** (a new drum track the owner saved) is ours but for
the **Tinkle Bell**, added as sound 88 (`drums::TINKLE_BELL`; the file and the view call it 83,
like the Jingle Bell, and its element's name tells them apart); it lacks our orchestral snare
(121, from the GP7 file, kept) and plays the shaker as MIDI 82 where we use 54 (left as it is).
**Checked in GP8
(2026-11-28):** a file of ours with the added bell opened without a warning, and the copy GP8
saved kept all 96 sounds, every note and both bells apart (it renamed only the six bongo
articulations, as before). Its drum view lights both rows for either bell. The stick/brush
stroke type and own sounds for the percussion that shares one noise were dropped (owner,
2026-12-04).

**Drum sound fixed (2026-11-27):** we wrote the kit's sound as "Midi/Drum Kit", which GP8 replaced
with an Acoustic Piano when it saved our file. It is now `Drums/Drums/Drumkit` with MSB 0 and the
`Drumkit-Master` patch, as in the GP7 file. Checked: the copy GP8 saved, with the track on its own
sound engine (RSE), kept the drum kit sound.

## Other work of 2026-11-27 (released in 0.11.0 unless it says otherwise)

**Saving a Guitar Pro file keeps its settings (2026-11-27; plan and decisions in
`docs/gp-keep-design.md`).** We rebuild a `.gp` file from our own model, so what the model doesn't
hold used to be lost. The plan is complete (`crates/adua-formats/src/gpkeep.rs`), each step checked by the owner in
GP8. Only per-beat settings are still lost, by the owner's choice; the exact list is `ACCEPTED` in
`gpkeep.rs`, and its test fails on any new loss.

**Keyboards, voices and orchestra (fixed 2026-11-27; the owner opened our new files in GP8 and
GP8's own file in GuitarCraft: "looks good").** GP8
crashed opening a file of ours with voice and orchestra tracks, and we opened GP8's piano, voice,
violin and synth tracks as electric guitars. Guitar Pro tunes every staff, even of these, and puts
each note on a string; `crates/adua-formats/src/gpinstr.rs` now writes and reads them as in `Instruments.gp` (type
names, sounds, tunings with strings added for notes out of reach, concert octaves numbered one
higher). Which part caused the crash was not isolated: guitars, synth, piano (one and two staves)
and drums opened before the fix. GP8 maps our `Midi/<name>` guitar sounds correctly. Still open:
(**Left hand, fixed 2026-11-27:** a lower staff with a rhythm of its own opened correctly but its
notes were lost after one save and reopen here, as only the lower staff's first voice was read.
All its voices are read now, and each staff is written with its own voices from the first place.
Hands are still divided at middle C. A bar can store eight voices since 2026-12-04
(`STORED_VOICES`; the owner chose this over a warning): only 1 to 4 can be picked and edited, the
rest are drawn, played and saved. The owner's GP8 opened an eight-voice bar saved here. Anything reading a bar's content goes through
`STORED_VOICES`, anything offering a choice of voice through `VOICES`.
Checked: GP8 kept a two-hand file of ours unchanged on saving it, and that copy opens and plays in
GuitarCraft);
GP8's icons for these instruments differ from ours; GP8
offered no string ensemble, so ours is written as a violin with that sound.

**Step 2, track settings (2026-11-27, before the model held transposition, sounds, MIDI channels
and Stringed, see "The rest of the track panel"; checked by the owner in GP8: saved copies sound the same,
and differ only in layout, as expected until step 4).** A track keeps what
its file had (`KeptTrack` in `gpkeep.rs`): sound engine, sounds and effects, MIDI channels,
instrument set and notation, transposition, the tuning under a keyboard or orchestral staff, and
the mixer strip, where only a control moved here is changed. All but the mixer go while the
track has another instrument.

**Step 4, layout and views (2026-11-27; the owner checked it in GP8: "looks good").** Bars per line,
zoom, score views and view stylesheets, and the layout and part configuration are kept (the rules
are in the plan; adding a bar or hiding, renaming or moving a track gives our own views).
GuitarCraft doesn't show these: its own line breaks and zoom are unchanged. We still write our
own version number (12025) above content from newer files.

**Step 3, settings tied to bars (2026-11-27; the owner checked it in GP8: "looks good").** Mixer,
sound and master effect changes are kept on the bar they name, so they move, copy and go with it
(those at the very start of the song stay at the start, by the owner's choice);
the flats choice stays with its key and a bar's `XProperties` with the bar. A change of volume or
pan made here drops that control's changes over time. Edge not handled: a master bar pasted from
another song brings its master effect changes, which then apply to the effect in the same place.

**Audio Note Settings** (2026-11-27; checked by the owner, and a changed copy of ours showed the
change in GP8): `NotePlayback` on a note,
read and written as `Duration`, `Offset` (Guitar Pro ticks, 480 to the quarter; ours are 960) and
`RelativeVelocity`; matched to the owner's window picture and a file GP8 saved. The built-in sound
and MIDI export use them; arpeggio notes are left alone, as GP8 says. The window is drawn to
look like GP8's, from the owner's picture of it (its own title bar and number boxes with arrows;
the boxes also take typing, Up and Down, and the mouse wheel); the owner approved it.

**Tab import clean-up** (2026-11-27): the text tab importer now reads tab that is quoted with
">", uses typographic dashes or box lines, has spaces for dashes, or has blank lines between the
strings (`tab_blocks` in `textmidi.rs`). Tested on the demo song's own tab, damaged each way, and
checked by the owner. Also fixed: an ASCII import from the start screen went into a song hidden
behind it; it now opens as a new song. With a song showing it adds a track, as before.

**The name's colour** (2026-11-27, owner; before the rename, and "Adua" is now all in that
orange): "Craft" is the orange of the logo's pick
(`LOGO_ORANGE` in `panels.rs`), on the start screen and in the About window. It was blue, too much
like Guitar Pro. Use the constant anywhere else the name is drawn in colour.

**Contributors** (2026-11-27, in 0.12.0): Help > About has a Contributors tab, after the one in
storytold's apps but only their "grab bag" of names flowing across the window (the owner's choice,
after FilmCraft's; no statistics, sorting or name switches): `CONTRIBUTORS.md` is built into the
app and parsed in `about.rs` (a test fails if a line isn't read). It credits the owner, the Claude
models named in `Co-Authored-By` lines and Craft Anything. **Add a new model there when one starts
co-authoring**, and a person only with their agreement.

**Bar repeat signs** (2026-11-27): Guitar Pro's `SimileMark` is now read and written
(`Simple`, `FirstOfDouble`, `SecondOfDouble`); before, repeated bars of a Guitar Pro file opened
as rests. `Track::played_bar` gives the notes a sign stands for (playback, MIDI, GP5, MusicXML and
text export). A two-bar repeat shows a sign in each of its bars (Guitar Pro draws one across the
bar line). Notes typed into a bar with a repeat sign stay hidden under it. Guitar Pro 8 keeps all
three marks as we write them.

## What 0.9.0 added (older; 0.10.0 is in the next section)

- Dockable and floating panels, and Preferences > AI (Ollama and Claude settings, key in the
  system credential store).
- **Numbered (jianpu) notation** (`draw_num_beat`, `jianpu_degree` in `src/score/draw.rs`; the "2"
  button in `side.rs`; `Track::show_num`, saved in `.gc` only). Checked against Guitar Pro 8 by
  eye; it uses the sounding pitch, which is what GP8 does.
- **Action list and Expression text** as `@` and `>` modes of the command palette (`tools.rs`,
  `expression.rs`, two new shortcuts).
- **AI Assistant panel** (`src/app/aipanel.rs`, `ai::ask` in `src/app/ai.rs`): a docked
  conversation with Ollama or Claude. Return sends (Shift+Return for a new line); no Send button.
- **Layout changes made to match GP8:** files open at 100% zoom (was 110%), mouse-wheel scrolling
  is twice as fast (`line_scroll_speed` 80 in `setup_style`), and note columns are narrower
  (`col_width` in `src/score.rs`).

## What 0.10.0 added (released)

The owner has checked all of the UI below by eye (2026-11-23). The AI model side was driven by unit
tests and live Ollama calls.

- **Layout dropdown in the toolbar** next to Zoom (`panels.rs`, icons in `icons.rs`,
  `LAYOUT_ICONS`): the closed box shows only the current layout's icon; the list shows each icon
  with its name. It is 48 px wide.
- **View menu regrouped** (`menus.rs`): `Panels` (the Show items, Pop Out Panel, Dock All, Reset),
  `Notation`, `Score` (the five layouts and Split Score View), Follow Playback, Zoom, Full Screen.
- **Split score view** (View > Score > Split Score View): the score in two views one above the
  other, each with its own scroll, only in Page - Vertical and Screen - Vertical (both views
  share one layout there). Off by default, saved in prefs (`split_score`). `score()` in
  `bottom.rs` draws one or two `score_pane`s; the pane last clicked follows the cursor and
  playback; the bar between them drags (`split_frac`, not saved).
  Left: a command-palette entry, a mark for the active view, a left/right split for the Horizontal
  layouts if wanted.
- **Recent files** (`home.rs`): two files with the same name are told apart (`recent_labels`: the
  extension, then the folder); files that no longer exist are dropped when the list loads
  (`only_existing`) and when picked (`open_path`). A lost-drive entry is dropped too.
- **AI assistant**, in `src/app/ai*.rs` and `aipanel.rs`: it could change the score through
  cards (removed since, in 0.11.0); it answers questions about GuitarCraft from the user guide;
  every question carries an outline and a summary of the track.

## The AI features

**The rule (owner, 2026-11-27).** The AI Assistant panel only answers. Anything AI changes is a
button for one task, with a preview and one undo step. Don't add free-text editing, and try a new
AI feature on real examples before building it.

**Panel.** The top of the panel shows only a "New chat" button. By the owner's decision it shows
nothing about the provider or model ("I care about the outcome"; that is in Preferences > AI), and
it has no checkboxes: the program decides what goes with a question. If no provider is switched
on, it shows a warning with "Switch on Ollama" (when a model is chosen) and "AI Preferences". The
provider is the first one switched on (Ollama, Claude Code, Claude with a key); there is no
choice in the panel. The owner's settings on 2026-11-27: Claude Code on, Ollama off.

**What is sent with a question** (`ai_send`, `ai_context` in `aipanel.rs`): the matching sections
of the user guide (`aihelp.rs`, plain word matching, at most 4, none if nothing matches), the
song outline (`aitext::outline`), a summary of the whole track (`aifacts::track_facts`: key
signature, every note counted, the scales that fit best with the share of notes inside each), and
the selected bars (or the bar at the cursor) as ASCII tab with the notes, scales and chords found
in them (`aifacts::passage_facts`). Ollama answers at temperature 0.3. A chord chart sends none of
the song parts. The system prompt is `ai::SYSTEM`.

**Suggest Chords** (`src/app/chartsuggest.rs`; why only this and only Claude is in
`docs/ai-design.md`). Tried live once through its own code (`suggest_chords_live`); the window was
checked in a picture with a made-up answer (`--show chartsuggest`). The owner hasn't used it yet.

**Ollama.** "Keep model loaded" (Preferences > AI, on by default, `ollama_warm`): the model is
loaded in the background when the panel shows it, with the same context size as questions (a
different one makes Ollama load it twice), and `keep_alive` is 30 minutes.

**Checked live** before the change cards were removed, with `qwen3:8b`: `help_answers_live`,
`summary_live` and `ollama_answers_live`. An answer took about 100 seconds on the owner's 8 GB card
(`qwen3:8b` does not fit it at 16K context: 20% on the CPU); the owner chose an 8K context.
`qwen3:8b` is no longer installed (2026-11-27), though Preferences still named it.

**Claude with an API key** was never asked a question: the key saved and "Test connection"
worked, but answering needs prepaid API credits, which the owner will not buy. Do not spend time
there unless that changes.

**Claude Code** (`src/app/aicode.rs`, details and limits in `docs/ai-design.md` > "Claude Code")
is how Claude answers now: the owner's own `claude` program and plan. Live answers were seen
through `claude_code_answers_live` in about 4 seconds for two questions, and the owner asked it a
question in the panel. **Terms checked 2026-11-28** (https://code.claude.com/docs/en/legal-and-compliance,
undated): **unclear for us**. It lets an end user sign in to the unmodified program with their own
subscription, but also says third-party developers may not "route requests through Free, Pro, Max,
or Ultra plan credentials on behalf of their users", and doesn't say whether starting the user's
own program counts. The owner was told as 0.13.0 was released. Check again before a release.
**Not rechecked before 0.16.0** (2026-11-29). **Rechecked before 0.17.0** (2026-11-29): the page
still doesn't say whether starting the user's own program counts. Still unclear for us.

## Known problems and things not checked

- **A settings incident (2026-11-23):** the tests used the real `%APPDATA%\GuitarCraft` folder, and
  a full `cargo test` replaced the owner's `preferences.json` (and the recent files) with defaults.
  Fixed: under test `app_dir()` is a temporary folder (`home.rs`, with a test). The owner re-entered
  their settings; anything else they had set in Preferences was lost and no backup was found. If
  settings ever look reset, check that first.
- **Slow local answers:** about 100 s per answer on an 8 GB card. Options: an 8K context, a smaller
  model, or `think: false` for qwen3 (not tried).
- **The bar spacing was tuned from one example** (Morning Walk). Check a busy score with
  16th notes or two-digit frets; if it looks cramped, raise the `11.0` in `col_width`.
- **Comparison with GP8 (2026-11-23, owner opened `samples/Morning Walk.gp` in both):** layout,
  notation pitches, tab and marks agree. Fixed: the numbered lane now sits between the staff and
  the tab with "1=G"; the default dynamic (mf) was hidden at the start of a track, as GP8 showed
  none then (undone later: our files didn't say that dynamics aren't hidden). Open: GP8 shows **no chord names** (G, D, ...) though
  the file defines them with ShowName on; no file saved by GP8 has chord names, so we have never
  checked our encoding (see "What to do next"). Same for the numbered lane (a GP8 file with it on shows
  where GP8 stores it). Dropped (owner, 2026-12-04): their running window showed a `*` (file modified) right
  after opening; a fresh command-line open didn't; the mixer (volume/pan/mute/solo, EQ, track
  visibility) sets `dirty` directly (`bottom.rs`), so a touch there is the likely cause, not
  reproduced. GP8 shows the selected track only (our window shows the whole score), as the file
  carries no ScoreViews.
- **Jianpu, matched to GP8 crops 2026-11-23 (owner's zoomed screenshots of bars 1-6):** chord = one
  digit (lowest string), tie = nothing, hammer-on/legato = arc, tuplet = curved bracket, grace
  underline joined, lane between staff and tab with "1=G". Code: `draw_num_beat` in
  `score/draw.rs`, `num_extent` and the `num_*` fields of `Geom` in `score.rs`. Check with
  `--show numbers`, or a check file made with `adua --convert demo:numbers <path>`. Not compared with GP8: extra voices, a busy
  score, dynamics under the staff touching the lane, repeat bars. Still open: drums (GP8 has none
  either), and `.gpx`/`.gp5` files don't carry the setting (`.gp` does since 2026-11-28, see
  "Numbered notation, finishing it"). No drawing tests yet.
- **Stem direction on a triplet (closed 2026-12-04, no change needed):** the owner pictured
  bar 2 of a freshly made numbered check file in GP8: the triplet's stems are DOWN, as ours.
  The earlier "up" was GP8 drawing our file with every note an octave low (see "Guitar Pro
  files had every pitch an octave low").
- **MIDI:** input has never been tried with a real keyboard; real-time recording isn't built.
  (The sample's slide that couldn't be heard now plays on its track's second channel; the
  owner heard it through the Microsoft GS synth, 2026-12-04.) The owner has no MIDI device; GP8
  plays through Windows' own synthesizer.
- The GP8 guide doesn't state the Windows shortcuts for the Action list and Expression text; we
  use Ctrl+Alt+E and Ctrl+Shift+E by analogy with its Mac ones.

## What to do next

First see "Open after 0.17.0" near the top.

1. **Chord names in GP8: shown now** (fixed 2026-12-04 on `version-0.21.0`; the owner saw G, D,
   Em and C in a file of ours). GP8 needed a file that requires revision 12024, each chord in
   `DiagramWorkingSet` as well as `DiagramCollection`, and the beat's number as CDATA (which of
   the last two matters wasn't separated). **Transposing:** GP8
   renames only chords with a `<Chord>` description after the diagram, so we write one
   (`chord_description` in `gpifwrite.rs`) for major, minor, dim, 7, maj7, m7, m(maj7), m7b5 and
   7b5, with or without a bass note, from the kinds the owner saved from GP8 8.1.5 (files not kept).
   **Checked by the owner** (2026-12-04): GP8's Transpose renamed G, D, Em and C in a file of
   ours (the other kinds listed weren't tried there). Other kinds (sus, aug,
   5, 6, 9, add9, dim7 and more) have none, as GP8's wording for them hasn't been seen. **Kept since
   2026-12-04:** a file's own fingering and description are written back (`chord_item` in
   `gpifwrite.rs`), from the owner's G5 with fingering (`Morning Walk - chord fingering.gp`).
   **Checked by the owner:** GP8 still shows the fingers in a copy of that file saved here.
   In GP8 the "Display fingering" switch is greyed until "Display diagram" is on. Also fixed then:
   the diagram settings and frets were never read back from `.gp` files, so diagrams switched
   on here were off after reopening. Adua shows no fingerings on its diagrams. Two different diagrams under one chord name are
   both written, one collection entry each (2026-12-04, `track_chords`; the owner's GP8 showed both). On other than six strings a
   beat can't hold frets of its own, so there only differing notes give differing diagrams.
2. **Still missing from Guitar Pro 8** (see the gap list): importing TablEdit and Power Tab; of
   instrument changes, those within a bar and drum kits. File password protection was decided
   against. **Design mode** is done (2026-12-07, on `version-0.24.0`, `design-mode-design.md`):
   bar widths, bars per line and beat places are saved in .gc and .gp, and checked by the owner in
   GP8. A layout for each view is left out. Fixed the same day: tracks hidden in GP8's multitrack
   view now open hidden.
3. **Dropped by the owner** (2026-12-04; don't raise them again): the drum stick/brush stroke
   types, own sounds for the percussion that shares one noise, asking them to try Suggest
   Chords, the `*` once seen right after opening a file, and signing the installer (it won't be
   signed anytime soon).
4. **Smaller things seen:** none open. (The "mf" GP8
   shows at the start of a track is shown here too since 2026-12-04: `dynamic_before` in
   `score/draw.rs`, which also stops the mark repeating after a bar of rests.)

## The audit of 2026-11-30, and the fixes (2026-12-01)

An audit in another session (its report: https://claude.ai/artifact/BAfNpnskTMNjknh2fwu8XG; the
owner also has a .docx) found 28 things, C1-C2, H1-H6, M1-M10 and L1-L10. The owner: "Let's go
tackle the issues that were found, now."

**Fixed:**

- C1: a song too large for `.gpx` is refused (limit 986 data sectors a file). How Guitar Pro lays
  out longer lists is still unknown.
- C2: Batch Converter replaces nothing unless **Replace files that are already there** is ticked,
  and never a file of the list or one made earlier in the run. The export window warns and says
  **Replace**.
- H1: MIDI running status.
- H2: every save goes through `safefile::write`; unsaved files are copied every 30 s to
  `recovery/` in the settings folder and reopened after an unexpected end (`recovery.rs`,
  `app/recover.rs`); a damaged `preferences.json` is kept as `preferences.damaged.json`.
- H3-H5, L1: `limits.rs` (64 MB unpacked, 200,000 track-bars, 2,000,000 beats, 16 strings);
  MusicXML with its own entities is refused; checked arithmetic in the importers.
- H6: `.github/workflows/ci.yml`; dock tests fixed; no lint warnings. **The workflow has not run
  yet** (it will on the next push).
- M1, L7: `curl` and Explorer by full path; `curl` ignores `.curlrc`, takes only web protocols,
  limits the answer. M6: stopping a question stops `curl`.
- M2: stylesheet sizes from files are held to limits, and pictures to a pixel limit.
- M3: network songs of a set list wait for **Allow** (`network_hosts` in preferences).
- M4 (in part): silence if the player's lock fails. M7: printing handles owned, failures
  reported. L4, L5, L6, L8, and L10 in part (unsafe code must be documented).
- M5 (in part): Batch Converter runs on its own thread.
- M8 (the owner: "do M8, split into crates", afterwards): the code is a workspace of four crates,
  `adua-model`, `adua-formats`, `adua-audio` and the app at the root (the table in
  `docs/development.md`). Files moved with `git mv`; what changed besides paths: the model
  carries kept Guitar Pro data as a type-erased `Kept` (`kept.rs`) and `gpkeep` puts its own types
  in it; `midi.rs` is split into `midimap` (pure, in the model crate) and the devices;
  `sounds.rs` into the model's part, `gpsounds` (reading) and `sound_changes` (applying them to
  notes); the stylesheet no longer knows egui (`src/fontspec.rs` does); `Notation` and track
  icons moved to the model crate for the Guitar Pro writer; tests that needed two crates moved to
  the higher one. Devices are refused in tests by `adua-audio`'s `testing` feature, which the
  root turns on as a dev-dependency (it replaced the `cfg!(test)` checks that would no longer
  work across crates: L9 is done for those). Converting a sample to every format gives the same
  files as before. The owner then tried the build: sound and MIDI are fine; the tuner is untried, as their
  microphone isn't working (as with Key & Capo's singing).

- **M10, typed errors (done):** the readers and writers answer with `adua_formats::FormatError`
  (`Io`, `Unsupported`, `Damaged`, `TooLarge`, `Empty`; `is_missing()` tells a file that isn't
  there), hand-written, no new dependency. `adua-model`'s `limits` has a `TooLarge` error and
  its readers return `io::Result`. The AI code has `AskError` (`Stopped`, `Setup`, `Unreachable`,
  `Refused`, `Unusable`) instead of comparing for the string "Stopped.". Every message is worded
  as before; the app still shows them with `to_string()`, so nothing looks different. The chart,
  set list and render code followed (below); recovery already returned `io::Error`.

- **M9, `App` broken up (half done):** the 190-odd fields of `App` are now 78 plus 20 groups in
  `src/app/state.rs` (`self.play.looping`, `self.view.zoom`, `self.layout.dock`, `self.clip.beats`,
  `self.history.undo`, `self.browse.show`, `self.pop.*` and so on). Done by script, then by the
  compiler: no behaviour changed, all tests pass. Still to do: more groups (the song and cursor,
  tabs, the tool windows).
- **M9, the long functions (done for the worst):** the longest function was 1068 lines
  (`draw_system`), and is now 30; `palette` (800 lines) is split by its sections and the Effects
  section by its rows; `tracks_panel` (621), `tuning_window` (451), `inspector_body` (410) and
  `parse_gpif` (534) likewise. Each part shares its locals through a small struct
  (`SystemView`, `BarView`, `TrackBar`, `PaletteCtx`, `TrackEvents`, `TuningEvents`). Checked by
  exporting 21 scores to PNG and taking 7 window pictures with the build before and after: every
  file is byte for byte the same. Still over 300 lines: `draw_std_beat`, `draw_tab_beat`,
  `draw_bar_content`, `layout_ex`, `home_ui`, `chord_window`, `inspector_track`, the Guitar Pro 3-5
  importer, `import_midi`, `build_voice_schedule`, `export_gp5`; `run_act` is one `match` over
  every command and is better left whole.

**The long functions, finished 2026-12-04** (the owner asked for the audit's leftovers): none is
over 300 lines now but `run_act` (left whole). Converted files in every format, exported pages and
window pictures (367 files) were byte for byte the same before and after, as were the playback
events of every sample. Not covered: GP3 and GP4 importing (no sample files) and most `--show`
setups. Then the rest of `App` was grouped: `self.file` (song, path, dirty), `self.cursor` (`std_cursor`
is now `self.cursor.std`), `self.open` (the tabs) and `self.tools` (tool windows; `at`, `cs` and
`dir_open` are now `add_track`, `chord_scales`, `directions_open`). Renames only; tests, lint and
the same output comparison pass.
**Dependency checks, run 2026-12-04** (`cargo audit`, `cargo deny`, both installed on the owner's
machine): `url`, `pin-project-lite` and `zip` (2 to 9) were updated, which leaves only
"unmaintained" warnings; no license clash with GPL-3 was seen. The owner said no to running the
checks on GitHub. With the new `zip`, what is inside our `.gp` files is unchanged but their
packing differs (about 3% larger); the owner opened one in GP8 and it looks good.
**Enums, done 2026-12-04** (L2/L3): hairpin, pick stroke, technique, bar repeat sign and the
direction target and jump are enums in `model.rs` (`code_enum!`), saved as the same numbers; a
number with no meaning now reads as none. The page export takes `Background` and `AfterExport`.
Left as numbers or flags: tuplet and 8va (they are counts), and `Note`'s on/off marks. Checked with
a song using every value: playback, the saved data and every export are unchanged.
**Off the window's thread, done 2026-12-04** (rest of M5): opening a
song, exporting and printing run as one job at a time (`src/app/jobs.rs`); the window takes no
clicks or keys meanwhile, and closing waits for an export or print. Opening at startup, charts and
set lists stay as they were (Batch Converter already had its own thread). The print dialog stays on
the window's thread, and the pages are drawn and sent from the job. The owner was asked to open a song, export
a PDF, and print to "Microsoft Print to PDF" (its save box now comes from the job's thread), then said to commit. The
non-Windows print path was changed too and has not been compiled.

**The sound callback, done 2026-12-04** (rest of M4): the callback
owns the player (`Feed` in `audio.rs`) and the window sends it commands (`Audio::play`, `stop`,
`preview`, ...) and reads where it is from atomics, so neither waits for the other. Playing a song
asks the allocator for nothing (`crates/adua-audio/tests/no_allocation.rs`): string buffers come
from a `Pool`, MIDI pitch curves are worked out before playing, and old songs and mixes go back to
the window's thread to be freed. Past 512 sounding notes or 64 ringing strings it allocates again.
Renders of the demo song with every instrument are bit for bit as before. The microphone callback
(`tuner.rs`) was done the same day (below). **Heard by the owner** (2026-12-04) with the MIDI output off: a Chords
& Scales chord sounds and the master volume works during playback. With **Microsoft GS Wavetable
Synth** chosen as the MIDI output, changing it to none left no sound at all, and changing it back
didn't help. Likely cause, found by reading the code and older than this change: the player kept
the old link (muted, to a closed connection) until the next Play. Fixed: it is told at once
(`send_midi_link`), and a MIDI output mutes only the song, not notes played by themselves (Chords &
Scales, test sound). The owner tried the build with the fix: "works good" (2026-12-04).
Older behaviour seen, not changed: a track's volume only applies from the next Play; with a MIDI
output, Volume does nothing to the song; the menu's Volume slider isn't sent to a song already
playing.

**Live track controls, done 2026-12-04** (the owner asked): volume,
pan, mute, solo and both master volume sliders now reach a song that is playing. Playback schedules
every track (`for_live_play`), and the player applies each one's `Level` against the volume it was
scheduled at, gliding over about 5 ms; muted tracks cost as much to play as the others. With a MIDI
output, volume, mute and solo apply from the next note (a long note rings to its end) and pan at
once (the master volume was fixed later, see "Where things stand"). Tracks added or removed during playback are only heard from the
next Play; moving a track during playback would mix up the levels until then (not handled). Audio
export is bit for bit as before. The owner tried it: "sounds good" (2026-12-04).

**Audit leftovers, done 2026-12-04** (the owner: "Do the rest of the audit leftovers"):

- Microphone (rest of M4): the tuner's ring is atomics (`Ring` in `tuner.rs`), so the input
  callback never waits. Untried on a real microphone.
- Rest of M10: chart, ChordPro, set list and render functions answer with `FormatError`, worded as
  before.
- L9: what tests are held back from is in `src/surroundings.rs` (settings folder, other programs);
  it is still `cfg!(test)` there, on purpose, so no test can forget to ask for it. The audit
  suggested passing devices in; sound already refuses under test in `adua-audio`.
- L10: `redundant_clone` warns.
- L10, doc comments (finished after the casts): everything public has one, fields and enum variants
  included, with `# Errors` and `# Panics` on functions, and `missing_docs` warns across the
  workspace. L10 is done. `cargo doc` runs without warnings (put `<Tags>` and
  `[brackets]` in backticks).
- L10, narrowing casts (done after the above was committed): `cast_possible_truncation` warns
  across the workspace. **Narrow with `adua_model::num`, not `as`:** `num::fit::<u8>(n)` for an
  integer (stops at the type's limit where `as` would wrap), `num::whole::<usize>(x)` for a float
  (same as `as`), `num::single(x)` for `f64` to `f32`. Where the low bits are wanted, use
  `to_le_bytes` or a mask. Pages (PDF, PNG) and the demo song's audio are bit for bit as before.

Converting 31 songs to every format gives the same files as before.

**Not tried by hand:** a MIDI input. Printing and crash recovery have been tried by the owner and
work (said 2026-12-04). A network set list was tried the same day with `\\localhost\D$` paths:
stage mode refused until **Allow**, then both songs played.

## Add Harmony (2026-12-01, on `version-0.18.0`)

The owner asked whether harmony for a singer's track would be a good feature (whole track, selected
parts, or a new track), heard our three-step plan and said "yes, build step 1". Built: **Tools >
Add Harmony** (`src/harmony.rs`, `src/app/harmonyui.rs`; the guide's "Harmony"): a third, sixth or
octave above or below, from the key signature, into a new track under the part, for the whole track
or the selected beats.

- Choices of ours: the new track copies the instrument at 80% of the volume; all voices; chord names
  and text left off it; a note outside the key takes the major or minor interval its letter gives
  (flat 3rd and 7th read as lowered, others as raised); strings kept where they fit, notes that
  don't fit left out and counted; natural and pinch harmonics become ordinary notes; a bar repeat
  sign is written out when the keys differ or only beats are selected.
- **Step 2, built the same day** (the owner, after the capo fix: "sure, fix those too, then move
  to step 2"): **Follow: The key and the chord names**, the default where chords are named. A
  harmony note outside the chord moves to a chord note 3 to 7 half steps away (7 to 12 for a
  sixth) when the melody note is in the chord, longer than a quarter, or at the start of the bar
  or its middle; octaves don't move. Chords come from every track (the harmonized one first) and
  last until the next; an unreadable name such as N.C. ends them. On a capo track the beat's notes
  decide whether a name is the shape or the sound; with no notes it is taken as written. A bar
  repeat sign stays only when the harmony under it is the same. These rules are all ours.
- **From and Into** (the owner, after committing step 2: "it might be nice to be able to add the
  harmony to an existing track, or pick a source and a destination"): the window picks the part
  harmonized, and a new track or any pitched track (the same one too) with the voice to write.
  This covers step 3's "another voice on the same staff". Choices of ours: the first free voice is
  offered; only bars with something to harmonize are written, and only the selected beats, with
  rests filling a longer note they cut into; notes there are written over after a warning with
  their number; chord names and text there stay; a repeat sign on a changed bar is written out;
  lyrics are merged only for voice 1; from an instrument without strings onto one with them, the
  lowest fret is used. A new track still gets every voice.
- **Not built or asked for:** warnings outside a singing range (the rest of step 3).
- Checked: tests (414 pass, 7 ignored) and pictures (`--show harmony`). Tried by the owner 2026-12-04: a
  harmony track (`make`, a third above the demo's guitar) opens in GP8 without a warning and sounds
  in harmony with it.
- Seen while reading and then fixed (the owner: "yes fix that bug"): **Tools > Transpose**
  worked out pitches without the capo (`transpose_song` in `src/app/actions.rs`), so **Steps of
  the key's scale** gave wrong notes on a track with a capo, and a partial capo could change a
  pitch when a note moved to another string. It now counts `capo_at`; a flows test covers both.
  Two more found then, fixed at the owner's word: moving a note to another string now counts a
  partial capo, and Transpose with **Change the key signature too** is one undo step.

## Key & Capo (2026-12-01, on `version-0.18.0`)

The owner liked the key and capo finder idea, asked how it would work, and wanted both the capo
finder and the singing range: "let's build it and I'll decide if I like it or not". After the
build: "I'll say it works. My computer's microphone isn't working so I can't test it", and had it
committed. A window of the chord chart (toolbar and **Edit > Key & Capo**;
`src/keyfit.rs`, `src/app/keyfitui.rs`; the guide's "Key and capo"): **Easier shapes** (capo 0 to
7, same sound) and **Fit my voice** (keys that put the melody in the singer's range), with notes
chosen from a list or sung (the tuner's pitch detector and input; held 0.6 s, then **Use**). The owner
asked for a way to the microphone settings, as an unset microphone looked like a broken feature: a
gear at the bottom right (the owner moved it there, out of the way) opens Windows' sound settings (`ms-settings:sound`), and after an error
or 4 s of silence the window says so, with buttons for those and the privacy settings and **Try
again**. A level bar shows sound coming in. The Settings pages have not been opened from Adua in a
test.

- **The chart's Key stays the key the chords are written in**, as Transpose and number charts
  already had it. We had proposed making it the sounding key; changed while building, as that would
  have broken number charts and existing capo charts. With a capo, the page and stage mode now add
  "Sounds in ...". The owner was told.
- Choices of ours: "easy" is a fixed list of open shapes, counted once per different chord; ranking
  by that count even when it means a high fret; one capo shown per key; the voice range saved in
  preferences (`voice_low`, `voice_high`), the melody's only while the chart is open.
- Not done: reading a melody from a score; the chart's tuning note (the window says it isn't
  counted); other tunings.
- Checked: tests (390 pass, 7 ignored) and pictures (`--show keyfit`, `capofit`). **Singing has
  never been tried with a microphone** (tests use none), and the detector was made for strings.
  The owner couldn't try it either: their computer's microphone isn't
  working, so don't ask them to test singing until they say it is.

## Chord progressions (2026-12-01, on `version-0.18.0`)

The owner found the progression builder interesting, said their physical circle of fifths does
something like it with a rotating overlay, and left the design to us: "Let's do whatever would work
best for our UI". Built as a **Progressions** view in the Circle of Fifths' right column
(`src/progressions.rs`, `src/app/circle.rs`; the guide's "Progressions"). The wheel's shaded
block already does the overlay's job. Choices of ours: six ready-made progressions for major keys
and six for minor; borrowed chords (major: flat III, iv, flat VI, flat VII; minor: IV, V); the
"often comes next" table; 1.1 s a chord, strummed, with no tempo setting or loop; your own holds
eight and isn't saved when Adua closes; **Add to chart** writes one chord to a bar. The signature
in words moved to the Scale heading. The window also opens on a chord chart's key now.
Progressions can't be put into a score (Put on beat still adds one chord). Checked: tests and
pictures (`--show progressions`). **Not heard or tried by the owner yet.**

Tests that day: 379 in the app pass (7 ignored); clippy as before. `cargo test --workspace` ran an
`xtask` test program built when the folder was still under `GuitarCraft`, and three of its tests
failed looking there; `cargo test -p xtask` passes all 9. `cargo clean` should cure it (not tried).

## Possible: songwriting tools (discussed and shelved 2026-12-01)

**Not planned**, apart from the progression builder, since built (see "Chord progressions").
The owner asked what might help songwriters, liked the lyric view with a rhyme
finder, then shelved it: "I'm not sure I want to proceed with it". Don't start it unless asked.
Nothing was built.

**The sketch, as proposed (chord charts only):**

- A **Pages | Lyrics** switch above the chart's middle area (a separate window was the other
  choice, never answered). Typing stays in the Section panel.
- Syllables per line, ignoring chords and bar lines. Later sections of a kind are compared line by
  line with the first of that kind, with differences marked.
- Rhyme scheme letters for line endings, perfect and near rhymes told apart; optional stress marks.
- Click a word for rhymes grouped by syllable count; clicking a rhyme copies it, so lyrics never
  change by themselves. No AI or internet.
- Order: dictionary, counts and view; scheme and section matching; rhyme finder; stress marks and
  correcting a count (saved with the chart).

**Dictionary:** CMU Pronouncing Dictionary (https://github.com/cmusphinx/cmudict), over 134,000
entries, 2-clause BSD (its notice would have to be included). Size, from memory and unchecked: a
few MB as text, about 1 MB compressed. Limits: American English only; "fire" or "hour" may be sung
as one syllable or two; unlisted words would need a guess from spelling, marked as one; it holds
many names and rare words with no frequencies, so good rhyme lists need a word-frequency list too
(none chosen, no license checked).

**Other ideas from the same talk:** chart playback, a progression builder, a key and capo finder
for a singer's range, an idea recorder (close to the audio tracks and line-in the README says
aren't planned), drafts and spare lines, and a song catalog. The owner at first called the two
other ideas that need chord playback (read as chart playback and the progression builder) too big
for now, then asked for the progression builder in the Circle of Fifths. Chart playback is still
set aside.

## The instrument views (2026-12-02, released in 0.19.0)

All asked for by the owner.

- **New instruments:** Mandolin and Banjo (open G, five strings, the short fifth string's fret
  numbers counting from its own open note; offered to change that, no answer yet).
- **New views:** Bass, Mandolin and Banjo necks (`src/fretboard.rs`, `instrument_neck_panel` in
  `src/app/bottom.rs`), each for tracks of that instrument.
- **Drum Kit** (`src/app/kitview.rs`): a picture of the kit from the player's seat (both choices
  agreed by the owner). Pieces flash as struck; a click adds or removes one. The old "Drumkit"
  view is now **Drum Staff**; in the code it is still `Pane::Drums` (saved layouts use the name)
  and the new one `Pane::Kit`. Flashes come from the written notes at the playback position, not
  from the audio voices, which can't show a repeated hit; so it must read `Track::played_bar`
  (it first went dead on bar repeat signs: found by the owner, fixed). A click can't add an open
  or pedal hi-hat, a choke or a side stick.
- **Toolbar:** a **Views** list replaced the view icons. **Menus:** Pop Out Panel is gone from
  View > Panels (right-click a panel's tab instead), and items in menus with ticks line up.
- **Mandolin in files:** no Guitar Pro file has shown us its name for a mandolin, so `.gp` writes a
  steel guitar with the mandolin icon and the sound "Midi/Mandolin", and reading turns that back
  (`gpif.rs`, `gpifwrite.rs`). Tried by the owner 2026-12-04:
  such a file opens in GP8 without a warning and sounds like a mandolin.
- **Documentation:** the user guide and README cover the new views (`docs/readme/necks.png`,
  `kit.png`; `drums.png` and `editing.png` retaken). `necks.png` is three screenshots' bottom
  panels stacked, taken with a temporary `--show` hook that was removed. `--show` takes
  `mandolin`, `bass`, `banjo`, `drums` (the staff) and `kit`; `band,kit` gives a drum track.
- **Tried by the owner** (said 2026-12-04): the Drum Kit's timing and clicking the bass and banjo
  necks; don't ask again.
- **Decided against:** a violin view (the owner, after hearing the effort).
- The guide's pictures of the necks, kit, drum staff and main screen show and read well in the
  guide window (the owner, 2026-12-04).

## Playing note highlight (2026-12-02, released in 0.19.0)

The owner didn't want the orange column round the playback line, but a glow on what is playing, and
a choice. **Preferences > Interface > Playing note highlight**: Glow (the new default, also for
existing users), Box, Arrows, Column (the old look), None (`PlayNote` in `src/score.rs`, drawing in
`src/score/playing.rs`). The line ("Playing cursor style") and the played bar's shading are separate
settings, unchanged. **Playback colour** (also asked for) colours all three in the score only; the
neck and drum views keep their own orange. The user guide's "Playing back" covers all of it. Pictured part way through playback (`--show
playing`); the owner said it looks good (2026-12-02). The colour picker wasn't tried by us.

## Idea: a chord chart from a song (discussed 2026-12-02)

**An idea only; don't start it unless asked.** The owner asked whether a score with chords, lyrics
and a vocal track could generate a chord chart, then chose to keep it here as an idea. Nothing was
built.

- **Proposed:** **File > New Chord Chart from Song**, asking for the vocal track only if there are
  several. It opens a new, unsaved chart: a one-off copy, not kept in step with the score.
- **What the score gives:** chord names on beats (they may be on another track than the words;
  match by place in the bar); the track's lyrics with syllables joined into words and the typed
  line breaks; section markers; the playing order from repeats, endings and jumps
  (`Song::play_order`); bar lines (`| G /// |`) for parts without words; title, artist, tempo,
  time, key and capo.
- **Limits:** one lyric line per track, so different words on a repeat are lost (Guitar Pro
  imports keep only the first line); without markers there is one long section; chord names
  wouldn't be guessed from notes at first.
- **Effort (an estimate):** medium: a converter with tests and a menu entry, no file format
  changes. The fiddly parts are a chord changing inside a word and complicated repeats.

## The first-run tour (2026-12-06, on `version-0.23.0`)

The owner asked for the walkthrough that other programs show at the first start. They chose a
**passive** one for now (cards to read, nothing to do) and agreed the stops below.

- **What it is:** `src/app/tour.rs`. Nine steps: welcome, start screen, score, editing palette,
  transport, tracks and mixer, instrument views, command palette, closing card. It dims the window,
  outlines the part described and puts a card beside it (Back, Next, Skip tour). Keys: Right, Down
  or Enter go on, Left or Up back, Esc leaves; other keys are swallowed so Space can't play behind
  it, and clicks are blocked.
- **How it finds the parts:** the code that draws each part calls `self.tour.anchor(Target::X,
  rect)` (the panes in `dockui.rs`, the transport and Views list in `panels.rs`, the buttons and
  tabs in `home.rs`); the call does nothing while the tour is off. A part with no rectangle (a
  closed or floated panel, a chord chart open) gets its card in the middle with no outline, so a
  step is never lost. To add a step: a `Target` if it needs one, an anchor call, and an entry in
  `STEPS`.
- **When it shows:** once, at the owner's first start (`Prefs::tour_seen` holds the version last
  shown; it is set the moment the tour starts, so closing the window part way doesn't bring it
  back). Not for pictures, tests or when a file was named on the command line. Raise `VERSION` in
  `tour.rs` to show it again to everyone after a release with something big.
- **Showing it again:** Help > Take the Tour, the command palette's `tour`, and **Preferences >
  General > Show the tour at the next start** (a switch, on while the current version is unseen).
  "Restore defaults" on that tab leaves it alone, or it would replay the tour.
- **The example song:** when the tour reaches the score and nothing is open, it opens the demo song
  ("Morning Walk", `Pending::Demo`), which is not a file. It stays open in a tab afterwards. With a
  song already open it uses that.
- **Pictures:** `--show tour` (first step) or `tourN` (step N counting from 0). Looked at by us for
  steps 2, 4, 5 and 7 and the Preferences row; they read well.
- **Not done or not checked:** the user guide doesn't mention the tour yet (it should, see "How we
  work here"); not tried with a floated panel or a customised layout, nor with a chord chart open
  when it starts; the switch in Preferences wasn't flipped and the app restarted by hand; nobody
  but us has seen it. Tests: two in `tour.rs` (the step list, where the card goes). Clippy and
  the whole suite passed before the Preferences switch was added; after it, clippy and a build.
- **Left out on purpose:** harmony, ear training, key finder, chord charts, set lists, the tuner,
  printing and the assistant (one line on the last card). A separate chord-chart tour was
  suggested, not asked for.

## How we work here

- **Never commit or push to `main`.** Work on the version branch (`version-0.18.0` now).
- **"Release to GitHub"** (also "commit and release to github") means all of this, without stopping
  to ask in between, unless a step fails (the owner, 2026-11-28 and again 2026-11-29, after a
  release was wrongly left as a draft): commit and push, pull request into `main` with a merge
  commit, then
  `git push origin origin/main:release` (check it fast-forwards), wait about 3 minutes for the
  workflow to draft the release, check the checksums, **publish it**. Then make the next
  `version-X.Y.0` branch from `main`, switch to it, bump it with `cargo xtask version set`, and
  delete the merged branch locally and on GitHub. Details in `docs/releasing.md`, whose step of
  trying the MSI before publishing the owner's flow leaves out unless they ask to test first.
- **Don't commit or push unless asked**; the person says "commit that" or "push to github".
- **Files the owner is asked to open or save** all go in `shots/` (ignored by git); give the full
  path, and ask them to save there too.
- **Say before a long command** (a test run or build can take minutes with nothing to show).
- **When asking the owner to try something, start the app for them**, normally (no file on the
  command line) unless they ask, and say which app and which file to use. Don't ask them to repeat
  a check they have done.
- **Tests make no sound** and open no microphone (`audio.rs`, `tuner.rs`, with a test): keep it so.
- **README** (the owner's wish, 2026-11-27, as in Dunbrec's): only a brief, high-level overview.
  Technical details go in `docs/development.md` and how to use things in the user guide, not in the
  README. It must still say what the AI sends (`docs/ai-design.md`). The owner wants the Chords &
  Scales pictures in it. Ask before dropping pictures or other things they may want. GitHub shows
  `main`'s README; a change wanted there before a release goes by a pull request of its own.
- **The user guide** (`GUIDE` in `src/app/tools.rs`, Help > User Guide): the owner first asked to
  delete it (the app is too young), then kept it because the AI Assistant answers from it. **Keep it
  up to date** when a feature changes; 0.13.0's features were added as they were built.
- **Keep the AI panel simple.** The owner dislikes controls they have to reason about and anything
  that spends room on setup details. Decide in code; put settings in Preferences.
- **Don't edit files in `%APPDATA%\Adua` by hand** without the person's say-so (the tool
  refused once); tell them what to change instead.
- **The app locks its own exe on Windows** while it is open: `cargo run --release` and
  `cargo build --release` fail with "Access is denied" until it is closed. Ask the owner to
  quit it (it may have unsaved work, so don't force it), build, then start it again for them. To check a change while it is open,
  build into another target directory (`CARGO_TARGET_DIR=<scratch> cargo build --release`) and
  take a picture with `--screenshot`; `--show ai` or `--show fretboard,keyboard` opens panels.
- **Edit files with small, exact edits.** `sed` with `\n` or `{}` in the pattern often silently
  does nothing; check the result, or use the edit tool.
- **`cargo test` takes one name filter** (`cargo test aitext`, not two).
- **Sample to test with:** `samples/Morning Walk.gp` (12 bars; sections Intro 1-4, Verse 5-8,
  Outro 9-12; tracks "Steel Guitar" and "Electric Bass").
- The person has old eyes: keep text large and readable in new windows.
- The owner's machine: RTX 3060 Ti with 8 GB; on 2026-11-27 Ollama listed `qwen3.5:4b` and
  `qwen2.5-coder:7b`.
- Git warns "LF will be replaced by CRLF" on every commit; it is harmless here.

## Updating from inside Adua (2026-12-07, on `version-0.24.0`)

Asked for by the owner. Help > Check for Updates now has **Update now** for a copy the installer put
there (`src/updater.rs`): download, check against `SHA256SUMS.txt`, the unsaved-changes questions,
close, install with a progress bar, restart and reopen the files. A copy of the exe in a temporary
folder does the installing. Portable and development copies keep "Open the download page". Added the
`sha2` dependency. Tried by the owner 2026-12-07: the update from a 0.0.1 build to the published
0.23.0 worked. Not tried: an everyone-on-this-computer install, and the restart's message and
reopened files (0.23.0 has neither; they show from the first update after 0.24.0).
