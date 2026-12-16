# Tokens and library colours in the Penpot file

Measured 2026-12-12 against **V01** (`00e9f26f-4723-80b4-8009-1257d78cb557`), page
`Page 1`, 134 frames. Exploration only: no frame was converted.

> **Corrected 2026-12-13 — see §12.** The conclusion below ("a token is not a live
> reference") holds only for editing a token *value*. A **theme switch does repaint
> every token-bound fill**, and binding a fill with `applyToken` changes no pixel.
> The 13-role conversion was carried out afterwards; `themes.md` holds the palettes,
> the contrast numbers and the switch procedure.

## 1. What the plugin build exposes

| Path | Type | Read |
|---|---|---|
| `penpot.library.local` | `Library` | keys `id, name, colors, typographies, components, tokens` |
| `penpot.library.local.tokens` | `TokenCatalog` | `sets` (4), `themes` (2) |
| `penpot.library.local.colors` | array | 24 assets, each `{name, color, opacity}` |
| `penpot.currentFile` | — | only `{id, name}` |
| `penpot.file` | **undefined** | there is no `file.tokens` in this build |

`Object.keys()` on the catalog/sets is empty — methods live on the prototype. The
readable members are:

- `TokenSet`: `{id, name, tokens[], active, toggleActive(), getTokenById(), addToken(), duplicate(), remove()}`
- `Token`: `{id, name, type, value, description}` — types present: `color` 42,
  `fontSizes` 11, `spacing` 9, `borderRadius` 5 (67 tokens total)
- `TokenTheme`: `{id, group, name, active, activeSets[], toggleActive(), addSet(), removeSet()}`
- `Shape.tokens`: plain map, e.g. `{ fill: 'color.accent.brand' }`
- `Shape.fills[i]`: `fillColor, fillOpacity, fillColorGradient, fillColorRefFile,
  fillColorRefId, fillImage`

Sets: `core` 25, `zone` 8, `theme.dark` 17, `theme.light` 17. Themes: `Dark`,
`Light`, both group `Colour scheme`, each carrying `zone + core + theme.<mode>`.

**All four sets and both themes are inactive.** Consequently every token's
`resolvedValue` reads `null` (`color.accent.brand` → value `#5B8CFF`,
resolved `null`), and theme switching cannot work until a theme is activated.

## 2. Test — one token on a throwaway rectangle

Set `zz-probe` (active) + token `zz.probe.brand` (type `color`, value `#5B8CFF`)
applied with `shape.applyToken(token, ['fill'])` in a scratch board, then deleted.

Read-back in a later call:

```
shape.tokens  = { fill: "zz.probe.brand" }      // reference, by token name
shape.fills   = [{ fillColor: "#5b8cff", fillColorRefId: null, ... }]
```

So the binding is a **name**, and the fill keeps a **resolved hex copy**. The token
value was then changed to `#FF00FF`; the next read still showed `#5b8cff` and the
same `tokens.fill`. Re-applying the token wrote `#ff00ff` but left `shape.tokens`
empty in that sequence (the set had been toggled in between).

**A token edit does not rewrite already-applied fills in this session.** A redesign
is one token change plus a re-apply pass over the shapes, not one change today.
(**Wrong as a general statement — corrected in §12:** the re-apply is not needed
when you switch *theme* rather than edit a value; the switch rewrites the fills.)

Cleanup verified: scratch board gone, sets back to `core/zone/theme.dark/theme.light`,
colours back to 24, frames 134.

## 3. Library colours

A throwaway fill set to `fillColorRefId = <accent.brand asset id>` with
`fillColor = #5b8cff` was read back unchanged after a later call — the asset
reference **is** persisted per fill. The file already holds **236 fills** with a
non-null `fillColorRefId`, so that mechanism is in use.

Caveat found in the assets: the `status.info` colour asset is `#A7B1C0` while the
token `color.status.info` is `#57B6E8` — the colour assets and the token themes have
drifted. Changing a colour asset's value was **not** tested (it would mutate a
production asset).

## 4. Measured work

134 frames, 15,478 nodes, 12,936 shapes carrying fills:

| | fills |
|---|---|
| raw hex (`fillColorRefId` null) | 12,700 |
| library-colour reference | 236 |
| shapes with a `tokens.fill` binding | 26 (already bound, fills still raw hex) |

28 distinct raw hex values. The ten core role values (§2/§14: neutral surfaces and
borders, text, accent) cover **9,600 of 12,700 raw fills (75.6 %)**:

| Value | Role | Shapes |
|---|---|---|
| `#A7B1C0` | `color.text.secondary` | 4,966 |
| `#F2F5F9` | `color.text.primary` | 1,503 |
| `#2A3340` | `color.border.subtle` | 1,154 |
| `#5B8CFF` | `color.accent.brand` | 592 |
| `#161B22` | `color.bg.surface` | 365 |
| `#0E1116` | `color.bg.canvas` | 348 |
| `#1F2630` | `color.bg.raised` | 203 |
| `#0B1020` | `color.accent.on-brand` | 195 |
| `#46536A` | `color.border.strong` | 142 |
| `#212936` | `color.bg.subtle` | 132 |

