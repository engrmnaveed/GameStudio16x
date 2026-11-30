# 0004. The live view is the engine's web player, in a frame of the studio's window

**State** accepted · **Date** 2026-12-01

## Question

How does the producer see the game run? The engine has two players for people: a web page it serves on
the local machine, and a native program that opens a window of its own.

## Options

1. **The web player in a frame** inside the studio's window. The engine serves it; the studio shows the
   address.
2. **The native player** in a window of its own, beside the studio.

## Numbers

Apple M5 Pro, macOS 27.2.1, 2026-12-01. Engine 0.1.0 serving River Town on 127.0.0.1. The address was
loaded in a frame of a Tauri 2.13.0 app's page (WKWebView) with `?input=tests/town.toml&frames=349`, which
runs that playtest to frame 349 and pauses. The engine's own test command prints `7641be113609588e` for
that playtest.

| in the web view | result |
|---|---|
| Loads in a frame of the app's page | yes |
| `navigator.gpu` in the game's page | present (adapter: apple) |
| Renderer the page reports | WebGPU |
| State at frame 349, drawn with WebGPU | `7641be113609588e`, the same |
| State at frame 349, drawn by the CPU renderer (`?renderer=cpu`) | `7641be113609588e`, the same |
| The app's page under `default-src 'self'` | the frame is blocked |
| With `frame-src http://127.0.0.1:*` added | loads |

| the native player | result |
|---|---|
| State at frame 349, without a window | `7641be113609588e`, the same |
| Can be placed inside another program's window | no |

Not measured, because the machine's screen was locked while the session ran: the pace of frames while
the game runs live, whether the keyboard and clicks reach the game in the frame, and the native player's
time to its first window. Not measured at all: Windows and Linux. WebView2 is built on the same Chromium as
Edge, which has WebGPU; WebKitGTK's source has WebGPU switched off by default. Where a web view has no
WebGPU the engine's page draws with its CPU renderer, which is slower and gives the same picture and state.

## Decision

**The web player, in a frame.** It is the same game, the same state hash and, with a GPU, the same
renderer as in a browser, inside the studio's window, and it reloads when a file changes. The native player
cannot be placed in the studio's window at all.

The studio's page allows frames from `http://127.0.0.1:*` and nothing else from outside itself. The engine
starts the server, bound to the local machine; the boundary chooses the port and builds every address.

## What would change it

- Input not reaching the game in the frame, or frames pacing badly, once measured with a screen on. Both
  are checked in the acceptance run of 0.1.
- The system's web view on Windows or Linux not running the player at all.

## What the studio cannot do because of this choice

The player's page tells an embedding page nothing: not its frame, not its state. The studio cannot follow
the frame the producer is looking at, so the World screen chooses its own moment. A message from the
player to the page that embeds it would close this; it is the first candidate for a report to the engine.
