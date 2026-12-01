# 0003. The shell is Tauri

**State** accepted · **Date** 2026-12-01

## Question

What holds the studio's window? The handover lists the options and what to measure: the size of the
download, the time to the first window, memory at rest, the three systems, whether Rust code can call the
engine directly later, and what one team of agents can keep working on three systems.

## Options

1. **Tauri 2.** A Rust core and the system's web view (WKWebView, WebView2, WebKitGTK).
2. **Electron.** Node and its own Chromium.
3. **A native Rust GUI** (eframe/egui was measured). No web view.
4. **Native per system** (SwiftUI on the Mac, as DiskUse16x is). Not built: the owner wants macOS and
   Windows together, and one team cannot keep two or three native apps in step.

## Numbers

Apple M5 Pro, macOS 27.2.1, 2026-12-01. One minimal app per option: a window with a line of text, a
release build for arm64, signed ad hoc. Tauri 2.13.0, Electron 45.5.0, eframe 0.37.0. The machine was not
idle (load average 4 to 6 on 15 cores). The method and the raw runs were written down by the session that
measured; the harness is not kept in this repository.

| | Tauri 2 | Electron | egui |
|---|---|---|---|
| Download, `.dmg`, MB | **3.18** | 130.09 | 5.76 |
| The app on disk, MB | 10.3 | 264.0 | 14.1 |
| Window on screen, warm, median / p90 of 10, ms | 263 / 276 | 296 / 299 | 230 / 234 |
| First frame signalled, warm, median / p90 of 10, ms | 407 / 415 | 345 / 352 | 174 / 181 |
| First launch of a fresh copy, first frame, one run, ms | 809 | 1714 | 492 |
| Memory at rest, physical footprint of every process of the app, median of 3, MiB | 76.4 | 90.3 | 65.0 |
| Shows a web page (the engine's web player) | yes | yes | **no** |

With size settings (`opt-level = "s"`, LTO, one codegen unit, `panic = "abort"`, strip) the Tauri download
is 1.72 MB and its times and memory do not change.

How they were taken:

- **Download**: `hdiutil create -format UDZO` of the app bundle, the same command for all.
- **Window and first frame**: a harness starts the app's program and times, on its own clock, the first
  window of the process on screen, and a line the app prints on its first frame (web shells: the first
  `requestAnimationFrame` after `load`; egui: its first `ui` call). No pixels were read.
- **Memory**: ten seconds after the window is up, the physical footprint of every process whose
  responsible process is the app. This finds the web view's helper processes, which are not its children.

Not measured: Windows and Linux (no machine). Memory under a real UI or a running game.

## Decision

**Tauri 2.**

- The download is 41 times smaller than Electron's, and the app uses 14 MiB less memory at rest.
- egui starts faster (174 ms against 407 ms to the first frame) and uses 11 MiB less. It cannot show a
  web page. The engine's player for people is a web page and a separate native window, so with egui the
  live view could never sit inside the studio's window ([0004](0004-the-live-view-is-the-web-player.md)),
  and "see the game run" is the producer's first job. Its screens of dense text, pictures side by side and
  trees would also be drawn by hand.
- The core is Rust, as the engine is. If the engine one day offers a library or a session, the studio can
  call it without a second language in between.
- One code base for three systems, in two languages agents write well.

What Tauri costs: the web view is the system's, so three engines draw the screens (WebKit on the Mac,
Chromium on Windows, WebKitGTK on Linux). The screens use plain CSS and no feature newer than the oldest of
the three; CI builds and runs them on all three.

Both web shells are slower to a first frame than egui, by about a quarter of a second. That number is the
first of the studio's budgets.

## The real app, measured (D2)

On 2026-12-01 the built studio itself was measured on the same Mac (M5 Pro, macOS 27.2.1), on the code of
`a7483ff`, with the screens inside the program (`custom-protocol`) and River Town as the project. These are
the macOS budgets in [budgets.toml](../../budgets.toml).

| | the studio |
|---|---|
| First window: start to the screens' first note, median / p90 / max of 10, ms | **346.5** / 362 / 454 |
| Memory at rest, River Town open, every area visited, median of 3, MiB | **205.6** (194.4 to 211.5) |
| Memory at rest, Home with no project, median of 3, MiB | 97.3 |
| Live view: frames a second while playing, window in front | about 60 (608 frames in 10 s) |

How they were taken:

- **First window**: `cargo xtask accept` starts the program and stamps the screens' first note, which they
  send after they have drawn (a React effect, then a call to the shell). Ten runs one after another; the
  screen was checked unlocked before and after each. A locked screen slows the web view: one run while
  locked took 799 ms to the window and 6.3 s to walk the screens, against about 1.5 s unlocked. The
  650 to 790 ms first reported with the fix of the acceptance run were taken without that check.
- **Memory**: the `.app` started with `open -n`, so that macOS makes it its own responsible process.
  Every process that is the app or whose responsible process is the app is counted: the web view's
  GPU, content and network helpers, two small system helpers, and the engine's `serve` (4.5 MiB). The
  physical footprint of each from `proc_pid_rusage`, 10 s after the screens said they were watching;
  the `footprint` tool over the same processes agrees within 1 percent. Nothing was left running after
  the app quit.
- **Live view**: the frame counter of the engine's player read twice, 5 s and 10 s apart, while it
  played. With the window covered by another app's window the game stays at its frame: WebKit gives a
  covered window no animation frames. A click on the game reached it (it answered "Not on the water or
  the rocks!", and a tap built a road for a coin), and so did a key (E turned the camera) once the
  window was in front. Keys sent to the window while another app was in front did not reach it.

The minimal app of the table above and this one are not timed the same way: the minimal app's "first frame
signalled" was the first animation frame after `load` on a busier machine; the studio's is its first note
after drawing. Neither number is a check in CI yet: a time measured on this Mac cannot be the limit on
CI's runners.

## What would change it

- The system's web view on Windows or Linux failing the acceptance test of 0.1 in CI.
- The engine dropping its web player, or offering a way to draw into a native surface of another program.
- A first window slower than the budget after the real screens are in.
