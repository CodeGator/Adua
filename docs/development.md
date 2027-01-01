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
cargo fmt --all --check  # the layout; `cargo fmt --all` fixes it
cargo test --workspace  # the tests, including the xtask helper commands
cargo clippy --workspace --all-targets -- -D warnings  # the lints, with no warning allowed
```

GitHub runs all of these on every push and pull request (`.github/workflows/ci.yml`), with the Rust version that file names. To run that version's lint here, install it with `rustup toolchain install <version> --profile minimal --component clippy --component rustfmt` and put `+<version>` after `cargo`.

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

## The markup layer

Ink drawn over the pages of a score (decided 2026-12-20: **never saved**, so it is not in the song,
not in any file and not in the music's undo or the "modified" mark).

- `src/markup.rs`: the model (`Markup`: strokes, the tool in hand, the pens' widths, undo and redo of
  its own), free of the app. A `Stroke` belongs to a page and its points are in the page's own
  units at normal size, so zoom and layout don't move it, and a changed score doesn't carry it
  along. `Markup::paint_page` paints one page's ink, on screen, in the print preview and in
  `render.rs` (`PrintSpec.ink`, which is the visible strokes: it prints while it shows).
- `src/app/markupui.rs`: the Markup ribbon tab, the pen pointer (the system's pointer is hidden and
  a nib is drawn, as egui has none), and markup mode.
- **Markup mode** is `App::marking()`: the markup shows and a tool is in hand (and a score is open).
  In it `score_pane` (`bottom.rs`) turns the mouse into drawing instead of selecting;
  `handle_markup_keys` (`keys.rs`) keeps the keyboard off the score (Esc, Ctrl+Z and Ctrl+Y, the
  file commands and play and pause still work); `markup_mode_ui` covers everything under the
  toolbar but the score and the Tracks panel with veils that take the clicks (one area for each
  piece, as one big area would take the clicks meant for the score), draws the border and the note
  with Done; `ribbon_ui` greys out the other tabs; the toolbar greys out the panel toggles. The veil is
  opaque, `pane_ui` draws nothing for a panel but the score and Tracks, and `popped_panels` skips
  the panels in windows of their own (windows of their own sat above the veil, dropped behind the
  main window when it was clicked, and could still edit); the Tracks panel is left as it is. A
  window of its own comes back where it was: `float.rs` returns its place each frame, `popped_panels`
  keeps it in `Layout::places` (saved in `layout.json`), and a place that is on no screen, or none,
  gives the cascaded default.
- `Document` (`document.rs`) carries each file's markup; `reset_after_load` clears it.

## The open document

`app/document.rs` holds everything that belongs to one open file: the song or chord chart, its path
and whether it has changes, the cursor, the undo history and the markup. `App::doc` is the file
showing; the other tabs' are kept in `App::open`, and switching tabs swaps one for the other, so a
new per-file field goes into `Document` and nothing else needs telling. The cursor, editing and undo
logic there needs no window and is tested on its own; add to it, not to `App`, what only concerns
the file.

## Adua's own file (the companion file)

Decided 2026-12-20, **not built yet**: this is the format the code will be written to. It holds what
a Guitar Pro file has no place for and what doesn't belong inside the score (lyric colours
and whatever comes later; the markup layer is never saved, see "The markup layer" above). Marks that are part of the music (`extras.rs`) stay as they are, inside
the `.gp` as a hidden note.

**Where it lives.** Beside the score, named by adding `.adua` to the score's whole file name:
`Morning Walk.gp` has `Morning Walk.gp.adua`. The score stays a normal Guitar Pro file that Guitar
Pro 8 opens, and nothing of this is written into it. A score moved or renamed without its companion
loses the extras; Adua says so when it can tell (see "Opening"), and never deletes a companion.

**When it is written.**
- Saving the score also writes the companion, **only if there is something in it**. With nothing to
  keep, no file is made, so people who never use these features see no change. If the last extra is
  cleared, an existing companion is rewritten empty, not deleted.
- A companion is written with `safefile::write`, like a score, and only when an extra changed or the
  score was saved. A score saved under another name takes its extras to the new name; the old
  companion stays.
- Saving as `.gp5`, exporting (MIDI, MusicXML, text, PDF) and printing never write or read it; saving
  as `.gp5` tells the person the extras are not kept in that file.

**The format.** UTF-8 JSON without a byte order mark, one object:

```json
{
  "format": "adua-companion",
  "version": 1,
  "score": {
    "name": "Morning Walk.gp",
    "shape": { "tracks": [32, 32] },
    "fingerprint": "9f2c...64 hex digits..."
  },
  "sections": {
    "lyric_colours": { }
  }
}
```

- `format` is always `adua-companion`; a file without it is refused as not a companion file.
- `version` is a whole number. A reader accepts its own version and older ones. A **newer** version
  is opened read-only for the parts it understands and **kept as it is** on save (see below), with a
  message that a newer Adua wrote it.
- `score.name` is the score's file name when the companion was last written, for the message when
  the two have drifted apart. It is never used to find the score.
- `score.shape` is the number of bars of each track, in track order.
- `score.fingerprint` is the SHA-256 (lower-case hex) of a canonical text of the score's music:
  each track's tuning and capo, each bar's time signature and key, each beat's start, duration and
  rest or its notes' strings and frets. Names, colours, mix settings, text and everything else are
  left out, so changing a track's name, or saving again in Guitar Pro, doesn't change it. The text
  is built by one function in `adua-formats`, which the tests pin.
- `sections` holds one object per kind of extra, by name. A section's own layout is described where
  that feature is (lyric colours); each carries its own `version`, so one can change without
  the file's version moving.
- **Unknown parts are kept.** A section a reader doesn't know, and every part of a newer version,
  is held as it was read and written back unchanged. An older Adua never drops what a newer one
  wrote.

**Where an extra points.** Always by track, bar, voice and beat (counting from 0, as `extras.rs`
does), with a string where a note is meant, and never by a position on screen. Lyric colour also
holds the syllable's text, to check it is still the same one.

**Opening.** After the score is open, Adua looks for `<score file name>.adua` beside it:
- no file: nothing happens;
- the file is not JSON, or isn't a companion file: the score opens as usual, and Adua says the
  companion could not be read and leaves it alone (a later save does not overwrite it unless the
  person agrees);
- the fingerprint matches: every extra is placed exactly;
- the fingerprint differs but the shape matches (the score was edited elsewhere, not restructured):
  extras are placed by track, bar and beat, and Adua says the score changed since the extras were
  made, so they are worth checking. Anything that no longer lands on a beat or note is **not
  dropped**: it is kept in the companion and listed to the person;
- the shape differs (tracks or bars added, removed or moved): no extra is placed, none is changed,
  and Adua says the extras belong to a different version of the score. The companion stays as it
  is until the person clears it or saves the extras again on purpose.

**Code.** In `crates/adua-formats`, a module `companion` (reading, writing, the fingerprint, the
kept unknown parts); it needs `sha2`, now used only by the root's update check. The model holds the
extras themselves in `adua-model` when a feature needs them (a feature's own undo, for
example), and `companion` only turns them into JSON and back. Tests: a round trip; a file with an
unknown section and a newer version, unchanged by a save; each Opening case above; the fingerprint
is unchanged by a track rename and changes with a note; no file is written when there is nothing to
keep.

## Command-line options

A few options help with checking and converting:

| Option | What it does |
| --- | --- |
| `--convert <from> <to>` | Opens a song (or `demo`) and saves it in the format of `<to>`, e.g. `.gp` or `.gp5` |
| `--export <from> <to.pdf\|to.png> [dpi]` | Prints a song, chord chart, `demo` or `chart` (the sample chart) to a PDF or PNG |
| `--screenshot <file.png>` | Draws the app, saves a picture and exits |
| `--width <pixels>`, `--height <pixels>` | With `--screenshot`, the window's size (900 by 600 at least): narrower to see how the ribbon folds its groups, taller to fit a whole panel |
| `--show <names>` | With `--screenshot`, opens panels and windows first, e.g. `chart` or `band,drums,single` (see `src/app.rs`) |
| `--mcp` | Runs as an MCP server on standard input and output (see below) |
| `--gp-tests <folder>` | Writes the demo song as several `.gp` test files |
| `--gpx-tests <folder>` | Writes `.gpx` test files, made from the demo song and from a `.gpx` saved by Guitar Pro 8 |

On Windows, Adua is a windowed app, so a terminal doesn't wait for it: its messages appear after the prompt returns. To wait for a run and get its exit code, use `Start-Process -Wait` in PowerShell or `start /wait` in cmd.

### The MCP server

`adua --mcp` (`src/mcp.rs`; the reading tools in `src/mcp/score.rs`, the writing ones in
`src/mcp/write.rs` and, for chord charts, `src/mcp/chart.rs`, how a note and its marks are written in `src/mcp/notes.rs`) lets the person's own AI app read scores and charts and save changed copies. It opens no window and writes only protocol messages to standard output, which is why
`main` branches off to it before anything else. The messages are few, so they are handled with
`serde_json` rather than an SDK, which would bring an async runtime. Both forms of the protocol are
spoken: 2026-07-28 (no handshake; each request says its version) and the older `initialize` one.

- The switches are `mcp_on` (reading) and `mcp_write` (changed copies, only with reading) in
  `preferences.json`, off by default, read at each tool call. The server never writes the
  preferences.
- A writing tool changes the song in memory, refuses anything not right as music, saves to a new
  `(edited).gp` name beside the source (never over a file), reads that back and removes it if the
  changed tracks differ. A new tool keeps to this: narrow, checked, nothing half done.
- `write_chart` makes or changes a chart by section name and refuses a chord that doesn't read as
  one; `transpose` moves a chart too. A new chart is the one thing saved that isn't a copy, and only
  under a name no file has.
- The open score or chart (`path: "open"`, `mcp_open`): the server leaves a request in `link/` under the
  settings folder and the window that had the keyboard last answers (`src/mcp/link.rs`,
  `src/app/mcplink.rs`). The window runs the same tool code on its own song, so nothing of the song
  crosses over and what Adua keeps from a Guitar Pro file stays. A change is tried on a copy, shown
  with Apply and Cancel, and made again on the song as it then is: refused if the music has changed,
  though mixer and view settings may. The server waits 50 s for the answer, since AI apps give up
  after about a minute, then says it is still being asked.
- `read_bars` writes a note with the words the writing tools take (`notes.rs` has the one list).
  A note left where it was keeps what no word says, such as its grace note; a rewritten bar keeps
  chord names, lyrics and text at the same time in the bar.
- A transposed note is placed with `place_near` (`adua-model`), as the window's Transpose does; the
  server refuses where the window drops a note, and moves chord names, which the window doesn't.
- Network and device paths are refused before the file is touched, as opening one signs in to that
  computer.
- A running server holds `adua.exe`, and the updater would count it as another open Adua. "Update
  now" writes `mcp-stop` in the settings folder, and every server ends when that file changes. A
  manual install needs the AI app closed.
- It never calls an AI provider: the model is the caller's.

To try it without touching your own settings, point `APPDATA` at a folder holding
`CodeGator/Adua/preferences.json` with `{"mcp_on": true, "mcp_write": true}`, and send it one JSON
message a line.

### Retaking the pictures

Pictures are made with `--screenshot <file.png>`, adding `--show <names>` to open panels or windows
first; most are then cropped to the window. The README's are in `docs/readme/`. The user guide builds
its own in (`docs/guide/`; the list is `GUIDE_PICTURES` in `src/app/tools.rs`).

| Picture | Made with |
|---|---|
| `readme/editing.png` | `--show ribbonnote` |
| `readme/drums.png` | `--show band,drums,single,ribbonnote` |
| `readme/falling.png` | `--show band,falling=1` |
| `readme/kit.png` | `--show band,kit,ribbonsound` |
| `readme/chart.png` | `--show chart,ribbonsection` |
| `readme/scales.png`, `arpeggios.png`, `chords.png`, `identify.png`; `guide/caged.png`, `guide/caged-banjo.png` | `--show` with the same name (`caged`, `cagedbanjo`; `cagedmandolin`, `banjochords` and `caged2` for DADGAD show the others), `--height 1000`, cropped to the Chords & Scales window (960 by 625 at 240,189) |
| `readme/circle.png` | `--show circle`, cropped to the Circle of Fifths window |
| `readme/numbers.png`, `stage.png` | `--show numberchart,ribbonview`; `--show chart,stage` |
| `readme/setlist.png`, `ear.png` | `--show chart,setlist`; `--show ear`; cropped to their windows |
| `guide/progressions.png` | `--show progressions`, cropped to the Circle of Fifths window |
| `guide/keyfit.png` | `--show keyfit`, cropped to the window |
| `guide/harmony.png` | `--show harmony` with its Into set to the bass track, cropped |
| `guide/start-screen.png` | `--home` |
| `guide/sounds.png`, `sound-changes.png` | cut from `--show track,soundchanges` |
| `guide/transport.png`, `mixer.png` | the toolbar and the tracks, cut from `readme/editing.png` (1110 by 52 at 0,124; 765 by 147 at 0,726) |
| `guide/palette.png` | the palette, 231 by 610 at 0,203, cut from a taller picture: `--show ribbonnote --height 1000` |
| other guide windows | cropped from `--show` `bend`, `whammy`, `audionotes`, `chord,quiet`, `directions`, `section`, `tempo`, `addtrack,quiet`, `tuner`, `voicetool`, `specialpaste`, `batch`, `printpreview,quiet`, `fretboard,keyboard`, `palette-cmd`, `chartsuggest`, `ai` |

## Notes on Guitar Pro 8's effects

`./tools/capture-gp8-pedals.ps1 -Song <scratch .gp>` takes a picture of each of Guitar Pro 8's
effect pedals, notes its id and starting numbers, and finds which saved number each knob, slider and
switch is. The results go in `shots\gp8-effects\` (git-ignored); read `pedals.md` there. It drives
Guitar Pro's window for about a quarter of an hour, so leave the computer alone while it runs; what
to set up first: `Get-Help ./tools/capture-gp8-pedals.ps1`. It learns only from Guitar Pro's screen
and saved song, never its program files. The effect menu and the names the screen doesn't give away
are written into the script, as of Guitar Pro 8.1.5: check both after a Guitar Pro update.

## Releasing

### The version

There is one version: `version` under `[package]` in the root `Cargo.toml`. The app, the exe's
version information, the installer and the release tag all come from it.

    cargo xtask version              # print it
    cargo xtask version set 0.16.0   # change Cargo.toml and Cargo.lock

It is `MAJOR.MINOR.PATCH`, optionally with a pre-release part such as `-rc.1`, without a `v`.
Major and minor can be at most 255, patch at most 65535. Raise it before releasing anything
new: a published release is never changed.

The installer only knows the numbers, so `0.16.0-rc.1`, `-rc.2` and `0.16.0` can each replace
one another, but nothing older can be installed over a newer version.

### Cutting a release

The steps, in order, are in `CLAUDE.md` ("Release to GitHub"). In short: the version branch goes
into `main` by a pull request, `main` is pushed to the `release` branch, and after some minutes the
**Release** workflow has made a draft release, `Adua vX.Y.Z`, with the MSI, the portable zip and
`SHA256SUMS.txt`. Trying the MSI (and updating over the previous version) is worth doing before
publishing. Publishing creates the tag `vX.Y.Z` on the commit you pushed. A version with a
pre-release part is marked as a pre-release.

**Signing.** The updater installs a release only if `SHA256SUMS.txt` carries a valid minisign
signature (`SHA256SUMS.txt.minisig`) from the key in `src/update-key.pub`. The private key,
`%USERPROFILE%\.minisign\adua.key`, is the owner's, protected by their passphrase; it is never
committed or put in CI, since anyone who can edit the workflow could read it there. After the
workflow has made the draft, the owner runs `./tools/sign-release.ps1` (minisign and `gh` needed;
winget's minisign isn't put on PATH, so add its folder for the session). It downloads the draft,
checks each file against the sums, signs, verifies against the key in the repo and uploads the
`.minisig`. It refuses a release already published. Without the `.minisig` among the assets an
installed copy only offers "Open the download page". A lost key cannot be replaced for installed
copies. First time: `./tools/sign-release.ps1 -Init` makes the pair and writes the public key
into `src/update-key.pub` (a placeholder holding `REPLACE_ME` until then, which the workflow
refuses on the `release` branch); commit it and back the secret key up. The signature is about
10 KB (SLH-DSA), hence the 32 KiB limit in `updater.rs`. Copies older than the first signed
release have no check; the chain is proven only by updating from a signed release to the next.

**Run as checked.** The installer waits in the temporary folder while Adua closes, so the helper is
given its sum, checks it again and holds the file against writing, renaming and removal until
`msiexec` has ended (`hold` in `updater.rs`; `msiexec` opening a file held so was tried with
`msiexec /a`, 2026-12-31). The helper is a copy of the running version, so this works from the first
update made by a version that has it.

Pushing to `release` again before publishing updates the same draft: it replaces the files,
removes the signature (it would no longer match),
moves it to the new commit and generates the notes again (so edit them last). If that version is
already published, or its tag is on another commit, the run fails: raise the version.

The app's update check reads the latest published release and expects a tag like `vX.Y.Z`.
GitHub never counts a draft or a pre-release as the latest.

From 0.24.0 an installed copy updates itself (`src/updater.rs`). It needs the release to hold
`adua-X.Y.Z-windows-x64.msi`, `SHA256SUMS.txt` naming it and its signature `SHA256SUMS.txt.minisig`, as `package.ps1` makes them: renaming
either leaves only "Open the download page". To try it, install a build given a version lower than
the latest release and click **Update now**.

### Test runs

In GitHub, **Actions > Release > Run workflow** builds any branch and keeps the MSI and zip as
the run's artifacts. The optional version replaces the one in `Cargo.toml` for that run only.
Only a run on the `release` branch drafts a release (also when started by hand, with whatever
version was entered).

Only runs on the `release` branch use the GitHub environment `release`, which admits no other
branch. Test runs from other branches don't get its secrets, so what they build is unsigned.

### Building locally

You need Windows, stable Rust (MSVC), the Windows SDK, the .NET SDK, and WiX 5.0.2:

    dotnet tool install --global wix --version 5.0.2
    .\packaging\windows\package.ps1              # -SkipBuild packages the exe already built

The script adds WiX's UI extension if it is missing, and writes the MSI, the portable zip and
`SHA256SUMS.txt` to `dist\release\` (leaving other versions' files there). It is written for
Windows PowerShell and PowerShell 7, and honours `CARGO_TARGET_DIR`.

`wix msi validate <file.msi> -sice ICE57 -sice ICE61 -sice ICE69` checks the MSI. The three
rules left out object to things done on purpose: one package for both scopes (57), a version
replacing itself (61), and registry entries and the shortcut pointing at the exe from another
component (69).

### Signing

Without configuration the exe and MSI stay unsigned (the run shows a warning). To sign, set all
the variables of **one** of these groups: as secrets of the GitHub environment `release`, or as
environment variables locally. Part of a group, or both groups, is an error.

| Variable | A certificate file |
| --- | --- |
| `ADUA_SIGN_PFX_BASE64` | the `.pfx`, base64: `[Convert]::ToBase64String([IO.File]::ReadAllBytes('C:\path\cert.pfx'))` |
| `ADUA_SIGN_PFX_PASSWORD` | its password (not empty, no `"`) |

