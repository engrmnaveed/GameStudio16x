# GameStudio16x identity

GameStudio16x is the display name. Use `gamestudio16x` for the command, `gs16x` as the short name, and
"by 16X Brains" for the company credit.

The mark depicts the thing the product makes: a block just placed. It is drawn in three flat tones, with
the top face in aqua, and stands on a navy ground above the faint outline of the place it was put. The
lockup is the mark, the display name, and "by 16X Brains" beneath the name.

`palette.json` is the one home of every colour. `family` and `mark` colour the pictures:

| Role | Colour |
| --- | --- |
| Navy: the mark's ground and the cards | `#102238` |
| Aqua: the top face, and the credit on navy | `#4DF2CF` |
| Mid teal: the left face | `#16A98F` |
| Teal: the right face | `#086958` |
| Light text on navy | `#F2F8FF` |

`dark` and `light` colour the screens. A state is told by a word as well as a colour.

The studio's own words are set in Inter. Everything the engine or an agent printed is set in a mono face,
IBM Plex Mono. The two Inter files in `fonts/` are unmodified from the
[Inter 4.1 release](https://github.com/rsms/inter/releases/tag/v4.1), under the SIL Open Font License
(`fonts/LICENSE.txt`). IBM Plex Mono is not used in any picture and is not in this folder.

## Regenerate

```bash
npm ci --prefix Branding
```

```bash
node Branding/generate.mjs
```

This writes `Mark.svg`, `AppIcon.png` (1024 × 1024, with the margin of the macOS icon template),
`Lockup.svg`, `Lockup.png` (1080 × 320, shown at 540 wide), `SocialPreview.png` (1280 × 640) and the
screens' `app/ui/src/theme/palette.css`. Do not edit those by hand. The one dependency,
`@resvg/resvg-js`, turns the drawings into pictures.

`node Branding/generate.mjs --check` draws nothing and needs no install. It fails when a contrast rule
fails or `palette.css` is out of date, and `cargo xtask ci` runs it.

The owner uploads `SocialPreview.png` in the repository's **Settings → General → Social preview**.

## Contrast

WCAG 2 ratios for the pairs that `contrast.rules` names. Where a rule names several backgrounds, the
ratios are in the same order. `node Branding/generate.mjs` prints this table; paste it here after a colour
changes.

| Colour | On | At least | Dark | Light |
| --- | --- | --- | --- | --- |
| `text` | `ground` · `surface` · `raised` | 4.5 | 17.00 · 15.02 · 12.54 | 13.71 · 15.02 · 16.05 |
| `text_muted` | `ground` · `surface` · `raised` | 4.5 | 9.01 · 7.96 · 6.65 | 6.00 · 6.57 · 7.02 |
| `accent` | `ground` · `surface` · `raised` | 4.5 | 12.90 · 11.40 · 9.52 | 5.65 · 6.19 · 6.62 |
| `passed` | `ground` · `surface` · `raised` | 4.5 | 12.90 · 11.40 · 9.52 | 5.65 · 6.19 · 6.62 |
| `failed` | `ground` · `surface` · `raised` | 4.5 | 7.13 · 6.30 · 5.26 | 5.71 · 6.25 · 6.68 |
| `waiting` | `ground` · `surface` · `raised` | 4.5 | 11.81 · 10.43 · 8.71 | 5.91 · 6.47 · 6.92 |
| `not_yet` | `ground` · `surface` · `raised` | 4.5 | 6.88 · 6.08 · 5.08 | 6.00 · 6.57 · 7.02 |
| `on_accent` | `accent` | 4.5 | 11.40 | 6.19 |
| `line_strong` | `ground` · `surface` · `raised` | 3 | 5.18 · 4.57 · 3.82 | 3.98 · 4.36 · 4.67 |

## The app's icons

The desktop shell's icon files (`app/src-tauri/icons/`) are made from `AppIcon.png` by the Tauri CLI. After
the icon changes, run this in `app/` and commit what changed; the files for phones that the tool also
writes are not kept:

```sh
npm run tauri icon ../Branding/AppIcon.png -- -o src-tauri/icons
rm -rf src-tauri/icons/android src-tauri/icons/ios src-tauri/icons/Square*Logo.png src-tauri/icons/StoreLogo.png src-tauri/icons/64x64.png
```
