# Brand: the app icon

`docs/brand/statsbiker-icon.svg` is the one vector master for every shipped
icon. It draws a **rounded-square** background tile on a transparent canvas:

- `<rect width="512" height="512" rx="116" ry="116" fill="#0E1116" />` — the
  brand canvas colour `#0E1116` filling the 512 × 512 canvas, only the four
  `rx = 116` corners transparent (the pre-655 tile).
- Two `#1F5EFF` mark paths on it (the arc and the interval profile), unchanged
  from the first master: a `stroke-width="44"` arc and a `stroke-width="42"`
  stepped line. Their coordinates are deliberately not touched.

Issue 684 restored this tile: the operator reported a white rim around the app
icon on Linux (square slot) and Android (round slot) and asked for the icon to
use the whole slot with rounded corners ("Es soll der gesamte Platz genutzt
werden (Ecken bleiben natürlich abgerundet)"). Issue 655's circular background
(`<circle r="256">`) left 21.15 % of the square transparent — the four corners
showed the slot background — and, on Android, a legacy circular bitmap inside
the launcher's own shape still came out ringed. The rounded-square tile leaves
4.27 % transparent (11192 of 262144 px on the 512 px render); the mark's
outermost pixel sits at radius 236.2 of 256 (92.3 %), unchanged.

## Shipped assets

Every PNG below is rasterised from the SVG at its exact target size (no bitmap
resampling). All are RGBA with alpha 0 at the four corners; the glyph is never
clipped by the tile.

| Path | Size (px) | Source in the master |
| --- | --- | --- |
| `apps/laptop/src-tauri/icons/32x32.png` | 32 | full master |
| `apps/laptop/src-tauri/icons/128x128.png` | 128 | full master |
| `apps/laptop/src-tauri/icons/512x512.png` | 512 | full master |
| `apps/laptop/src-tauri/icons/icon.png` | 512 | byte-identical copy of `512x512.png` |
| `apps/phone/src-tauri/icons/*.png` | 32 / 128 / 512 / 512 | same renders as the laptop set |
| `.../res/mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher.png` | 48 / 72 / 96 / 144 / 192 | full master (rounded-square tile) — the legacy API 24/25 bitmap |
| `.../res/mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher_round.png` | 48 / 72 / 96 / 144 / 192 | circular tile: the same mark over the `#0E1116` circle instead of the rounded square (the API 24/25 round fallback; byte-identical to the issue-655 render) |
| `.../res/mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher_foreground.png` | 108 / 162 / 216 / 324 / 432 | mark only, transparent background, centred in the 66/108 adaptive safe zone |

The Android vector drawables and the adaptive-icon XMLs:

- `res/drawable-v24/ic_launcher_foreground.xml` — the two mark paths in one
  `<group android:translateX="17.0773" android:translateY="17.9657"
  android:scaleX="0.142147" android:scaleY="0.142147">`; the foreground PNGs are
  rendered from the identical SVG group (`viewBox="0 0 108 108"`), so the
  outermost glyph pixel sits at radius 33 of the 108 units (the 66 dp safe-zone
  circle).
- `res/drawable/ic_launcher_background.xml` — the full-bleed `#0E1116` rect on
  the 108 × 108 dp viewport (`M0,0 H108 V108 H0 Z`), no mask of its own: the
  launcher clips the layer to the device's icon shape.
- `res/mipmap-anydpi-v26/ic_launcher.xml` and `ic_launcher_round.xml` — the
  adaptive icon (`<adaptive-icon>` with the `@drawable/ic_launcher_background`
  and `@drawable/ic_launcher_foreground` layers).

## Render procedure

No SVG rasteriser or ImageMagick is installed in this container; the renders
are made with the Playwright headless Chromium shell. Rendering the SVG file
directly in a window smaller than the SVG's own `512 × 512` size crops the
page, so each size wraps the inline SVG in a zero-margin HTML page whose
`svg` is sized to the target, and screenshots that page at the same window
size. `--default-background-color=00000000` keeps the alpha channel (Tauri
rejects non-RGBA icons and the tile's corners must be transparent).

```sh
SHELL=/opt/data/.cache/ms-playwright/chromium_headless_shell-1259/chrome-headless-shell-linux64/chrome-headless-shell
# page.html: inline the SVG body, with style "html,body{margin:0;background:transparent} svg{display:block;width:Spx;height:Spx}"
"$SHELL" --no-sandbox --disable-gpu --hide-scrollbars \
  --default-background-color=00000000 \
  --screenshot=out/icon-S.png --window-size=S,S file:///path/to/page.html
```

- **Full-master renders** (Tauri sets, `ic_launcher.png`): `viewBox="0 0 512
  512"`, the whole SVG body, `S` = 32 / 128 / 512 or 48 / 72 / 96 / 144 / 192.
- **Round-tile renders** (`ic_launcher_round.png`): the same body with the
  `<rect rx="116">` swapped for `<circle cx="256" cy="256" r="256">`, same
  sizes. The circle is the API 24/25 fallback shape only — the adaptive icon
  above carries the tile on API 26+.
- **Foreground renders** (`ic_launcher_foreground.png`): `viewBox="0 0 108
  108"`, only the foreground `<g>` with the two paths (group transform as in
  the drawable), `S` = 108 / 162 / 216 / 324 / 432.
- Check every output: correct `(S, S)` size, `RGBA` mode, the four corners with
  alpha 0 and the centre opaque. Rendering the pre-655 master (this rounded
  square) with this wrapper reproduced the `cc61df6f` renders byte-for-byte,
  which is how the wrapper was verified.

## Android wiring decisions (issue 684, revising issue 655)

- **The adaptive icon is present** (`res/mipmap-anydpi-v26/ic_launcher.xml` and
  `ic_launcher_round.xml`). Issue 655 omitted it and shipped only the legacy
  `mipmap-*` bitmaps. That is what left the white ring the operator saw: with
  no `<adaptive-icon>` in the APK an Android 26+ launcher falls back to the
  legacy bitmap, which it draws smaller inside a launcher-provided background
  shape (the same reason `android:roundIcon` exists only for adaptive icons) —
  so the dark tile came out ringed by the launcher's shape. An adaptive icon
  is two 108 × 108 dp layers the launcher masks itself: the background fills
  the mask edge to edge, the foreground keeps the mark inside the 66 dp safe
  zone. Both XMLs declare the same two layers, so whichever shape the launcher
  uses (circle, squircle, rounded square, …) the background reaches its edge.
- **The background layer carries no mask of its own.** It is the full-bleed
  `#0E1116` rect (`M0,0 H108 V108 H0 Z`), not a circle and not a rounded
  square: the launcher owns the shape, and a masked layer would reintroduce a
  rim inside any mask that does not match it. Issue 655's circle on the
  `drawable/ic_launcher_background.xml` was exactly that case and is gone.
- **The manifest is unchanged**: `<application android:icon="@mipmap/ic_launcher"
  android:roundIcon="@mipmap/ic_launcher_round" …>`. On API 26+ the launcher
  resolves `@mipmap/ic_launcher` / `@mipmap/ic_launcher_round` to the
  `mipmap-anydpi-v26` adaptive icons; on API 24/25 they resolve to the legacy
  PNGs (rounded square / circle). `R.mipmap.ic_launcher` stays valid for the
  recording notification's small icon (`RideRecordingService.kt`).
- **Build gate**: `scripts/android_build_gate` (`sources.py` valid fixture,
  `checks.py` `check_manifest` + `check_launcher_icon`) requires
  `android:icon="@mipmap/ic_launcher"`, `android:roundIcon="@mipmap/ic_launcher_round"`,
  both `mipmap-anydpi-v26` files with a `<background>` / `<foreground>` layer
  pointing at `@drawable/ic_launcher_background` / `@drawable/ic_launcher_foreground`,
  the 108 dp viewports and the full-bleed `#0E1116` background path; the gate
  self-test plants each loss. `python3 scripts/check-android-build.py` and
  `python3 scripts/check-android-build.py --self-test` stay green.
- **Device confirmation is the operator's**: the APK is built in CI only, so the
  launcher rendering is verified on the phone after the next release build.
