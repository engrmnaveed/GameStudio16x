# 0005. The screens are written in React and TypeScript

**State** accepted · **Date** 2026-12-01

## Question

With a web view as the shell ([0003](0003-the-shell-is-tauri.md)), what are the screens written in? The
question is whether the choice moves the shell's numbers, and what one team of agents can keep working on.

## Options

React, Svelte, or no framework, each with TypeScript and Vite.

## Numbers

The same small page (a header, 200 rows with a name and a state, one button that sorts them), built with
Vite 8.4.0 three ways and put into the same Tauri 2.13.0 app. Apple M5 Pro, macOS 27.2.1, 2026-12-01.

| | React 19.3.1 | Svelte 5.59.2 | none |
|---|---|---|---|
| Built page, bytes | 220,822 | 45,418 | 2,597 |
| The same, gzip | 68,554 | 17,809 | 1,452 |
| The app's download, `.dmg`, MB | 3.25 | 3.20 | 3.18 |

Not measured, because the machine's screen was locked while the session ran: the time to the first frame
and memory at rest for each.

## Decision

**React.** It adds 0.07 MB to a 3.18 MB download, 2 percent. The page is read from the disk, so its size
is not a wait for the network. Against that: the screens are written and kept by coding agents, in
parallel sessions, and React with TypeScript is what they write most reliably. The first four screens were
written by three sessions at once on a base of shared parts.

The cost is kept visible: the built page's size and the first window are budgets, checked in CI. The
screens use React and nothing on top of it: no router, no state library, no component kit. Styles are
plain CSS in modules, from the tokens.

## What would change it

The first-frame time of the real app missing its budget with the page's script as the measured cause.
