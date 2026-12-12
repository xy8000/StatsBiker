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
- **Not done in this run:** any frame conversion, any theme activation, any change
  to a production colour asset.
