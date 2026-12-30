# Brand: the app icon

`docs/brand/statsbiker-icon.svg` is the one vector master for every shipped
icon. It draws a **circular** background tile on a transparent canvas:

- `<circle cx="256" cy="256" r="256" fill="#0E1116" />` — the brand canvas
  colour `#0E1116` as a circle filling the 512 × 512 canvas (corners are
  transparent).
- Two `#1F5EFF` mark paths on it (the arc and the interval profile), unchanged
  from the first master: a `stroke-width="44"` arc and a `stroke-width="42"`
  stepped line. Their coordinates are deliberately not touched.

Issue 655 changed the background from a rounded square (`<rect rx="116">`) to
this circle because the Android launcher already presents the icon in a
circular shape: the master now carries the round tile itself.

## Shipped assets

Every PNG below is rasterised from the SVG at its exact target size (no bitmap
resampling). All are RGBA with transparent pixels outside the circle; the
glyph is never clipped by the tile.

| Path | Size (px) | Source in the master |
| --- | --- | --- |
| `apps/laptop/src-tauri/icons/32x32.png` | 32 | full master |
| `apps/laptop/src-tauri/icons/128x128.png` | 128 | full master |
| `apps/laptop/src-tauri/icons/512x512.png` | 512 | full master |
| `apps/laptop/src-tauri/icons/icon.png` | 512 | byte-identical copy of `512x512.png` |
| `apps/phone/src-tauri/icons/*.png` | 32 / 128 / 512 / 512 | same renders as the laptop set |
| `.../res/mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher.png` | 48 / 72 / 96 / 144 / 192 | full master (circular tile) |
| `.../res/mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher_round.png` | 48 / 72 / 96 / 144 / 192 | full master — byte-identical to `ic_launcher.png`, because the master tile is already circular |
| `.../res/mipmap-{mdpi,hdpi,xhdpi,xxhdpi,xxxhdpi}/ic_launcher_foreground.png` | 108 / 162 / 216 / 324 / 432 | mark only, transparent background, centred in the 66/108 adaptive safe zone |

The two Android vector drawables stay geometrically consistent with the
renders:

- `res/drawable/ic_launcher_background.xml` — the same `#0E1116` circle on the
  108 × 108 dp viewport (`r = 54` about `54,54`).
- `res/drawable-v24/ic_launcher_foreground.xml` — the two mark paths in one
  `<group android:translateX="17.0773" android:translateY="17.9657"
  android:scaleX="0.142147" android:scaleY="0.142147">`; the foreground PNGs are
  rendered from the identical SVG group (`viewBox="0 0 108 108"`), so the
  outermost glyph pixel sits at radius 33 of the 108 units (the 66 dp safe-zone
  circle).

## Render procedure

No SVG rasteriser or ImageMagick is installed in this container; the renders
are made with the Playwright headless Chromium shell. Rendering the SVG file
directly in a window smaller than the SVG's own `512 × 512` size crops the
page, so each size wraps the inline SVG in a zero-margin HTML page whose
`svg` is sized to the target, and screenshots that page at the same window
size. `--default-background-color=00000000` keeps the alpha channel (Tauri
rejects non-RGBA icons and the circle's corners must be transparent).

```sh
SHELL=/opt/data/.cache/ms-playwright/chromium_headless_shell-1259/chrome-headless-shell-linux64/chrome-headless-shell
# page.html: inline the SVG body, with style "html,body{margin:0;background:transparent} svg{display:block;width:Spx;height:Spx}"
"$SHELL" --no-sandbox --disable-gpu --hide-scrollbars \
  --default-background-color=00000000 \
  --screenshot=out/icon-S.png --window-size=S,S file:///path/to/page.html
```

- **Full-master renders** (Tauri sets, `ic_launcher.png`,
  `ic_launcher_round.png`): `viewBox="0 0 512 512"`, the whole SVG body,
  `S` = 32 / 128 / 512 or 48 / 72 / 96 / 144 / 192.
- **Foreground renders** (`ic_launcher_foreground.png`): `viewBox="0 0 108
  108"`, only the foreground `<g>` with the two paths (group transform as in
  the drawable), `S` = 108 / 162 / 216 / 324 / 432.
- Check every output: correct `(S, S)` size, `RGBA` mode, the four corners with
  alpha 0 and the centre opaque. Run the same procedure against the pre-655
  master and it reproduces the `cc61df6f` renders byte-for-byte, which is how
  the wrapper was verified.

## Android wiring decisions (issue 655)

- **`android:roundIcon` is declared**:
  `<application android:icon="@mipmap/ic_launcher"
  android:roundIcon="@mipmap/ic_launcher_round" …>`. The Android adaptive-icon
  documentation states that `android:roundIcon` is used by launchers that
  represent apps with circular icons and that such launchers are required to
  apply a circular mask to it — exactly the case when the icon's background is
  a circle as a core part of its design. Both attributes point at circular
  renders.
- **No `mipmap-anydpi-v26` adaptive-icon XML is added.** An adaptive icon's
  background and foreground layers are 108 dp mask-less drawables: they must be
  full-bleed and the launcher clips them with the device's own shape (circle,
  squircle, rounded square, teardrop), keeping only the inner 66 dp safe zone.
  A circular brand tile cannot be expressed as an adaptive background (the
  layer must not carry the mask itself; a circular layer would leave
  transparent corners under a squircle/rounded-square mask), so an adaptive XML
  would either lose the circle the master now has or duplicate the black tile
  in a square layer and let the OEM mask choose the shape. The legacy
  `ic_launcher` / `ic_launcher_round` renders already carry the circle and are
  what the launchers display (and mask, where the launcher does so). Adding an
  adaptive icon with a full-bleed square background and a foreground layer is
  a separate design decision and a separate change; the vector drawables are
  kept circle-consistent with the master so nothing contradicts it.
- **`R.mipmap.ic_launcher` stays valid**: the recording notification's small
  icon (`RideRecordingService.kt`) still resolves to `ic_launcher.png`.
- **Build gate**: `scripts/android_build_gate` (`sources.py` valid fixture and
  `checks.py` `check_manifest`) requires `android:icon="@mipmap/ic_launcher"`
  and `android:roundIcon="@mipmap/ic_launcher_round"`; the gate self-test plants
  each loss. `python3 scripts/check-android-build.py` and
  `python3 scripts/check-android-build.py --self-test` stay green.
