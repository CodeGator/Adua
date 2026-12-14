# Handoff

Trimmed 2026-12-09, after releasing 0.25.0 and starting `version-0.26.0`. What was built and
released is in git history, the GitHub releases and the user guide, so this file keeps only what
isn't there: where things stand, what is still open, rules and decisions to keep, and traps.
Then read `docs/gp8-feature-gaps.md` (what is left to build) and `docs/ai-design.md` (the AI rules
and ideas). The earlier, longer handoff is in git history if a detail is missed.

## Where things stand

- **Released:** v0.25.0, published 2026-12-09 (https://github.com/CodeGator/Adua/releases/tag/v0.25.0),
  from PR #36: Power Tab and TablEdit import, sound labels, MusicXML clef changes, and a Design mode
  layout for each view. Releases 0.16.0 and later are published; 0.1.0 to 0.15.0 are unpublished
  drafts (tags kept). MSI and portable zip, unsigned, with GitHub's generated notes; the downloads
  were not installed by hand. The per-view Design layout has not been opened in Guitar Pro 8.
- **Working branch:** `version-0.26.0`, made from `main` after 0.25.0; version bumped to 0.26.0.
  **Branches on GitHub:** `main`, `release`, `version-0.26.0`.
- **Rust here matches CI's** (1.100.1 as default, as `ci.yml`): the older default let through lints
  CI refused. When raising CI's version, change the default with it (`rustup default X`).
  `release.yml` still builds with the newest stable.
- **Tests:** `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`
  were clean at the last release. Some tests are `#[ignore]`d live tests needing a model, a key or a
  Claude Code sign-in. `cargo test` takes one name filter.
- **The installer:** `Scope="perUserOrMachine"`; the wizard runs the search for older versions
  itself; see "What the installer does" in `docs/releasing.md`. An "Everyone on this computer"
  install was never run (it needs an administrator). Three SYSTEM-owned `*.rbf` files are left in the
  owner's install folder from old failed updates. A write-up of the problem for the owner's other
  repositories: https://claude.ai/artifact/Pzdxd4tQevGEGFYvXgpoSK
- **Updating from inside Adua** (`src/updater.rs`, Help > Check for Updates > Update now): works
  for an installer copy; portable and development copies keep "Open the download page". Not tried:
  an everyone-on-this-computer install, and the restart message and reopened files (they show from
  the first update after 0.24.0).

## Still open or untried

- **Not reported on by the owner:** the Sound Changes screens, the Progressions view in the Circle of Fifths, MIDI page turning (no real device
  and the owner has none; Bluetooth MIDI may not show on Windows; a device plugged in after Adua
  starts has to be chosen again), the app icon beside the name on the start screen, and Help >
  Help Center being gone (F1 opens the guide on a score, Keyboard shortcuts on the start screen and
  in a chord chart, so the menu's F1 is wrong on the start screen; making F1 open the guide
  everywhere was offered).
- **Never tried with hardware:** a MIDI keyboard (note entry; real-time recording isn't built), the
  tuner (the owner's microphone isn't working), Key & Capo's singing. **Don't ask the owner to test
  anything with the microphone until they say it works.**
- **The tour** (below): the user guide doesn't mention it yet; not tried with a floated panel, a
  customised layout or a chord chart open at start; the Preferences switch wasn't flipped by hand.
- **Add Harmony:** warnings outside a singing range aren't built.
- **MIDI output:** a device keeps a lowered master volume if Adua is closed with it; the controller
  tops out at 127. A track's volume applies from the next note with a MIDI output.
- **Tracks added or removed during playback** are heard from the next Play (a removed one plays on).
- **Claude with an API key** was never asked a question (needs prepaid credits the owner won't
  buy). Don't spend time there.
- **Slow local answers:** about 100 s per answer from Ollama on an 8 GB card (RTX 3060 Ti); options
  were an 8K context, a smaller model or `think: false` for qwen3 (not tried).
- **Not compared with GP8:** dynamics under the staff touching the numbered-notation lane. The
  Windows shortcuts for Action list and Expression text (Ctrl+Alt+E, Ctrl+Shift+E) are ours by
  analogy with GP8's Mac ones. GP8 doesn't show "Force 11-16" as on after reopening, even from its
  own file; ours does. Chord kinds other than major, minor, dim, 7, maj7, m7, m(maj7), m7b5 and 7b5
  have no `<Chord>` description, so GP8's Transpose doesn't rename them (its wording hasn't been
  seen).
- **Older Guitar Pro files (.gp3 to .gp5, .gpx), checked 2026-12-14 against real files** from
  alphaTab's `test-data` and PyGuitarPro's `tests` (215 files, all open; compared with what
  alphaTab's own tests assert). **None are in the repository** (their licences are unclear, and
  `tests/fixtures` is for files the owner made); the check was a throwaway loader outside the repo.
  To repeat it, clone those two repos shallowly and load each file with `load_song`. What is
  **not** done:
  - **Whammy bar:** only that a beat has one is kept, not its curve. A `.gp5` we write gets a
    generic dip; `.gp` and `.gpx` keep the flag only.
  - **Bend, release, bend** (and any bend with more points than bend, bend-and-release, pre-bend
    and pre-bend-and-release) is read as a plain bend: the model has no kind for it.
  - **Sound changes inside a bar** are dropped on reading `.gp3` to `.gp5` (the model changes
    sound at the start of a bar). A change to the sound a track already has is ignored.
  - **Artificial and pinch harmonics are one thing** in the model (`pinch_harmonic`), as `.gp`
    already had it, so a `.gp5` artificial harmonic saves back as a pinch one.
  - **No `.gp5` 5.00 file to test with:** the 5.00 track header (15 bytes of sound bank, not 16)
    was worked out from `Demo v5.gp5` and is covered by no test of its own. Nor have we seen a
    `.gpx` saved by Guitar Pro 6 itself, or opened a `.gp5` we wrote in Guitar Pro.
  - **Reading was compared by eye, not exhaustively:** chord diagrams, drum tracks and
    multi-track songs in `.gp3` to `.gp5`, lyrics, and `.gpx` and `.gp` contents beyond opening.
    The one big file (`fade-to-black.gp4`, 10 tracks, 216 bars) opens but wasn't checked bar by bar.
  - **Also dropped on reading `.gp3` to `.gp5`** (found 2026-12-14 by reading `gpimport.rs`, not
    yet tried on real files, so check before fixing):
    - **Tuplets** other than 3, 5, 6, 7 and 9 come in as plain notes (`read_beat`), so a bar's
      rhythm would be wrong.
    - **Chord diagrams:** only the chord name is read (`read_chord`), so the diagram and fingering
      are lost, including those the `.gp5` writer wrote.
    - **Line breaks:** the flag after each bar is read and thrown away, though the writer saves it.
    - **Slide kinds:** in from above or below, out up or down, shift and legato are all read as
      one flag; `NoteFx` has `slide_in_above`, `slide_out_up` and `shift_slide` for them.
    - **Grace notes** keep only their fret (not length, position, dynamic or hammer); a **trill's
      speed** and a **harmonic's pitch or fret** are discarded.
    - **Mix table changes** other than instrument and tempo (volume, pan, chorus, reverb and so
      on) are read and thrown away.
    - **Track flags** for mute, solo and hidden are, I believe, ignored (a track always comes in
      visible and not muted); unchecked.
    - **Never played or drawn:** the old files were only loaded; none was opened in the app, so
      how an imported `.gp3` to `.gp5` song plays and looks is unchecked.
  - 29 of the `.gp3`/`.gp4` files leave 4 unread zero bytes after the last bar; taken to be
    padding (every bar before lines up), not confirmed.
- **Settings reset?** If settings ever look reset, see "Traps" (the 2026-11-23 incident) first.

## Decisions to keep (the owner's)

- **Dropped; don't raise again:** the drum stick/brush stroke types, own sounds for the
  percussion that shares one noise, asking them to try Suggest Chords, the `*` once seen right after
  opening a file, signing the installer (not anytime soon), grouping the last loose fields of `App`
  (M9 is otherwise done) and lifting the `.gpx` size limit (see the gap list), a violin view,
  password protection of files, and a Claude (API key) test.
- **Claude Code terms:** the owner is satisfied the integration complies with the terms, usage
  policies and applicable laws. **Don't recheck or raise it before releases** unless Adua's use of
  Claude changes.
- **The AI rule (2026-11-27):** the AI Assistant panel only answers. Anything AI changes is a
  button for one task, with a preview and one undo step. No free-text editing; try a new AI feature
  on real examples before building it. **Keep the panel simple:** nothing shown about the provider
  or model, no checkboxes; the program decides what goes with a question; settings live in
  Preferences > AI. Provider is the first one switched on (Ollama, Claude Code, Claude with a
  key). The owner's settings: Claude Code on, Ollama off. What is sent with a question is in
  `ai_send`/`ai_context` (`aipanel.rs`) and `docs/ai-design.md`; the README must say what the AI
  sends.
- **Shelved ideas; don't start unless asked:**
  - *Songwriting tools* (lyric view with syllable counts, rhyme scheme and a rhyme finder; CMU
    Pronouncing Dictionary, 2-clause BSD, American English only, no word frequencies chosen).
  - *A chord chart from a song* (File > New Chord Chart from Song; medium effort). Settled with the
    owner 2026-12-09: a separate file with no link back, so editing the score later never changes the
    chart. It assumes a vocal track and a guitar track, bars marked with section names, and chord
    names already on the guitar beats (no arpeggios or fingerpicking, no guessing names from notes;
    `theory::identify` could name chords from notes later). Steps: cut sections at the markers, join
    lyric syllables into words, put each chord above the syllable on or after its beat, write
    singing-free bars as bar lines, write a repeated chord once, and fill in key, time and title.
    Repeat signs go in the chart's map as extra entries (the chorus, then a "repeat chorus"), not by
    copying sections. Open: where a lyric line ends (the score has no lyric lines; a setting is the
    likely answer) and verse 2 with different words. The owner likes it but it isn't ready to build.
  - *A lead sheet from a song* (File > New Lead Sheet from Score; raised 2026-12-09 from a worship
    lead sheet the owner showed: melody on one treble staff, typeset chord symbols over it, two
    stacked lyric lines, boxed section labels, 1st and 2nd endings, text cues, a key box). Not a new
    file format: it is a one-off copy of the song as an ordinary score with only the melody track,
    the guitar track's chord names copied onto it, the lyrics, and a lead-sheet layout; it shares
    most of its work with the chord chart idea above. Missing today, biggest first: several lyric
    lines per track (a beat holds one syllable; Guitar Pro keeps several, which would need checking
    before relying on it), typeset chord symbols (superscripts and stacked slash chords; they draw
    as plain text), a view that shows another track's chord names over the vocal staff, and the
    page furniture (key box, boxed section labels, stacked cues). A single-verse version is far
    cheaper. The owner said not to tackle it yet.
  - *Chart playback*, an idea recorder, drafts and spare lines, a song catalog.
- **No numbered-notation check files are kept in the repository** (make one with
  `--convert demo:numbers <path>`). **Give the owner GP8 steps one at a time**; they aren't
  familiar with its numbered-notation feature.
- **The app is Adua** (renamed from GuitarCraft 2026-11-29). The local folder is still under
  `GuitarCraft`, and old notes in git say GuitarCraft. Help > About keeps the CodeGator crocodile
  and no "Free software" line or "All rights reserved" (its License tab still gives the GPL).
  The carry-over for existing users is under "The old name" in `docs/releasing.md`.
- **Don't copy storytold's build, packaging or release files.** The owner didn't want copies (the
  `release.yml` came from a repository with no license file found); ours were written fresh from
  requirements. The signing variables are `ADUA_SIGN_*` (none set). The GitHub environment `release`
  admits only the `release` branch, so the workflow asks for it only there.
- **Contributors tab** (Help > About, `CONTRIBUTORS.md` built in and parsed in `about.rs`): credits
  the owner, the Claude models named in `Co-Authored-By` lines and Craft Anything. **Add a new
  model when one starts co-authoring**, and a person only with their agreement.
- **The name's colour:** "Adua" is the logo's orange (`LOGO_ORANGE` in `panels.rs`); use the
  constant wherever the name is drawn in colour.

## How we work here

- **Never commit or push to `main`.** Work on the version branch (`version-0.25.0` now).
- **Don't commit or push unless asked**; the owner says "commit that" or "push to github".
- **"Release to GitHub"** (also "commit and release to github") means the whole checklist without
  stopping to ask in between, unless a step fails (a release was once wrongly left as a draft):
  commit and push, pull request into `main` with a merge commit, then
  `git push origin origin/main:release` (check it fast-forwards), wait about 3 minutes for the
  workflow to draft the release, check the checksums, **publish it**. Then make the next
  `version-X.Y.0` branch from `main`, switch to it, bump it with `cargo xtask version set`, and
  delete the merged branch locally and on GitHub. Details in `docs/releasing.md` (whose step of
  trying the MSI first the owner's flow leaves out unless they ask to test first).
- **Files the owner is asked to open or save** go in `shots/` (ignored by git); give the full path.
- **Say before a long command** (a test run or build can take minutes with nothing to show).
- **When asking the owner to try something, start the app for them**, normally (no file on the
  command line) unless they ask, and say which app and file to use. Don't ask them to repeat a check
  they have done.
- **Tests make no sound and open no microphone** (`audio.rs`, `tuner.rs`, with a test): keep it so.
  What tests are held back from is in `src/surroundings.rs` (it stays `cfg!(test)` on purpose).
- **README:** only a brief, high-level overview (as in Dunbrec's). Technical details go in
  `docs/development.md`, how to use things in the user guide. Keep the Chords & Scales pictures;
  ask before dropping pictures. GitHub shows `main`'s README, so a change wanted there before a
  release goes by a pull request of its own.
- **The user guide** (`GUIDE` in `src/app/tools.rs`, Help > User Guide): **keep it up to date** when
  a feature changes (the AI Assistant answers from it). Pictures: `GUIDE_PICTURES` in `tools.rs`,
  files in `docs/readme/` and `docs/guide/`; how to retake them is in `docs/development.md`.
- **Don't edit files in `%APPDATA%\Adua` by hand** without the owner's say-so; tell them what to
  change instead.
- **The app locks its own exe on Windows** while open: `cargo build --release` fails with "Access
  is denied". Ask the owner to quit it (it may have unsaved work; don't force it), build, then start
  it again for them. To check a change while it is open, build into another target directory
  (`CARGO_TARGET_DIR=<scratch> cargo build --release`) and take a picture with `--screenshot`;
  `--show ai`, `--show fretboard,keyboard` and others open panels (`--show tour`, `tourN`, `ear`,
  `pitch`, `stage`, `setlist`, `circle`, `keyfit`, `capofit`, `progressions`, `harmony`, `numbers`,
  `playing`, `kit`, `drums`, `band`...).
- **Edit with small, exact edits.** `sed` with `\n` or `{}` in the pattern often silently does
  nothing; check the result, or use the edit tool.
- **Sample to test with:** `samples/Morning Walk.gp` (12 bars; sections Intro 1-4, Verse 5-8, Outro
  9-12; tracks "Steel Guitar" and "Electric Bass").
- **The owner has old eyes:** keep text large and readable in new windows.
- Git warns "LF will be replaced by CRLF" on every commit; harmless here.
- Under `cargo test --workspace`, an old `xtask` test program built when the folder was named
  `GuitarCraft` may fail; `cargo test -p xtask` passes, and `cargo clean` should cure it.

## Traps (things learned the hard way)

- **egui deadlock:** asking egui anything from inside `ctx.input(..)` deadlocks (Esc with Chords &
  Scales open locked up every release from 0.3.0 to 0.13.0). Use `widgets::escape_pressed`. A test
  that hangs with almost no CPU is probably this.
- **Tests and settings:** tests once replaced the real `%APPDATA%` `preferences.json` with defaults
  (2026-11-23). Under test `app_dir()` is a temporary folder (`home.rs`); keep it that way. A damaged
  `preferences.json` is kept as `preferences.damaged.json`.
- **Guitar Pro 8 numbers middle C as C5.** We write `ConcertPitch` and `TransposedPitch` that way
  (`gpifwrite.rs`); GP8 draws from them, though it plays from string and fret. Numbered notation
  and its octave dots come from the written pitch.
- **GP8 needs `GPRevision` 12026** to honour numbered-notation-only; we write it when a track has
  it. Chord names show in GP8 only when the file requires revision 12024, each chord is in
  `DiagramWorkingSet` as well as `DiagramCollection`, and the beat's number is CDATA.
  A mandolin is written as a steel guitar with the mandolin icon and sound "Midi/Mandolin" (no GP
  file has shown its own name for one).
- **Never copy the owner's Guitar Pro 7 drum file** (`gpkit.rs` was read from it) **or its music
  into the repo**; it is copyrighted.
- **Voices:** a bar stores eight (`STORED_VOICES`), only 1 to 4 can be picked and edited (`VOICES`).
  Anything reading a bar's content goes through `STORED_VOICES`, anything offering a choice of
  voice through `VOICES`.
- **Bar repeat signs:** read a bar's notes with `Track::played_bar`, not the bar itself (playback,
  exports, and the Drum Kit view all need it; the kit went dead on repeat signs once).
- **Moving tracks:** the mixer and views follow each track by `TrackId` (`model.rs`; kept by
  clones, not saved; `Slot` in `state.rs`). **A copy of a track made by new code needs a new `id`.**
- **Casts:** `cast_possible_truncation` warns across the workspace. Narrow with `adua_model::num`
  (`num::fit::<u8>(n)` for integers, `num::whole::<usize>(x)` for floats, `num::single(x)` for
  `f64` to `f32`), not `as`. `missing_docs` warns too: everything public needs a doc comment, with
  `# Errors` and `# Panics` on functions; put `<Tags>` and `[brackets]` in backticks for `cargo doc`.
- **The sound callback allocates nothing** while a song plays
  (`crates/adua-audio/tests/no_allocation.rs`); past 512 sounding notes or 64 ringing strings it
  allocates again. The tuner's callback uses atomics (`Ring` in `tuner.rs`).
- **Errors:** readers and writers answer with `adua_formats::FormatError`; the AI code with
  `AskError`. Every save goes through `safefile::write`.
- **Limits** (`limits.rs`): 64 MB unpacked, 200,000 track-bars, 2,000,000 beats, 16 strings; a song
  too large for `.gpx` is refused (see the gap list).
- **Printing, exporting and opening a song run as one job at a time** (`src/app/jobs.rs`), and the
  window takes no clicks or keys meanwhile. The non-Windows print path was changed and never
  compiled.
- **Bar spacing** was tuned from Morning Walk (raise the `11.0` in `col_width` if a score looks
  cramped).
- **Playback colour** colours the score only; the neck and drum views keep their own orange.
- **`Pane::Drums`** is the Drum Staff view (saved layouts use the name); `Pane::Kit` is the Drum Kit.
- **Ollama:** "Keep model loaded" loads the model in the background with the same context size as
  questions (a different one makes Ollama load it twice), `keep_alive` 30 minutes.
- **Claude Code:** how Claude answers (`src/app/aicode.rs`, limits in `docs/ai-design.md`); the
  owner's own `claude` program and plan; Adua must not offer a Claude login, handle tokens or resell
  usage.
- **Network set lists** wait for **Allow** (`network_hosts` in preferences).

## Where to add things

- **A tour step** (`src/app/tour.rs`, nine steps): a `Target` if it needs one, a
  `self.tour.anchor(Target::X, rect)` call where the part is drawn (it does nothing while the tour
  is off), and an entry in `STEPS`. A part with no rectangle gets its card in the middle. The tour
  shows once (`Prefs::tour_seen` holds the version last shown); raise `VERSION` to show it again to
  everyone. Help > Take the Tour, the palette's `tour` and Preferences > General replay it. It opens
  the demo song when nothing is open.
- **The audit of 2026-11-30** (28 items, report https://claude.ai/artifact/BAfNpnskTMNjknh2fwu8XG)
  is finished but for what is listed under "Still open". The code is a workspace of four crates:
  `adua-model`, `adua-formats`, `adua-audio` and the app at the root (table in
  `docs/development.md`). `run_act` is one `match` over every command and is better left whole.
