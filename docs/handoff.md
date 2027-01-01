# Handoff

Where the project stands, what is open about its state, rules and decisions to keep, and traps.
What was built and released is in git history, the GitHub releases and the user guide. **Features
and future work are in one list, `docs/roadmap.md`** (adopted 2026-12-14); the AI rules
are under "Decisions to keep". **Keep this file short:** replace lines rather than adding
sections; no history, test steps or quotes, as git has those. The earlier, longer handoffs are in
git history if a detail is missed.

## Where things stand

- **Released:** v0.41.0, 2027-01-01 (https://github.com/CodeGator/Adua/releases/tag/v0.41.0): the
  MCP server works on the score or chart open in Adua, rewrites bars, writes drum tracks and note
  marks, and reads and writes chord charts. v0.40.0 brought the MCP server (`adua --mcp`) and
  Preferences as a list of pages; v0.39.0 fixes from an architecture and security audit.
  Settings are in `%APPDATA%\CodeGator\Adua`; nothing is copied from `%APPDATA%\Adua` or
  `%APPDATA%\GuitarCraft` (the owner chose this: they are the only user). Releases 0.16.0 and later
  are published; 0.1.0 to 0.15.0 are unpublished drafts (tags kept). MSI and portable zip, not
  Authenticode-signed; the downloads were not installed by hand (checksums checked).
- **Audit:** the report is in `shots/audit.md` (git-ignored). Still open: a warning when Ollama is on
  another computer without encryption, ignoring relative folders when looking for the AI programs, an
  update download that can outlive Adua, wiping the API key from memory, and a test that reads
  damaged `ptb`, `tef` and `txt` files.
- **Not tried:** a real update through the installer re-check (an installed 0.40.0 updating to 0.41.0 would try it);
  the Built-in / MIDI switch by ear, in Adua or Guitar Pro 8; a MIDI track with a real
  device; steel, nylon and bass with no pedals in Guitar Pro 8; the longer `.gp5` warning on screen;
  the violin view's clicks and line settings by hand (by me), and its fingering against a published
  edition; a file Adua saved with the G-EQ or compressor in Guitar Pro 8; the installer's licence
  page and the settings folder in an installed copy; the per-view Design layout and the other
  instruments' diagrams in Guitar Pro 8. The companion-file format for lyric colour is written in
  `docs/development.md` but not built. A `.gp` file Guitar Pro has saved with the first track hidden
  stays so until its eye is clicked.
- **Preferences** is a list of pages in groups (Program, Sound, AI, Keys); `prefs::Page` names
  them, and `--show prefs4` opens the fifth.
- **The MCP server** reads scores and chord charts, saves changed copies, and works on the score
  open in Adua (each change waits for Apply; the owner tried one in the real window). In 0.41.0: the open score, rewriting bars, drum
  tracks, note marks, and reading and writing chord charts (writing charts is not yet tried with an AI app or in the real window; the owner checked drums and rewritten bass bars
  in Guitar Pro 8). Before that it was tried with Claude Code from a
  development build (the owner tried reading, and checked all three changes in Guitar Pro 8). Not
  tried: from an installed copy, Claude Desktop, and "Update now" while an AI app has it running. The
  owner's Claude Code has the development build registered for all folders; a session using it holds
  `adua.exe` and blocks a rebuild.
- **Working branch:** `0.42.0`, made from `main` after 0.41.0; version bumped to 0.42.0.
  **Branches on GitHub:** `main`, `release`, `0.42.0`.
- **Guitar Pro 8's pedals and presets, as our notes:** which saved number is which control, from
  `tools/capture-gp8-pedals.ps1`. The probe songs for its audio exports were made by scripts in
  `target/` (git-ignored); the export itself is by hand (its window resists automation): WAV,
  normalization off.
- **Never read Guitar Pro's program files** (owner's rule, 2026-12-30): no names, labels or anything
  else from its `.exe` or `.dll`s. Learn from its screen, the files it saves, its audio exports and
  its public guide.
- **Rust here matches CI's** (1.100.1 as default, as `ci.yml`): the older default let through lints
  CI refused. When raising CI's version, change the default with it (`rustup default X`).
  `release.yml` still builds with the newest stable.
- **Format:** run `cargo fmt --all` before committing; CI refuses unformatted code.
- **Tests:** `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`
  were clean at the last release. Some tests are `#[ignore]`d live tests needing a model, a key or a
  Claude Code sign-in. `cargo test` takes one name filter.
