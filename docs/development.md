# Developing Adua

## Supported systems

| System | State |
| --- | --- |
| Windows 10 and 11 | Built and used every day |
| macOS and Linux | The libraries it uses run there, but it hasn't been built or tried yet |

## Building and running

1. Install Rust from <https://rustup.rs> (accept the defaults). On Windows, the installer also offers the Microsoft C++ build tools it needs.
2. Download this repository (**Code → Download ZIP** on GitHub, then unzip it), or clone it with git.
3. Open a terminal in the folder and run:

   ```sh
   cargo run --release
   ```

   The first build downloads the libraries it uses and takes a few minutes; after that it starts straight away. The program itself ends up in `target/release/`.

To open a song directly: `cargo run --release -- "path/to/song.gp"`. There are samples in `samples/`.

## Building and testing

```sh
cargo build --release   # the program, in target/release/
cargo test --workspace  # the tests, including the xtask helper commands
cargo clippy --workspace --all-targets -- -D warnings  # the lints, with no warning allowed
```

GitHub runs both on every push and pull request (`.github/workflows/ci.yml`), with the Rust version that file names. To run that version's lint here, install it with `rustup toolchain install <version> --profile minimal --component clippy` and put `+<version>` after `cargo`.

The tests check, among other things, that songs survive a round trip through `.gp` and `.gp5` files, and that Adua reads and writes marks, track settings and other parts of a `.gp` file the way Guitar Pro 8 does (checked against files saved by Guitar Pro 8, in `tests/fixtures/`; its README lists each file and the test that reads it). The tests are silent: they open no sound device or microphone.

## How the code is organised

Adua is a workspace of four crates, each built only on the ones above it:

| Crate | What it holds | Depends on |
|---|---|---|
| `crates/adua-model` | The song (`model`), its stylesheet, sound changes, what a file format keeps of a song (`kept`), the channels a song plays on (`midimap`), chord names, and the helpers every part may rely on (`limits`, `safefile`). No windows, sound or files. | nothing of Adua's |
| `crates/adua-formats` | Reading and writing songs: Guitar Pro (`gpif`, `gpifwrite`, `gpimport`, `gp5write`, `gpx`), MusicXML, MIDI and text tab. `fileio::load_song` opens any of them. | `adua-model` |
| `crates/adua-audio` | The synthesizer, sound output, the tuner's microphone and MIDI devices. | `adua-model` |
| `adua` (the root, `src/`) | The app: windows (`app/`), drawing the score (`score`) and pages (`render`), chord charts, set lists, ear training and the rest of what a person sees. | all three |

The root's `main.rs` brings the other crates' modules in under the names the app's modules use
(`crate::model`, `crate::gpif` and so on). Two rules keep the crates apart: a crate never uses
what is above it, and a test never opens a device. For the second, `adua-audio` has a `testing`
feature that refuses every sound device, microphone and MIDI port; the root asks for it as a
development dependency, so its tests are silent.

What the model crate keeps for a file format (`kept`) is held without being understood: the
Guitar Pro code puts its own type in it and takes it out again. A test that needs two crates
goes in the higher one, or in the lower one with the other as a development dependency.

## Command-line options

A few options help with checking and converting:

| Option | What it does |
| --- | --- |
| `--convert <from> <to>` | Opens a song (or `demo`) and saves it in the format of `<to>`, e.g. `.gp` or `.gp5` |
| `--export <from> <to.pdf\|to.png> [dpi]` | Prints a song, chord chart, `demo` or `chart` (the sample chart) to a PDF or PNG |
| `--screenshot <file.png>` | Draws the app, saves a picture and exits |
| `--show <names>` | With `--screenshot`, opens panels and windows first, e.g. `chart` or `band,drums,single` (see `src/app.rs`) |
| `--gp-tests <folder>` | Writes the demo song as several `.gp` test files |
| `--gpx-tests <folder>` | Writes `.gpx` test files, made from the demo song and from a `.gpx` saved by Guitar Pro 8 |

On Windows, Adua is a windowed app, so a terminal doesn't wait for it: its messages appear after the prompt returns. To wait for a run and get its exit code, use `Start-Process -Wait` in PowerShell or `start /wait` in cmd.

The readme's pictures are in `docs/readme/`, made with `--screenshot`: `editing.png` (no `--show`), `drums.png` (`--show band,drums,single`), `chart.png` (`--show chart`), and `scales.png`, `arpeggios.png`, `chords.png` and `identify.png` (`--show` with the same name), cropped to the Chords & Scales window, and `circle.png` (`--show circle`), cropped to the Circle of Fifths window (as is the guide's `guide/progressions.png`, from `--show progressions`; `guide/keyfit.png` is the window cropped from `--show keyfit`; `guide/harmony.png`, the window from `--show harmony` with its Into set to the bass track); `numbers.png` (`--show numberchart`) and `stage.png` (`--show chart,stage`); `setlist.png` (`--show chart,setlist`) and `ear.png` (`--show ear`), cropped to their windows. The user guide builds these into the app, with its own in `docs/guide/` (the list is `GUIDE_PICTURES` in `src/app/tools.rs`): parts of `editing.png` (the palette, toolbar and tracks), `start-screen.png` (`--home`), and windows cropped from `--show bend`, `whammy`, `audionotes`, `chord,quiet`, `directions`, `section`, `tempo`, `addtrack,quiet`, `tuner`, `voicetool`, `specialpaste`, `batch`, `printpreview,quiet`, `fretboard,keyboard`, `palette-cmd`, `chartsuggest` and `ai`; `sounds.png` and `sound-changes.png` are cut from `--show track,soundchanges`.

## Checking Guitar Pro files against real ones

The readers and writers were first tested only on files Adua wrote itself, which hid faults (a
final byte every real `.gp5` leaves off). On 2026-12-14 they were checked against real files; what
that found is in `docs/roadmap.md`. To repeat it:

- **Where the files are:** shallow clones of `CoderLine/alphaTab` (`packages/alphatab/test-data`,
  folders `guitarpro3` to `guitarpro7`, one small file per feature in each version) and
  `Perlence/PyGuitarPro` (`tests`). **Don't copy them into the repository:** their licences are
  unclear, and `tests/fixtures` is for files the owner made. Keep them outside it.
- **A throwaway loader:** a small cargo project outside the repository that depends on
  `adua-formats` by path, calls `fileio::load_song` on each file and prints what it holds (bars,
  tracks, tempo and, for each beat, its notes and marks). Nothing from it is committed.
- **What to compare:** the same feature file across versions (`notes.gp3`, `.gp4`, `.gp5`, `.gpx`);
  alphaTab's own assertions for each file (`test/importer/Gp3Importer.test.ts` and its siblings, and
  `GpImporterTestHelper.ts`); and, for `.gp3` to `.gp5`, whether reading ends exactly at the end of
  the file, the strongest sign the layout is followed throughout.
- **A `.gp` opened and saved again:** load each file, save it, and compare what Adua holds before
  and after, then the XML inside (`Content/score.gpif`). A count of tags before and after is only a
  lead; look at each difference by eye. Opening the saved file in Guitar Pro is the real test.

## Releasing

The version is kept in one place, `Cargo.toml`, and is changed with `cargo xtask version set X.Y.Z`. `packaging/windows/package.ps1` builds the Windows installer and a portable zip. See [releasing.md](releasing.md).