Status/zone values outside that ten are also heavy: `#3DD68C` 605, `#7BA76B` 479,
`#6B7686` 455, `#5D9E99` 372, `#F5A524` 239, `#6E7A8A` 224.

## 5. Verdict

- **Supported:** create/apply design tokens (`color`, `spacing`, `fontSizes`,
  `borderRadius`), token→shape binding by name, per-fill library-colour references.
- **Not available:** `penpot.file.tokens` (no file-level token handle); no live
  re-resolution of fills after a token *value* edit in-session. (A **theme switch**
  does re-resolve them — §12.)
- **Blocked:** no theme is active, so `resolvedValue` is `null` for every token;
  activate `Dark` before relying on theme switching. (Both themes were activated on
  2026-12-13; `Dark` and `Light` each carry `zone + core + theme.<mode>`.)
- **Fallback:** bind fills to library colour assets (`fillColorRefId` persists).
  Not a redesign-in-one-edit either, but it is the only reference that survives a
  re-read without re-applying.
- **Not done in that run:** any frame conversion, any theme activation, any change
  to a production colour asset. (§7 records the conversion pilot that followed.)

## 6. Last `End` control: `07 Free ride` (phone)

The bar (`bar-surface`, 390 × 88, two children after the edit) carried two button
instances: `cmp / button-secondary` (`End`, 171 wide at x 16, linked to `05 Summary`)
and `cmp / button-primary` (`Pause`, 171 wide at x 203, linked to `DSN-14 · Paused —
phone free ride`). `End` was a full instance, not a child *inside* one, so `remove()`
took effect — bar children **3 → 2**, no error, no surviving `End` text in the frame.

- Its link went with the shape: page interactions **71 → 70**, **0 dangling**.
- `Pause` untouched at 203/171 → `DSN-14 · Paused — phone free ride` (trailing primary
  slot, as the primary action sits in every other bar of the family).
- **Still open:** the same `End` is on three sibling phone free-ride frames —
  `DSN-02 · Stale — phone free ride`, `DSN-14 · Paused — phone free ride`,
  `DSN-14 · Resuming — phone free ride` (one `bar` each, `label` = `End`). Not removed
  in this run.

## 7. Conversion pilot on `#A7B1C0` — stopped at the pixel gate

`#A7B1C0` is carried by two assets: `color.text.secondary`
(`8adcd522-75af-8031-8009-0e3ef6a07df5`, the role) and `status.info` — the drift in §3.
The pilot bound to the **role** asset, copying `fillColorRefFile = <this file id>`,
`fillColorRefId = <asset id>`, `fillColor` unchanged — the exact field set an existing
bound fill in `05 Summary` (`dot`) carries.

**186 fills** were bound across the five frames (24 / 29 / 66 / 47 / 20) and every one
read back bound in a later call; no other fill changed (40 / 36 / 74 / 86 / 29
non-target fills unchanged in each frame). Re-export and diff
(`ImageChops.difference().getbbox()`, full-res exports, 390 × 844 and 1440 × 900, 1 px
= 1 CSS px):

| Frame | bound | differing px | bbox | px after unbind |
|---|---|---|---|---|
| `04 Workout (gauge)` | 24 | **2,573** | (16, 240, 337, 664) | 2,573 |
| `13 History` | 29 | **1,138** | (38, 781, 241, 813) | 1,138 |
| `L03 Ride` | 66 | **1,952** | (32, 438, 1265, 861) | 1,952 |
| `DSN-10 · Cluster — laptop` | 47 | **0** | — | 0 |
| `05 Summary` | 20 | **1,390** | (28, 482, 366, 728) | 2,198 |

**Four of five frames moved → the stop condition fired.** All 190 fills carrying the
asset ref were unbound (186 converted + 4 that already referenced `color.text.secondary`
on entry — 1 in `DSN-10`, 3 in `05`, indistinguishable from the converted ones) and the
five frames re-exported.

**The difference is glyph re-render, not colour.** Sampled pixels are the frame's
background `#0E1116` before and `#A7B1C0` ink after, at the edges of glyphs; the
tab-bar `⌂` in `13 History` redraws as a different house (open roof → closed rounded
roof), i.e. the character re-resolved to another fallback font once its text layer was
rewritten. Every differing shape lies inside a text bounding box. Exports are
deterministic — two exports of `13 History` after the write differ by **0 px** — so this
is not export noise, and **unbinding does not undo it** (same pixel counts, and `05`
grew to 2,198 when the unbind write re-rendered more of its text).

`DSN-10` is the honest counter-example: 47 bindings including its table text, 0 px. The
mechanism is not "text always moves", it is "some glyphs get a new fallback on
re-layout", so a pixel gate cannot be predicted per frame — only measured.

**State after the stop:** `color.text.secondary` refs 95 (unchanged, pre-existing);
page-wide library refs **236 → 232**, raw `#A7B1C0` **4,966 → 4,970** (the 4 above),
raw fills overall 12,710, frames 134, interactions 70 / 0 dangling.

