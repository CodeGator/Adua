# Adua: instructions for Claude

Read `docs/handoff.md` before working here: the owner's rules, the traps, where things stand. This
file holds the rules that must never be missed. Rust here must match CI's version (see the handoff).

## Always

- **Never commit or push to `main`.** Work on the version branch, named by the bare version
  (`0.29.0`, never `version-0.29.0`).
- **Don't commit or push unless asked** ("commit that", "push to github").
- **Keep the user guide up to date** when a feature changes (`GUIDE` in `src/app/tools.rs`), and
  retake the pictures it shows (how: `docs/development.md`).
- **Say before a long command** (a test run or a build).
- **Files the owner must open** go in `shots/` (git-ignored); give the short path.

## "Release to GitHub"

Also "commit and release to github". It means every step below, in order, **without stopping to ask
in between** unless a step fails (then stop and say which, with the output). The one planned
stop is the signing in step 7, which needs the owner's passphrase. The version is
already set on the branch. The steps:

1. **Check** the branch is clean but for what is meant to go, and that `cargo fmt --all --check`, `cargo test --workspace` and
   `cargo clippy --workspace --all-targets -- -D warnings` pass. Update the handoff's "Where things
   stand" for the new release.
2. **Commit and push the version branch**: `git push -u origin X.Y.0`.
3. **Pull request into `main` with a merge commit**: `gh pr create --base main --head X.Y.0`, then
   `gh pr merge --merge`. Never push to `main` directly, not even a fast-forward.
4. **Push `origin/main` to `release`**: `git fetch`, check `origin/release` is an ancestor of
   `origin/main` (`git merge-base --is-ancestor origin/release origin/main`), then
   `git push origin origin/main:release`. This starts the **Release** workflow.
5. **Wait for the workflow** (`gh run list`, `gh run watch <id>`; 4 to 10 minutes) until it is
   green. It makes a **draft** release `Adua vX.Y.Z` with the MSI, the portable zip and
   `SHA256SUMS.txt`.
6. **Check the checksums**: download the assets into a new, empty folder under `target/` and run
   `sha256sum -c SHA256SUMS.txt` there. Don't run what was downloaded; delete that folder once
   the check has passed.
7. **Signing stop.** Installed copies update only from a release whose `SHA256SUMS.txt` is signed
   with the owner's minisign key. **Open a terminal for the owner that is already running
   `./tools/sign-release.ps1`** at the repo root (don't wait to be asked):
   `Start-Process powershell -ArgumentList '-NoExit','-ExecutionPolicy','Bypass','-File','.\tools\sign-release.ps1' -WorkingDirectory <repo root>`.
   It asks for the passphrase, which you never ask for or type. Tell the owner it is open and
   wait. Then check that `gh release view vX.Y.Z --json assets` lists
   `SHA256SUMS.txt.minisig`. A rebuild of the draft deletes the signature: sign again.
8. **Publish the draft**: `gh release edit vX.Y.Z --draft=false --latest`. A draft left unpublished
   is a failed release. Check the tag `vX.Y.Z` is on the pushed commit (`git ls-remote --tags origin`).
9. **Make the next branch** from the updated `main`: `git checkout main && git pull`, then
   `git checkout -b X.(Y+1).0` and `cargo xtask version set X.(Y+1).0`. Update the handoff's
   "Where things stand" (released version, working branch, branches on GitHub, which now includes
   the new one). Then **commit the bump and the handoff together and push the branch**
   (`git commit -m "Start X.(Y+1).0: bump the version"`, `git push -u origin X.(Y+1).0`).
10. **Delete the merged branch** locally (`git branch -d X.Y.0`) and on GitHub
   (`git push origin --delete X.Y.0`) if it is still there.
11. **Report**: the release link, the checksums result, CI's result, and what was left for the owner.

Leave out trying the MSI by hand unless the owner asks to test first. If that version is already
published, or its tag is on another commit, the workflow fails: raise the version instead of
reusing it. A published release is never changed. How the workflow and the version work:
"Releasing" in `docs/development.md`.