| Variable | Azure Artifact Signing (formerly Trusted Signing) |
| --- | --- |
| `ADUA_SIGN_AZURE_TENANT_ID` | the Azure tenant |
| `ADUA_SIGN_AZURE_CLIENT_ID` | the app registration, which needs the role *Artifact Signing Certificate Profile Signer* |
| `ADUA_SIGN_AZURE_CLIENT_SECRET` | its client secret |
| `ADUA_SIGN_AZURE_ENDPOINT` | the account's regional endpoint, such as `https://weu.codesigning.azure.net` |
| `ADUA_SIGN_AZURE_ACCOUNT` | the signing account's name |
| `ADUA_SIGN_AZURE_PROFILE` | the certificate profile's name |

Azure signing downloads Microsoft's signtool plug-in (`Microsoft.ArtifactSigning.Client` from
nuget.org; version and SHA-256 are at the top of `packaging\windows\sign.ps1`). It needs an x64
`signtool.exe` from SDK 10.0.22621 or later and the .NET 10 runtime or later.

`packaging\windows\sign.ps1 <files>` can also be run on its own. It uses the `signtool.exe` on
the PATH, else the newest in the Windows SDK, and verifies what it signed. The README says the
installer isn't signed: change that once it is.

### What the installer does

- The person chooses **Only for me** (the default; no administrator;
  `%LOCALAPPDATA%\Programs\CodeGator\Adua\`) or **Everyone on this computer** (elevated;
  `Program Files\CodeGator\Adua\`), and can change the folder. The wizard first shows the licence, which must be accepted.
- Silently, `msiexec /i adua-<version>-windows-x64.msi /qn` installs for the current user.
  Add `ALLUSERS=1`, from an elevated prompt, to install for everyone.
- An update replaces the older version, reuses its folder and preselects its scope. A silent
  update of a copy installed for everyone needs `ALLUSERS=1`, or it is refused.
- A second copy in the other scope is refused. Repair and uninstall are never blocked.
- It installs `adua.exe`, `LICENSE` and a Start menu shortcut. `.gcx` charts open in Adua;
  Guitar Pro and MIDI files only list it under *Open with*. `adua` works in Win+R.
- Uninstalling leaves the settings in `%APPDATA%\CodeGator\Adua`.

Never change the UpgradeCode or the exe's component GUID in `adua.wxs`.

Up to 0.19.0, installing **Only for me** through the wizard ran elevated, so the files belonged
to SYSTEM, and the next update could fail with *Error writing file* (log: error 1310, system
error 1307). The comments in `adua.wxs` say what prevents it. A silent test (`/qn`) doesn't
show this: after changing the installer, click through it, update over an older version, and
check that the installed files belong to the user.

### Icons

`assets/app-icon/icon.svg` is the icon: an orange eighth note on a dark tile (not a guitar,
because the app isn't only about guitars). `cargo xtask icons` renders it to the PNGs and
`adua.ico`; commit them. Help > About shows the CodeGator logo, `codegator-256.png`, instead.

### The old name

Up to 0.14.0 the app was called GuitarCraft. These must stay:

- The Claude API key is moved in Windows Credential Manager when first read (`src/app/ai.rs`).
- `.gp` files saved then are still read for their hidden notes (`crates/adua-formats/src/extras.rs`,
  `crates/adua-formats/src/gpifwrite.rs`), and `.gcx` charts open as before.
- The installer upgrades a GuitarCraft copy in either scope (counting it when choosing and
  refusing scopes), but installs into Adua's own folder, not the old one.
- Update checks from old copies reach this repository through GitHub's redirect, so **never
  create another repository called `CodeGator/GuitarCraft`**.

### Not done yet

x86 and ARM64 Windows builds, macOS and Linux packages, and an automated check of the built
MSI's scope rules.