**Verdict: do not run the ten-value conversion** *(scope: this `fillColorRefId` route —
superseded, see §12: the token route was run and is pixel-neutral)*. The value with the widest reach is
exactly the one whose binding rewrites text, and the rewrite is not revertible through
the plugin — a full pass would leave every text-heavy frame with substituted glyphs and
no undo. If it is still wanted, it needs a font fix first (no text layer may rely on a
fallback glyph) or a widened tolerance that accepts glyph shifts — and it should start
with the shape-only values (`#161B22`, `#0E1116`, `#1F2630`, `#212936`, `#2A3340`),
which carry no text ink.

## 8. Restore attempt on the four moved frames — no font property differs

Measured after the stop. Re-exporting the four frames gives files **byte-identical** to
the post-pilot exports (djb2 `c46bf12a` / `10a1998e` / `ec557c5f` / `7367c8c3`), so the
file holds exactly the state §7 measured; nothing has drifted since.

| Frame | differing px | bbox (frame px) |
|---|---|---|
| `04 Workout (gauge)` | **2,581** | (16, 240, 337, 664) |
| `13 History` | **1,139** | (38, 781, 241, 813) |
| `L03 Ride` | **1,963** | (32, 438, 1265, 861) |
| `05 Summary` | **2,205** | (28, 482, 366, 728) |

Per-shape diff: the changed shapes are exactly the text inside the four containers the
pilot wrote — the tab bar in `13 History` (⌂, ☰, ◎ and the Home/Workouts/Ride labels, not
the active `History` label), the gauge caption/stat block in `04`, the interval table and
cell strip in `L03`, the chart lanes/axes/zones in `05`. Within `04`, the `#F2F5F9` texts
(`block-name` 15/600, `target-value` 32/600) are untouched while every `#A7B1C0` text
moved, so the split follows the fill that was written, not the font.

**No font property differs.** Every text shape in the four frames reports
`fontFamily = fontId = sourcesanspro`; weights `400/600/700`, sizes 11–64,
`letterSpacing 0`, `lineHeight 1.2` — the same values as untouched siblings
(`13 History` `Home` 11/400 = `01 Home` `Home` 11/400; `13 History` `⌂` 17/600 =
`DSN-06 · Ride actions — phone` `⌂` 17/600). Across all 1,461 distinct strings on the
page, **0** disagree on family/weight/size/letter-spacing/line-height.

**Restore attempt is a no-op.** Writing `fontFamily/fontId/fontVariantId/fontWeight/
fontSize/letterSpacing/lineHeight` back onto a clone of `04` (`CADENCE`, 11/400) left the
clone's export byte-identical (`9809b670` before and after). Because the values already
match, a property write changes no pixels. No fill was rebound in this run.

**Residual: the four frames cannot reach 0.** What still differs is glyph
rasterisation, not a property: the ⌂ in `13` re-resolves to a different fallback
(open arch → closed house, max channel delta 170) and the labels differ on glyph edges
only, consistent with the text layers being re-rasterised when rewritten. The old raster
is not addressable through the plugin API — no property carries it. Further edits were
stopped here.

## 9. Last three phone `End` bars removed

`DSN-02 · Stale`, `DSN-14 · Paused` and `DSN-14 · Resuming — phone free ride` each had a
`bar-surface` with three children: `bar-rule`, `cmp / button-secondary` (`End`) and
`cmp / button-primary` (`Pause`). The `End` was a full page-level instance, not a child
*inside* an instance, so `remove()` took effect on each: **bar children 3 → 2**, no
surviving `End` text.

- `Pause` untouched and still in the trailing slot: x 617 / 1031 / 1445, 171 × 56, visible.
- Page interactions **70**, **0 dangling** (the three `End` instances carried none).
- `Pause` still opens the dialog where it was wired: `07 Free ride` → `DSN-14 · Paused`,
  and the dialog's `btn-2` → `DSN-14 · Resuming`. `DSN-02`'s `Pause` has no interaction —
  pre-existing, not added here.
- Frames 134; the four frames of §8 are byte-unchanged.

## 10. Rebuild test on `⌂` — the baseline raster exists in no live layer

**`04 Workout (gauge)` carries no `⌂`.** 39 text shapes: **24 damaged** (`#A7B1C0`, 11–26 px /
400–600: `INTERVAL 6 / 7`, `TARGET · ENFORCED IN ERG`, `W` 26/400, `+15 W · effective FTP 225 W`,
`1`, `NOW`, `AVG`, `POWER`, `HEART RATE`, `CADENCE`, `INTERVAL LEFT`, `WORKOUT LEFT`,
`W`/`bpm`/`rpm`/`min` 13/400, `214`, `138`, `88` 24/600, `SIM`) and 15 untouched (`#F2F5F9`).
Same-string twins exist in untouched frames (`POWER` and `CADENCE` 11/400 in `07 Free ride`), but
none of them is a `⌂`.

