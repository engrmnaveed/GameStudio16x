## Downloads

| System | File |
| --- | --- |
| macOS, Apple Silicon and Intel | `{macos}` |
| Windows 10 and 11, 64-bit | `{windows}` |
| Linux, 64-bit, Debian and Ubuntu | `{linux}` |

The guide is attached too, as a PDF and as one HTML page in a zip. There is no AppImage in this release.
The studio is under Apache-2.0; its licence is inside the app.

## These downloads are not signed

There is no signing certificate yet, so your system will warn you the first time.

**macOS.** The easiest way is to install from Terminal, which installs into `~/Applications` and opens
without the warning, because what `curl` downloads carries no download mark; the script checks the disk
image's checksum before it installs:

```bash
curl --proto '=https' --tlsv1.2 -fsSL https://github.com/engrmnaveed/GameStudio16x/releases/download/v{version}/install.sh | sh
```

If you download the `.dmg` in a browser instead, drag the app to Applications and open it. In the warning,
click **Done**, not **Move to Trash**. Then open **System Settings → Privacy & Security**, scroll to
**Security** and click **Open Anyway**. The app has an ad-hoc signature only and is not notarised by Apple.

With Homebrew, after `brew tap engrmnaveed/tap` and `brew trust engrmnaveed/tap` once:
`brew install --cask engrmnaveed/tap/gamestudio16x`. What Homebrew downloads carries the download mark, so
the first launch takes the same steps as a browser's download.

**Windows.** Run the installer. If Windows shows **Windows protected your PC**, click **More info**, then
**Run anyway**. It installs for your user only. If your system lacks the WebView2 runtime, the installer
fetches it from Microsoft.

**Linux.** In the folder you downloaded to:

```bash
sudo apt install ./{linux}
```

It was built on Ubuntu 22.04 and needs that version's libraries or newer. It installs the command
`gamestudio16x` and an entry called GameStudio16x in the applications menu. The package itself is called
`game-studio16x`, because the bundler makes the package's name from the product's name and has no setting of
its own for it; to remove it, run `sudo apt remove game-studio16x`.

`apt` counts a pre-release (a version with a `-`, such as 0.2.0-beta.1) as newer than the final version of the
same number. To install the final version over a pre-release, remove the pre-release first, or install with
`sudo apt install --allow-downgrades ./FILE.deb`.

## The engine

The studio does nothing without its engine, and does not install one.

<!-- with the engine -->
It is a separate download, on this page. The engine has no release of its own yet. These archives were built
by this release's workflow from the commit in their names; they are not a release by the engine's project:

{engines}

Take the one whose name ends with your system: `macos-arm64` for a Mac with Apple Silicon, `macos-x86_64`
for an Intel Mac, `windows-x86_64` for Windows, `linux-x86_64` for Linux. Unpack it, keep its folder
together, then on the studio's **Home** click **Choose the engine's program…** and pick the `rwgpu` program
inside it.

On macOS, a browser's download mark passes to what is unpacked from it, and macOS then blocks the program.
Take the mark off the unpacked folder first, in Terminal:

```bash
xattr -dr com.apple.quarantine rwgpuengine-*
```
<!-- end -->
<!-- without the engine -->
No engine is attached. Build it from source as the
[quick start](https://github.com/engrmnaveed/GameStudio16x/blob/v{version}/docs/guide/quick-start.md) says,
then choose its program on the studio's **Home**.
<!-- end -->

## What has not been proven

- The studio's acceptance run has passed on macOS only. It has not been run on Windows or Linux.
- Nobody has installed and used the Windows installer or the Linux package yet.
- The two real agents, Claude Code and Codex, have not been run in the studio; it was proven against a
  made-up agent.
- How fast the studio starts and how much memory it holds were measured on one Mac only; the numbers are
  in the changes above.

Tell us what you find in the [issues](https://github.com/engrmnaveed/GameStudio16x/issues).

## Checking a download

Each file has a `.sha256` file beside it. With both in one folder:

```bash
shasum -a 256 -c FILE.sha256
```

On Linux, `sha256sum -c FILE.sha256` does the same. On Windows, in PowerShell, `Get-FileHash FILE` prints
the number to compare with the one in `FILE.sha256`.