- **The installer:** `Scope="perUserOrMachine"`; the wizard runs the search for older versions
  itself; see "What the installer does" in `docs/development.md`. An "Everyone on this computer"
  install was never run (it needs an administrator). Three SYSTEM-owned `*.rbf` files are left in the
  owner's install folder from old failed updates. A write-up of the problem for the owner's other
  repositories: https://claude.ai/artifact/Pzdxd4tQevGEGFYvXgpoSK
- **Signed updates** (first used by v0.34.0, signed 2026-12-24): the updater installs only if
  `SHA256SUMS.txt` has a minisign signature from the key in `src/update-key.pub` (made 2026-12-24,
  public key id B5B454C43A4B108B; the secret key is `~/.minisign/adua.key`, the owner's passphrase,
  which I never ask for or type). Each release needs the signing stop in `CLAUDE.md` step 7. Not
  tried end to end: only updating from a signed release to the next proves it.
- **Updating from inside Adua** (`src/updater.rs`, Help > Check for Updates > Update now): works
  for an installer copy; portable and development copies keep "Open the download page". Not tried:
  an everyone-on-this-computer install, and the restart message and reopened files (they show from
  the first update after 0.24.0).

## Still open or untried

- **Not reported on by the owner:** the Sound Changes screens, the Progressions view in the Circle of Fifths, MIDI page turning (no real device
  and the owner has none; Bluetooth MIDI may not show on Windows; a device plugged in after Adua
  starts has to be chosen again), the app icon beside the name on the start screen, and Help >
  Help Center being gone (F1 is under "Interface and help" in the roadmap).
- **Re-finger (0.36.0)** was tried by the owner on Bach's Preludio (BWV 1006) on mandolin and looked right; no player of any instrument has judged it.
- **Never tried with hardware:** a MIDI keyboard (note entry; real-time recording isn't built), the
  tuner (the owner's microphone isn't working), Key & Capo's singing. **Don't ask the owner to test
  anything with the microphone until they say it works.**
- **The tour** (below): tried in 0.34.0 with a floated palette (it stays where it was left; the
  start-screen step hides floating windows, which reopen at their saved place), with a customised
  layout, with a chord chart open (the chart gets in the way, as it has no ribbon, palette or Tracks
  for the tour to point at; left as it is because it is rare and the tour can be skipped; the cheap
  fix, if wanted: Take the Tour switches to the score first) and with the Preferences switch
  flipped by hand. Nothing about the tour is left untried.
- **Claude with an API key** was never asked a question (needs prepaid credits the owner won't
  buy). Don't spend time there.
- **Guitar Pro file gaps** (older formats, and a `.gp` opened and saved again), the checks still to
  do, and what isn't compared with Guitar Pro 8: all in `docs/roadmap.md`; what each Guitar Pro 8
  check showed is in `docs/gp-checks.md`. How to repeat them is in `docs/gp-checks.md`.
- **Settings reset?** If settings ever look reset, see "Traps" (the 2026-11-23 incident) first.

## Decisions to keep (the owner's)

- **Features still to build** are in one list, `docs/roadmap.md`, which also holds what is shelved
  (ask first) and what was put aside (don't raise again). Open items here are about the state of
  things, not features. A feature is added to the roadmap, not to another list.
- **Claude Code terms:** the owner is satisfied the integration complies with the terms, usage
  policies and applicable laws. **Don't recheck or raise it before releases** unless Adua's use of
  Claude changes.
- **The AI rule (2026-11-27):** the AI Assistant panel only answers. Anything AI changes is a
  button for one task, with a preview and one undo step. No free-text editing; try a new AI feature
  on real examples before building it. **Keep the panel simple:** nothing shown about the provider
  or model, no checkboxes; the program decides what goes with a question; settings live in
  Preferences > AI. Provider is the first one switched on (Ollama, Claude Code, Claude with a
  key). The owner's settings: Claude Code on, Ollama off. What is sent with a question is in
  `ai_send`/`ai_context` (`aipanel.rs`); the README, the guide, Preferences > AI and the privacy
  policy must say what the AI sends.
- **More AI rules:** nothing of the person's is sent until they ask (one exception: Ollama's
  background model load, which names the model and context size and nothing else; Preferences > Ollama >
  Keep model loaded turns it off). Send the least: the selection or the cursor's bar range, never
  file names, paths or personal details. An online provider needs some personal information
  regardless: the key or sign-in says who is asking, and Claude Code also adds the account's email
  address, the operating system, the date and the folder it runs in (the top folder of the system
  drive); that is accepted when the person switches the provider on. Answers are checked before use
  (parsed, then validated against the model; what fails is dropped and reported, never half-applied).
  A feature must be useful with a 4 to 8 billion parameter local model and work without AI. Every
  request can be stopped and has a time limit; failures are said plainly.
- **No numbered-notation check files are kept in the repository** (make one with
  `--convert demo:numbers <path>`). **Give the owner GP8 steps one at a time**; they aren't
  familiar with its numbered-notation feature.
- **The app is Adua** (renamed from GuitarCraft 2026-11-29). The local folder is still under
  `GuitarCraft`, and old notes in git say GuitarCraft. Help > About keeps the CodeGator crocodile
  and no "Free software" line or "All rights reserved" (its License tab still gives the GPL).
  The carry-over for existing users is under "The old name" in `docs/development.md`.
- **Don't copy storytold's build, packaging or release files.** The owner didn't want copies (the
  `release.yml` came from a repository with no license file found); ours were written fresh from
  requirements. The signing variables are `ADUA_SIGN_*` (none set). The GitHub environment `release`
  admits only the `release` branch, so the workflow asks for it only there.