The only 17/600 `#A7B1C0` `⌂` sits in `13 History` `tab-home > icon` at (41.8, 780), 20 × 20; three
untouched frames carry the same shape (`DSN-06 · Ride actions — phone`, `… · No rides match`,
`… · Rides filtered`). The rebuild was run there, one string only: cloned `DSN-06 · Ride actions —
phone`'s `icon`, appended it to `13`'s `tab-home`, set xy to (41.8, 8280), hid the original.

- Export 390 × 844: **0 px** against the pre-edit export (same md5 `a6c38d1e…`), **1,139 px,
  bbox (38, 781, 241, 813)** against the baseline — unchanged.
- The twin's live raster is **pixel-identical to the damaged glyph** (20 × 20 icon export, diff
  `None`): both draw the closed house. The baseline's open arch exists only in that PNG.
- Restored (clone `remove()`d, `visible = true`); export md5 identical to pre-edit — no residue.

**Verdict: a rebuild cannot restore these frames.** The open-arch raster is a fallback the renderer
resolved when the baseline was taken and no longer resolves — U+2302 is absent from Source Sans Pro,
so every layer that draws `⌂` today, rewritten or not, gets the same closed house. Copying a twin
inherits exactly the pixels it was meant to replace. Residual stands: **04 2,581 · 13 1,139 ·
L03 1,963 · 05 2,205**. Closing it needs a glyph-edge tolerance, or `⌂` drawn as a path instead of
a text character — not a layer edit.


## 11. Damage vs. artifact — measured against untouched frames (environment unchanged, 0 px)

Same-frame diffs, current export vs the oldest PNG of that frame found anywhere on disk
(`ImageChops`, 1 px = 1 CSS px; `docs/penpot/exports` holds no `01 Home`/`09 Settings` PNG):

| Frame | oldest PNG | age | differing px | bbox |
|---|---|---|---|---|
| `01 Home` (untouched) | `cache/images/img_37d9…` @09:16 | 13.5 h | **0** | — |
| `09 Settings` (untouched) | `img_55d5…` @03:25 | 19.5 h | 862 | (107, 814, 283, 825) — footer copy, `Version 0.1.0 · schema 3 · no telemetry` → `Version 0.1.0` |
| `12 Sync` (nearest to the non-existent `DSN-07 · Sync — phone`) | `img_f210…` @17:59 | 5 h | 225 | (32, 276, 306, 301) — Garmin `Not connected` → `Connected` |
| `04 Workout` | none exists | — | — | — |
| `13 History` | `exports/data03-before-13-history.png` | 8 h | 4,905 | (38, 22, 374, 813) — includes later content edits |
| `L03 Ride` | `exports/regress-before-l03-ride.png` | 8.5 h | 28,391 | (32, 90, 1416, 881) — includes later content edits |
| `05 Summary` | `exports/data08-source-05-summary.png` | 8 h | 3,097 | (28, 31, 366, 807) — includes later content edits |

Against the 22:40 baseline (taken minutes before the writes, no content edited in between)
the four disputed frames are **04 2,581 · 13 1,139 · L03 1,963 · 05 2,205**, all inside text boxes.

**Verdict: damage, not environment.** The renderer is bit-stable — `01 Home` is pixel-identical
to its 13.5-hour-old export across many runs, and the two other untouched frames' deltas are
copy edits at the exact strings changed, not glyph drift. The four frames changed at the moment
of the write and stay changed. It is still not a property change: all five live `⌂` layers draw
the same closed house (the four 17/600 ones byte-identical, md5 `83c2aad0f9`, 0 px apart), so the
current rendering is internally consistent — the open-arch raster exists only in the pre-pilot
PNG and no live layer reproduces it, which is why no edit or twin restores it.

## 12. Correction (2026-12-13) — a theme switch *is* a live reference

The §2/§5 conclusion is right about one thing and wrong about another:

- **Right:** editing a token **value** inside the active set does not rewrite fills
  that were already applied. That is a value write, and no re-resolution happens.
- **Wrong:** "tokens are not a live reference in this build". Switching the **theme**
  rewrites the painted fill of every token-bound shape to the same-named token of the
  newly active set — deterministically, and the new hex is on the canvas at the next
  read. Measured on `color.text.secondary`: `#A7B1C0` under `Dark`, `#5A6472` under
  `Light`, back and forth without drift.
- **Also wrong:** that binding damages text. `applyToken(tok, ['fill'])` on 512 fills
  of `01 Home` — 16 text layers among them — left the export byte-identical
  (`ImageChops` bbox `None`, 0 differing pixels). The glyph substitution in §7 came
  from writing `fillColorRefId` on the fill, a different write path; a token bind
  does not touch the text layer's font resolution.

Consequence: **convert in `Dark`** (dark values = shipped values, so the bind is
invisible), then `Light` is one theme switch, not a second set of frames. The
conversion ran that way over 164 roots in 17 blocks: 7,829 fills written, 0 dangling,
0 shapes moved, `01 Home` pixel-identical. Palettes, contrast numbers and the switch
procedure are in `themes.md`.

