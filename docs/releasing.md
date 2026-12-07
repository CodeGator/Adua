# Releasing Adua

## The version

There is one version: `version` under `[package]` in the root `Cargo.toml`. The app, the exe's
version information, the installer and the release tag all come from it.

    cargo xtask version              # print it
    cargo xtask version set 0.16.0   # change Cargo.toml and Cargo.lock

It is `MAJOR.MINOR.PATCH`, optionally with a pre-release part such as `-rc.1`, without a `v`.
Major and minor can be at most 255, patch at most 65535. Raise it before releasing anything
new: a published release is never changed.

The installer only knows the numbers, so `0.16.0-rc.1`, `-rc.2` and `0.16.0` can each replace
one another, but nothing older can be installed over a newer version.

## Cutting a release

1. Set the version on a branch and merge it into `main`.
2. Push `main` to the `release` branch: `git push origin main:release`
3. After some minutes the **Release** workflow has made a draft release, `Adua vX.Y.Z`, with
   the MSI, the portable zip and `SHA256SUMS.txt`.
4. Download the MSI from the draft, install it and try it. Check updating over the previous
   version, too.
5. Edit the notes if you like, then publish. Publishing creates the tag `vX.Y.Z` on the commit
   you pushed. A version with a pre-release part is marked as a pre-release.

Pushing to `release` again before publishing updates the same draft: it replaces the files,
moves it to the new commit and generates the notes again (so edit them last). If that version is
already published, or its tag is on another commit, the run fails: raise the version.

The app's update check reads the latest published release and expects a tag like `vX.Y.Z`.
GitHub never counts a draft or a pre-release as the latest.

From 0.24.0 an installed copy updates itself (`src/updater.rs`). It needs the release to hold
`adua-X.Y.Z-windows-x64.msi` and `SHA256SUMS.txt` naming it, as `package.ps1` makes them: renaming
either leaves only "Open the download page". To try it, install a build given a version lower than
the latest release and click **Update now**.

## Test runs

In GitHub, **Actions > Release > Run workflow** builds any branch and keeps the MSI and zip as
the run's artifacts. The optional version replaces the one in `Cargo.toml` for that run only.
Only a run on the `release` branch drafts a release (also when started by hand, with whatever
version was entered).

Only runs on the `release` branch use the GitHub environment `release`, which admits no other
branch. Test runs from other branches don't get its secrets, so what they build is unsigned.

## Building locally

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

## Signing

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

## What the installer does

- The person chooses **Only for me** (the default; no administrator;
  `%LOCALAPPDATA%\Programs\CodeGator\Adua\`) or **Everyone on this computer** (elevated;
  `Program Files\CodeGator\Adua\`), and can change the folder. There is no licence page.
- Silently, `msiexec /i adua-<version>-windows-x64.msi /qn` installs for the current user.
  Add `ALLUSERS=1`, from an elevated prompt, to install for everyone.
- An update replaces the older version, reuses its folder and preselects its scope. A silent
  update of a copy installed for everyone needs `ALLUSERS=1`, or it is refused.
- A second copy in the other scope is refused. Repair and uninstall are never blocked.
- It installs `adua.exe`, `LICENSE` and a Start menu shortcut. `.gcx` charts open in Adua;
  Guitar Pro and MIDI files only list it under *Open with*. `adua` works in Win+R.
- Uninstalling leaves the settings in `%APPDATA%\Adua`.

Never change the UpgradeCode or the exe's component GUID in `adua.wxs`.

Up to 0.19.0, installing **Only for me** through the wizard ran elevated, so the files belonged
to SYSTEM, and the next update could fail with *Error writing file* (log: error 1310, system
error 1307). The comments in `adua.wxs` say what prevents it. A silent test (`/qn`) doesn't
show this: after changing the installer, click through it, update over an older version, and
check that the installed files belong to the user.

## Icons

`assets/app-icon/icon.svg` is the icon: an orange eighth note on a dark tile (not a guitar,
because the app isn't only about guitars). `cargo xtask icons` renders it to the PNGs and
`adua.ico`; commit them. Help > About shows the CodeGator logo, `codegator-256.png`, instead.

## The old name

Up to 0.14.0 the app was called GuitarCraft. These must stay:

- Settings are copied once from `%APPDATA%\GuitarCraft`, leaving the old folder
  (`bring_old_settings` in `src/app/home.rs`).
- The Claude API key is moved in Windows Credential Manager when first read (`src/app/ai.rs`).
- `.gp` files saved then are still read for their hidden notes (`crates/adua-formats/src/extras.rs`,
  `crates/adua-formats/src/gpifwrite.rs`), and `.gcx` charts open as before.
- The installer upgrades a GuitarCraft copy in either scope (counting it when choosing and
  refusing scopes), but installs into Adua's own folder, not the old one.
- Update checks from old copies reach this repository through GitHub's redirect, so **never
  create another repository called `CodeGator/GuitarCraft`**.

## Not done yet

x86 and ARM64 Windows builds, macOS and Linux packages, and an automated check of the built
MSI's scope rules.