- **Contributors tab** (Help > About, `CONTRIBUTORS.md` built in and parsed in `about.rs`): credits
  the owner and Craft Anything. **No AI models in the list** (the owner had them taken out,
  2026-12-29; commits keep their `Co-Authored-By` lines). Add a person only with their agreement.
- **The name's colour:** "Adua" is the logo's orange (`LOGO_ORANGE` in `panels.rs`); use the
  constant wherever the name is drawn in colour.

## How we work here

- **Never commit or push to `main`.** Work on the version branch.
- **Don't commit or push unless asked**; the owner says "commit that" or "push to github".
- **"Release to GitHub"** (also "commit and release to github"): the whole checklist in
  `CLAUDE.md`, in order, without stopping to ask in between. Never push to `main` directly; the
  release is published, not left as a draft.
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
- **Don't edit files in `%APPDATA%\CodeGator\Adua` by hand** without the owner's say-so; tell them what to
  change instead.
- **The app locks its own exe on Windows** while open: `cargo build --release` fails with "Access
  is denied". A copy you started: stop it by its process id, rebuild, start it again, without
  asking. One the owner is working in: ask them to quit it (it may have unsaved work). Never build
  a second copy into another target directory to get round it. To check a change, take a picture
  with `--screenshot`; `--show ai`, `--show fretboard,keyboard` and others open panels (`--show tour`, `tourN`, `ear`,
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
- **Claude Code:** how Claude answers (`src/app/aicode.rs`); the
  owner's own `claude` program and plan; Adua must not offer a Claude login, handle tokens or resell
  usage.
- **MIDI** (`crates/adua-audio/src/midi.rs`, built on `midir`): the audio callback never sends to a
  port, which can block; it drops messages into a bounded channel (`try_send`) and a MIDI thread
  sends them. Input is drained on the UI thread each frame; the callback never touches the song.
  Notes within 60 ms form one chord beat. The built-in sound is off by default while an output is open.
- **Network set lists** wait for **Allow** (`network_hosts` in preferences).

## Where to add things

- **The ribbon** (`src/app/ribbon.rs`: tabs, the `Groups` that fold when the window is narrow, the
  File backstage; `ribbontabs.rs`: the score's groups; `ribbonchart.rs`: the chord chart's tabs and
  File page): a tab is a `Tab` and a `*_groups` function of `g.group(..)` calls of `big`, `big_lit`
  (lit while on) and `big_menu` buttons. The old menus are gone but for the score's right-click menu
  (`bar_menu`, `note_menu`, `effects_menu`). Pictures use `--show ribbonnote` and the like.
- **A tour step** (`src/app/tour.rs`, ten steps): a `Target` if it needs one, a
  `self.tour.anchor(Target::X, rect)` call where the part is drawn (it does nothing while the tour
  is off), and an entry in `STEPS`. A part with no rectangle gets its card in the middle. The tour
  shows once (`Prefs::tour_seen` holds the version last shown); raise `VERSION` to show it again to
  everyone. Help > Take the Tour, the palette's `tour` and Preferences > General replay it. It opens
  the demo song when nothing is open.
- **The audit of 2026-11-30** (28 items, report https://claude.ai/artifact/BAfNpnskTMNjknh2fwu8XG)
  is finished but for what is listed under "Still open". The code is a workspace of four crates:
  `adua-model`, `adua-formats`, `adua-audio` and the app at the root (table in
  `docs/development.md`). `run_act` is one `match` over every command and is better left whole.