Two open ends from this run: the tab was suspended while the light-mode exports were
being taken (§3 evidence missing), and the `zone` family was only partly bound (232 of
1,467 fills) because `applyToken` rejected some shapes with `Value not valid: Field 0
is invalid: Empty field` — the values are identical in both themes, so nothing renders
differently.


## 13. Token export (2026-12-16) — count read, naming scheme, component mapping

Machine-readable export: **`docs/design-system/tokens.json`** (schema
`statsbiker.design-system.tokens/1.0`), checked by **`scripts/check-tokens.py`**.
Read-only pass through the plugin API (`penpot.library.local.tokens`) against **V01.1**;
no canvas writes, no export.

### 13.1 Count read — 93 tokens, not 67

The 2026-12-12 figure in §1 (`core` 25, `zone` 8, `theme.dark` 17, `theme.light` 17 = 67)
is stale. The live catalog today:

| Set | Tokens | Composition |
|---|---|---|
| `core` | 25 | `fontSizes` 11 (`type.*`), `spacing` 9 (`space.*`), `borderRadius` 5 (`radius.*`) |
| `zone` | 8 | `color` 8 (`zone.1`…`zone.7`, `zone.ss`) |
| `theme.dark` | 30 | `color` 29 (`color.*` 17, `zone.z*` 8, `scrim`, `series.power/hr/target`) + `opacity` 1 (`opacity.scrim`) |
| `theme.light` | 30 | same 30 names as `theme.dark`, light values |
| **Total** | **93** | `color` 66 · `fontSizes` 11 · `spacing` 9 · `borderRadius` 5 · `opacity` 2 |

**63 distinct names**; the 30 theme-scoped names exist in both `theme.dark` and `theme.light`
(that is why 63 names make 93 token entries). Themes, both group `Colour scheme`:

- `Dark` = `core` + `zone` + `theme.dark`
- `Light` = `core` + `zone` + `theme.light`

Set activity at the time of the read: `core`, `zone` and `theme.dark` active, `theme.light`
inactive, and both `TokenTheme` objects answered `active: false` — the active palette is
therefore Dark (a custom set selection, not a toggled theme object). Activity is session
state and is **not** part of `tokens.json`.

The same 93-token read is what `docs/design-system/component-contract.json` cites in its
`sources.tokens` line; the 67-token line in §1 stays as history, this section is the correction.

### 13.2 What `tokens.json` holds

| Key | Content |
|---|---|
| `schema`, `generatedAt`, `file` | contract id, date of the live read, Penpot file name (`V01.1`) |
| `tokenCount`, `countsBySet` | 93 and the four per-set counts above |
| `themes[]` | `{name, group, sets[]}` — the set membership that makes a theme; `sets` is sorted |
| `sets.<set>.tokens.<name>` | `{type, value}` per token: the Penpot token **type** and the **authored** value (`token.value`, not `resolvedValue`, which only answers for the active theme) |
| `resolved.<Theme>.<name>` | derived per-theme view: `name -> value` over that theme's sets. 63 names per theme; this is the half code consumes (CSS variables / theme map) |

Identity of a token is **`(set, name)`**. Penpot's internal token ids are deliberately not
exported — code keys on names, and an id that changes on re-import must not read as drift.
Values are strings exactly as Penpot stores them (`"11"`, `"#5B8CFF"`, `"0.6"`).

### 13.3 Naming scheme

Names are dotted paths, `<family>.<segment>[.<segment>]`. In Penpot a name is a path, so a
token cannot be both a token and a prefix of another (`type.body` vs `type.body.small`
collides and is rejected) — new names are leaves, never prefixes. The first segment is the
family; the rest is the role.

| Family | Set(s) | Penpot type | Count | Names |
|---|---|---|---|---|
| `type.*` | `core` | `fontSizes` | 11 | `type.body` 15 · `type.caption` 11 · `type.display.metric` 64 · `type.label` 12 · `type.metric.large` 44 · `type.metric.medium` 32 · `type.notice` 14 · `type.small` 13 · `type.table` 13 · `type.title.screen` 24 · `type.title.section` 18 |
| `space.<n>` | `core` | `spacing` | 9 | `space.0` 0 · `space.1` 4 · `space.2` 8 · `space.3` 12 · `space.4` 16 · `space.5` 24 · `space.6` 32 · `space.7` 48 · `space.8` 64 (index 0–8, ascending scale) |
| `radius.*` | `core` | `borderRadius` | 5 | `radius.lg` 12 · `radius.md` 8 · `radius.none` 0 · `radius.pill` 999 · `radius.sm` 4 |
| `color.bg.*` | both theme sets | `color` | 4 | `color.bg.canvas` · `color.bg.surface` · `color.bg.raised` · `color.bg.subtle` |
| `color.border.*` | both theme sets | `color` | 2 | `color.border.subtle` · `color.border.strong` |
| `color.text.*` | both theme sets | `color` | 4 | `color.text.primary` · `color.text.secondary` · `color.text.disabled` · `color.text.inverse` |
| `color.accent.*` | both theme sets | `color` | 2 | `color.accent.brand` · `color.accent.on-brand` |
| `color.status.*` | both theme sets | `color` | 4 | `color.status.success` · `color.status.warning` · `color.status.danger` · `color.status.info` |
| `color.focus.*` | both theme sets | `color` | 1 | `color.focus.ring` |
| `zone.<n>` (shared) | `zone` | `color` | 8 | `zone.1`…`zone.7`, `zone.ss` — one value for both themes |
| `zone.z<n>` (theme-scoped) | both theme sets | `color` | 8 | `zone.z1`…`zone.z7`, `zone.zss` — light ramp differs |
| `series.*` | both theme sets | `color` | 3 | `series.power` · `series.hr` · `series.target` |
| `scrim` | both theme sets | `color` | 1 | bare name, no family segment (naming gap, kept as authored) |
| `opacity.scrim` | both theme sets | `opacity` | 1 | `0.6` dark · `0.55` light |

