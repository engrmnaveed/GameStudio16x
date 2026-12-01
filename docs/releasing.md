# Releasing

A release is a tag `v` followed by the workspace's version, such as `v0.2.0-beta.1`. The workflow
[release.yml](../.github/workflows/release.yml) builds from the tag and makes a **draft** release on GitHub,
marked as a pre-release when the version has a `-`. Nothing is published until a person publishes the draft.

## What a release holds

| file | what it is |
| --- | --- |
| `gamestudio16x-VERSION-macos-universal.dmg` | The app for Apple Silicon and Intel Macs. |
| `gamestudio16x-VERSION-windows-x86_64.exe` | The Windows installer (NSIS), for one user. |
| `gamestudio16x-VERSION-linux-x86_64.deb` | The Debian and Ubuntu package, built on Ubuntu 22.04. |
| `install.sh` | Installs the Mac app into `~/Applications`. Stamped with its release's version. |
| `rwgpuengine-ENGINE-COMMIT-SYSTEM.tar.gz`, `.zip` on Windows | The engine, built from source at the commit CI tests, for macOS (both processors), Windows and Linux. |
| `gamestudio16x-VERSION-guide.pdf`, `-guide-html.zip` | The user guide. |
| a `.sha256` beside each | Its checksum, as `shasum -a 256 -c` reads it. |

There is no AppImage: it is about 88 MB because it carries the web view, and its bundling downloads tools
that have failed their hash check before.

The licence is inside the app, with the notices of what others wrote once the repository holds them. The
macOS disk image asks no one to agree to it (`app/src-tauri/tauri.macos.conf.json`); the Windows installer
shows its licence page. The universal `.dmg` has its own budget, `download.macos_universal_dmg` in
[budgets.toml](../budgets.toml), which only the release's workflow measures; pull requests measure the
Apple Silicon `.dmg`.

Nothing is signed with a certificate. The macOS app is signed ad hoc, which Apple Silicon needs to run it,
and is not notarised. Where a Developer ID, notarising and a Windows certificate go is marked `SIGNING` in
the workflow. When there is a certificate, change the release notes (`packaging/notes.md`), the quick start
and the README with it.

The engine is attached while `ATTACH_ENGINE` is `"true"` in the workflow. Switched off, the notes tell people
to build the engine.

## The checklist

1. **`main` is green** on all three systems.
2. **On the release machine**, with the screen unlocked, on the commit to be released:
   - the gate: `cargo xtask ci`;
   - both parts of the acceptance run on the app as it ships ([CONTRIBUTING.md](../CONTRIBUTING.md#the-acceptance-run)):
     `cargo xtask accept`;
   - the release's numbers: `cargo xtask accept --numbers FILE`. The first window (the median of 10 runs) and
     memory at rest (the median of 3) must be within `first_window` and `memory_at_rest` of
     [budgets.toml](../budgets.toml). No release is cut over either.
3. **The version pull request.** It changes nothing else:
   - the version in `Cargo.toml` (`[workspace.package]`), then `cargo update --workspace`;
   - the version in `app/package.json` and `app/ui/package.json`;
   - `cargo xtask fixtures` (a recorded answer holds the studio's version) and
     `cargo xtask guide pictures` (Home shows it);
   - in [CHANGELOG.md](../CHANGELOG.md), a section `## VERSION` with what changed, which becomes the release's
     text. The workflow refuses a tag whose version has no section.
4. **A dry run** on `main` after that merge: in GitHub, Actions → release → Run workflow (or
   `gh workflow run release.yml`). It builds everything and keeps it with the run for three days. Download
   `release-files`, then in its `dist` folder:
   - `shasum -a 256 -c *.sha256`;
   - on a Mac, `sh install.sh --from .` and open the app once;
   - read `notes.md`.
5. **The tag**, on the same commit:

   ```bash
   git tag vVERSION
   git push origin vVERSION
   ```

6. **Read the draft** on the Releases page: the text, that every file above is there, and their sizes against
   the run's summary.
7. **Publish** the draft. This is a person's act, or the architect's word; the workflow never does it. Then
   run the install command from the release's text once, on a Mac.
8. **The Homebrew cask**, by hand for now, in the owner's tap
   ([engrmnaveed/homebrew-tap](https://github.com/engrmnaveed/homebrew-tap)), `Casks/gamestudio16x.rb`:
   - set `version`, and `sha256` from the `.dmg`'s `.sha256` file of the published release;
   - `brew style` on the file;
   - commit as `gamestudio16x VERSION`, the tap's convention, with no trailers, and push;
   - `brew update`, then `brew fetch --cask engrmnaveed/tap/gamestudio16x`, which proves the download and
     its checksum.

   Pushing to the tap needs the owner's yes each time, until a workflow does it. A workflow would need a
   token that can write to the tap, which is the owner's to decide.

If a run fails after it made a draft, delete the draft before running it again. A published release's files
are not replaced: a fix is a new version.

## Known limits

- The acceptance run has passed on macOS only. Nobody has installed the Windows installer or the `.deb`.
- `dpkg` orders `0.2.0-beta.1` **after** `0.2.0`. Installing 0.2.0 over a beta's package needs
  `sudo apt install --allow-downgrades ./FILE.deb`, or removing the beta first. Say so in 0.2.0's changelog.
- The dry run has an input to build as another version (`try_version`), to see whether every bundler takes
  it before the version pull request.
