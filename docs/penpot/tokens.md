# Tokens and library colours in the Penpot file

Measured 2026-12-12 against **V01** (`00e9f26f-4723-80b4-8009-1257d78cb557`), page
`Page 1`, 134 frames. Exploration only: no frame was converted.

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
(Possibly a reopen/render resolves it; not observed here.)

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
  re-resolution of fills after a token value edit in-session.
- **Blocked:** no theme is active, so `resolvedValue` is `null` for every token;
  activate `Dark` before relying on theme switching.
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

**Verdict: do not run the ten-value conversion.** The value with the widest reach is
exactly the one whose binding rewrites text, and the rewrite is not revertible through
the plugin — a full pass would leave every text-heavy frame with substituted glyphs and
no undo. If it is still wanted, it needs a font fix first (no text layer may rely on a
fallback glyph) or a widened tolerance that accepts glyph shifts — and it should start
with the shape-only values (`#161B22`, `#0E1116`, `#1F2630`, `#212936`, `#2A3340`),
which carry no text ink.