Rules that follow from the read:

- **Role tokens are theme-scoped, scale tokens are shared.** Every `color.*`, `zone.z*`,
  `series.*`, `scrim` and `opacity.scrim` name exists in both theme sets with the same
  spelling; `core` and `zone` are shared by both themes through set membership.
  A theme-scoped name present in only one theme set is a defect — the other theme
  resolves it to nothing (the check script fails on the theme set lists).
- **The shared `zone` set duplicates the theme ramp under a different spelling.**
  `zone.1`…`zone.ss` (shared set) and `zone.z1`…`zone.zss` (both theme sets) hold the same
  dark values; only the `zone.z*` names carry a light value. The theme-scoped names are the
  ones actually bound (see 13.5); the 8 shared `zone.*` tokens are referenced by no master
  and no shape — a rename candidate for the operator, not changed in this pass.
- **Painted but unbound (theme-pair tokens with 0 shape references):** `color.focus.ring`,
  `scrim`, `series.target`. `color.focus.ring` matches the raw stroke in `cmp / focus-ring`
  (recorded in the component contract's gaps).

### 13.4 Token → component mapping (library masters)

Of the 63 distinct token names (93 entries), **17 names** are referenced inside the 67 library masters
(`shape.tokens` anywhere in the master tree, from `component-contract.json`):

| Token | Masters | Bound shapes (channels, whole page) | Masters by design name |
|---|---|---|---|
| `color.text.secondary` | 59 | 5550 (fill 5509, strokeColor 41) | `cmp / screen-header`, `cmp / screen-header-phone`, `cmp / nav-rail`, `cmp / laptop-shell`, `cmp / tab-bar`, `cmp / menu`, `cmp / segmented`, `segmented-3`, `switch`, `cmp / stepper`, `cmp / stepper-row`, `cmp / stepper-wide`, `cmp / chip-status`, `cmp / sync-state-chip`, `cmp / device-chip`, `cmp / interval-chip`, `cmp / notice-badge`, `cmp / notice-row`, `cmp / notice-card`, `cmp / notice-dialog`, `cmp / dialog`, `cmp / dialog — warning`, `cmp / dialog — danger`, `cmp / dialog — form`, `cmp / dialog-shell`, `cmp / sheet`, `cmp / sheet-shell`, `cmp / detail-panel`, `cmp / chart-panel`, `cmp / empty-state`, `cmp / statement-block`, `cmp / list-tile`, `cmp / pref-row`, `cmp / pref-row-phone`, `cmp / pref-row-wide`, `cmp / toggle-row`, `cmp / queue-row`, `cmp / perm-row`, `cmp / permission-row`, `cmp / hr-zone-row`, `cmp / zone-row`, `cmp / zone-legend-item`, `cmp / log-row`, `cmp / log-row-wide`, `cmp / cap-row-wide`, `cmp / device-row`, `cmp / device-row-tile`, `cmp / device-table-row`, `cmp / device-table-row-wide`, `cmp / section-label`, `cmp / cluster-block`, `cmp / cluster-row-phone`, `cmp / cluster-row-wide`, `cmp / stat-power`, `cmp / stat-target`, `cmp / stat-trio`, `cmp / current`, `cmp / overview`, `cmp / session-strip` |
| `color.text.primary` | 49 | 2086 (fill 2033, strokeColor 53) | `cmp / screen-header`, `cmp / screen-header-phone`, `cmp / laptop-shell`, `cmp / ride-topbar`, `cmp / bottom-bar-2`, `cmp / bottom-bar-3`, `cmp / button-secondary`, `switch`, `cmp / stepper`, `cmp / stepper-row`, `cmp / stepper-wide`, `cmp / notice-row`, `cmp / notice-card`, `cmp / notice-dialog`, `cmp / dialog`, `cmp / dialog — warning`, `cmp / dialog — danger`, `cmp / dialog — form`, `cmp / dialog-shell`, `cmp / sheet`, `cmp / sheet-shell`, `cmp / detail-panel`, `cmp / empty-state`, `cmp / list-tile`, `cmp / pref-row`, `cmp / pref-row-phone`, `cmp / pref-row-wide`, `cmp / toggle-row`, `cmp / queue-row`, `cmp / perm-row`, `cmp / permission-row`, `cmp / hr-zone-row`, `cmp / zone-row`, `cmp / log-row`, `cmp / log-row-wide`, `cmp / cap-row-wide`, `cmp / device-row`, `cmp / device-row-tile`, `cmp / device-table-row`, `cmp / device-table-row-wide`, `cmp / cluster-block`, `cmp / cluster-row-phone`, `cmp / cluster-row-wide`, `cmp / stat-power`, `cmp / stat-target`, `cmp / stat-trio`, `cmp / current`, `cmp / overview`, `cmp / session-strip` |
| `color.border.subtle` | 36 | 1422 (fill 1283, strokeColor 139) | `cmp / screen-header`, `cmp / nav-rail`, `cmp / laptop-shell`, `cmp / ride-topbar`, `cmp / tab-bar`, `cmp / bottom-bar-2`, `cmp / bottom-bar-3`, `cmp / segmented`, `cmp / interval-chip`, `cmp / link-score`, `cmp / notice-dialog`, `cmp / dialog`, `cmp / dialog — form`, `cmp / dialog-shell`, `cmp / sheet`, `cmp / sheet-shell`, `cmp / detail-panel`, `cmp / chart-panel`, `cmp / statement-block`, `cmp / pref-row`, `cmp / pref-row-wide`, `cmp / queue-row`, `cmp / perm-row`, `cmp / zone-row`, `cmp / log-row`, `cmp / log-row-wide`, `cmp / cap-row-wide`, `cmp / device-row`, `cmp / device-row-tile`, `cmp / device-table-row`, `cmp / device-table-row-wide`, `cmp / cluster-block`, `cmp / cluster-row-phone`, `cmp / cluster-row-wide`, `cmp / current`, `cmp / session-strip` |
| `color.accent.brand` | 22 | 671 (fill 652, strokeColor 19) | `cmp / nav-rail`, `cmp / laptop-shell`, `cmp / tab-bar`, `cmp / bottom-bar-2`, `cmp / bottom-bar-3`, `cmp / button-primary`, `cmp / segmented`, `segmented-3`, `switch`, `cmp / sync-state-chip`, `cmp / notice-row`, `cmp / notice-card`, `cmp / notice-dialog`, `cmp / dialog`, `cmp / dialog — form`, `cmp / dialog-shell`, `cmp / sheet`, `cmp / sheet-shell`, `cmp / empty-state`, `cmp / device-row`, `cmp / device-row-tile`, `cmp / current` |
| `color.status.success` | 19 | 872 (fill 856, strokeColor 16) | `cmp / nav-rail`, `cmp / laptop-shell`, `cmp / sync-state-chip`, `cmp / device-chip`, `cmp / link-score`, `cmp / notice-badge`, `cmp / notice-row`, `cmp / notice-card`, `cmp / detail-panel`, `cmp / list-tile`, `cmp / perm-row`, `cmp / cap-row-wide`, `cmp / device-row`, `cmp / device-row-tile`, `cmp / device-table-row`, `cmp / device-table-row-wide`, `cmp / cluster-block`, `cmp / cluster-row-wide`, `cmp / stat-power` |
| `color.bg.raised` | 18 | 236 (fill 236) | `cmp / stepper-row`, `cmp / chip-status`, `cmp / sync-state-chip`, `cmp / interval-chip`, `cmp / notice-badge`, `cmp / notice-card`, `cmp / notice-dialog`, `cmp / dialog`, `cmp / dialog — warning`, `cmp / dialog — danger`, `cmp / dialog — form`, `cmp / dialog-shell`, `cmp / sheet`, `cmp / detail-panel`, `cmp / queue-row`, `cmp / perm-row`, `cmp / cluster-block`, `cmp / current` |
| `color.accent.on-brand` | 15 | 253 (fill 253) | `cmp / bottom-bar-2`, `cmp / bottom-bar-3`, `cmp / button-primary`, `cmp / segmented`, `segmented-3`, `cmp / notice-card`, `cmp / notice-dialog`, `cmp / dialog`, `cmp / dialog — warning`, `cmp / dialog — danger`, `cmp / dialog — form`, `cmp / dialog-shell`, `cmp / sheet`, `cmp / sheet-shell`, `cmp / permission-row` |
| `color.bg.surface` | 15 | 428 (fill 428) | `cmp / screen-header`, `cmp / nav-rail`, `cmp / laptop-shell`, `cmp / ride-topbar`, `cmp / tab-bar`, `cmp / bottom-bar-2`, `cmp / bottom-bar-3`, `cmp / segmented`, `segmented-3`, `cmp / dialog — form`, `cmp / sheet`, `cmp / sheet-shell`, `cmp / detail-panel`, `cmp / chart-panel`, `cmp / list-tile` |
| `color.border.strong` | 11 | 313 (fill 148, strokeColor 165) | `cmp / bottom-bar-2`, `cmp / bottom-bar-3`, `cmp / button-secondary`, `cmp / stepper`, `cmp / stepper-wide`, `cmp / notice-dialog`, `cmp / dialog — form`, `cmp / dialog-shell`, `cmp / sheet`, `cmp / detail-panel`, `cmp / permission-row` |
| `color.status.danger` | 8 | 108 (fill 94, strokeColor 14) | `cmp / sync-state-chip`, `cmp / link-score`, `cmp / notice-badge`, `cmp / notice-row`, `cmp / notice-card`, `cmp / dialog — danger`, `cmp / detail-panel`, `cmp / permission-row` |
| `color.status.warning` | 8 | 201 (fill 165, strokeColor 36) | `cmp / sync-state-chip`, `cmp / link-score`, `cmp / notice-badge`, `cmp / notice-row`, `cmp / notice-card`, `cmp / notice-dialog`, `cmp / dialog — warning`, `cmp / dialog-shell` |
| `color.bg.subtle` | 6 | 137 (fill 137) | `cmp / nav-rail`, `cmp / laptop-shell`, `switch`, `cmp / notice-card`, `cmp / toggle-row`, `cmp / zone-row` |
| `color.bg.canvas` | 4 | 275 (fill 275) | `cmp / notice-badge`, `cmp / notice-dialog`, `cmp / dialog-shell`, `cmp / permission-row` |
| `color.text.disabled` | 3 | 461 (fill 461) | `cmp / dialog — form`, `cmp / cluster-block`, `cmp / cluster-row-wide` |
| `zone.z1` | 3 | 229 (fill 229) | `cmp / zone-row`, `cmp / zone-legend-item`, `cmp / overview` |
| `zone.z3` | 3 | 501 (fill 501) | `cmp / stat-target`, `cmp / current`, `cmp / overview` |
| `zone.z2` | 1 | 375 (fill 375) | `cmp / overview` |

Two masters reference no token at all: `cmp / focus-ring` and `cmp / scale-stepper` — the
two zero-token masters named in the contract. Per-component lists (a master's full token
set, variant families, overridable text) live in `docs/design-system/component-contract.md`
and `.json`.

### 13.5 Token usage on the page (bound shapes)

Live census over all 170 page roots, 19088 shapes (instances
and their children included): **27 token names bound**, 14,656 shape-channel bindings
(`fill`, `strokeColor`, `opacity` are the channels `shape.tokens` exposes). Bindings appear
both inside masters and on hand-built frame shapes; the 17 master-referenced names above
are a subset of the 27.

Bound on frames but referenced by no library master (10):

| Token | Shapes | Channels |
|---|---|---|
| `color.status.info` | 56 | fill 56 |
| `color.text.inverse` | 3 | fill 3 |
| `opacity.scrim` | 27 | opacity 27 |
| `series.hr` | 30 | strokeColor 30 |
| `series.power` | 30 | strokeColor 30 |
| `zone.z4` | 164 | fill 164 |
| `zone.z5` | 17 | fill 17 |
| `zone.z6` | 199 | fill 199 |
| `zone.z7` | 7 | fill 7 |
| `zone.zss` | 5 | fill 5 |

The census covers painted channels only: `core` tokens (`type.*`, `space.*`, `radius.*`) are
sizes/spacing/radius and never appear in `shape.tokens`, which is not evidence of disuse.

### 13.6 Drift check

```bash
python3 scripts/check-tokens.py              # re-read Penpot, compare with tokens.json
python3 scripts/check-tokens.py --write      # regenerate tokens.json after a reviewed change
python3 scripts/check-tokens.py --dump-live live.json   # save the raw catalog read
python3 scripts/check-tokens.py --from-dump live.json   # compare offline (CI, no plugin tab)
python3 scripts/check-tokens.py --print-probe           # print the JS sent to execute_code
```

The script speaks MCP JSON-RPC to the Penpot server itself (`initialize` + `tools/call
execute_code` on the `penpot:` URL from config, or `--mcp-url` / `$PENPOT_MCP_URL`; the
user token in the URL is never printed). One read per run, no retry loop. Exit codes:
**0** match, **1** drift, **2** transport failure (no comparison made).

Drift classes, each with its own message prefix:

- `missing` — token or set in `tokens.json`, absent in Penpot (deleted or renamed in the file)
- `added` — token or set in Penpot, absent in `tokens.json` (new, or renamed in the file)
- `changed` — same name, different `value` or different `type`
- `theme` — theme list, group or set membership differs
- `resolved` — the derived per-theme view disagrees with the live sets (the code-facing half
  of the file drifted even though the sets still match)
- `count` / `file` — `tokenCount`, `countsBySet` or `file` no longer match the sets they describe

A rename shows up as a `missing` + `added` pair on the same set, which is the intended
signal: the script never guesses that two names are the same token.

Proven this run: 0 drift against the live V01.1 read (93 tokens, 4 sets, 2 themes); five
mutated copies (changed value, renamed token, deleted token, changed type, tampered
`resolved`) each exited 1 with the expected single cause; an unreachable endpoint exited 2.
