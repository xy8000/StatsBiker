# Penpot tool gaps — verdicts for seven blocked behaviours

Scope: our instance reports **2.18.7**; newest stable is **2.20.0** (2026-12-03). Checks are against
the plugin API we script through MCP and Penpot's docs, changelog and issue tracker, not the UI alone.

## 1. No slot in a component
**Verdict: absent.** There is no slot primitive, and a component copy cannot accept new children. The
conclusion that a dialog master cannot host a nested `segmented` control is too strong: the master can
contain a nested component copy, and each dialog copy can swap that copy or switch its variant. Only
arbitrary insertion is blocked.
**Evidence**
- `penpot/penpot#11710`, "Component slots", opened 2026-09-15, open, label `internal`: "I want to
  define container components that include a specific placeholder area (slot) where users can swap
  predefined content components". The primitive is not in 2.20.0.
- `penpot/penpot#4631`, "permit to add objects into a instanced component", opened 2024-05-26, open:
  "When I instantiate the component, I'm not able to add items … The only solution is to detach the
  component".
**Workaround.** Put the `segmented` instance in the master at build time; in each dialog copy call
`nested.swapComponent(other)` or `nested.switchVariant(pos, value)`. `detach()` only for arbitrary,
non-component body content.

## 2. No instance swap
**Verdict: present-but-misused.** `ShapeBase.swapComponent(component: LibraryComponent)` exists in
2.18.7, keeps overrides where possible, and is the documented equivalent of the UI action.
**Evidence**
- `plugins/libs/plugin-types/index.d.ts` at tag `2.18.7`, line 3968: "Swaps the component instance for
  another component, keeping the overrides when possible. Similar to the 'swap component' action on
  the Penpot interface. The current shape must be a component copy instance."
- Penpot Help, Components, "Swap components": "Penpot allows you to easily substitute component copies
  with other component copies. Select a component copy. You can not swap main components."
**Workaround.** `copy.swapComponent(target)`, then set width/height once because the two masters differ
(176 × 40 vs 116 × 36). Overrides survive where names match; `resetOverrides()` clears the rest.

## 3. No text metrics
**Verdict: present-but-misused.** `Text.textBounds` is the tight ink box of the text, in page
coordinates, and has been in the plugin types since at least 2.17. It is not a line box. Cap height is
not a named property, but it is measurable from the same box.
**Evidence**
- `index.d.ts` at `2.18.7`, line 4328: "Return the bounding box for the text as a (x, y, width,
  height) rectangle. This is the box that covers the text even if it overflows its selection
  rectangle."
- `render-wasm/src/shapes/text.rs` at `2.18.7`, lines 1560–1605: bounds are built from Skia
  `get_rects_for_range(start..end, RectHeightStyle::Tight, RectWidthStyle::Tight)` — tight glyph
  rectangles, not the layout line box.
**Workaround.** Use `textBounds.y + textBounds.height / 2` for an all-caps label. For mixed case, read
`textBounds.height` of an `H`-only probe in the same font/size and centre on
`textBounds.y + probeHeight / 2`; the probe or the font's OS/2 `capHeight` is still needed. The
existing `0.55 × fontSize` rule in `master-gaps.md` is a fudge on top of this metric; drop it.

## 4. No per-shape dash array
**Verdict: partly-true.** The UI has had per-shape dash and gap since 2.17.0, so "only a ~6/6 preset"
is wrong. The plugin API still exposes only `strokeStyle: 'dashed'` with no dash/gap fields, so our
MCP automation cannot set 6 on / 4 off.
**Evidence**
- `CHANGES.md`, 2.17.0: "Add dashed stroke customization with dash and gap inputs" (#3881).
- Penpot Help, Color and Strokes: "When the style is set to dashed, two extra fields appear to control
  the dash and gap length in pixels."
- `Stroke` in `index.d.ts` (2.18.7 and current `develop`) has `strokeStyle?: 'solid' | 'dotted' |
  'dashed' | 'mixed' | 'none' | 'svg'` and no dash-array property.
**Workaround.** Set dash/gap once per shape in the UI; for scripted output, draw individual segments or
import an SVG path with `stroke-dasharray`. 2.19.0 fixes dashed strokes losing their properties on a
colour change.

## 5. No "where is this used"
**Verdict: absent.** There is no reverse-usage index in the UI or API: Components documents how to find
a main from a copy, not copies from a main, and neither `LibraryComponent` nor `Page` exposes a usage
query. `Page.findShapes` filters only `name`, `nameLike` and `type`.
**Evidence**
- Penpot Help, Components: the lookup sections are "Find main components" and "Show main component";
  there is no "used in" section.
- Plugin reference `Page.findShapes(criteria)` accepts `name`, `nameLike`, `type` only; the
  `LibraryComponent` interface has no usage member. The 2.19.0 component additions are `duplicate()`,
  `restore()`, `remove()` and `annotation`, not lookup.
**Workaround.** One scripted pass: iterate `penpot.currentFile.pages`, recurse `page.root.children`,
collect `shape.component()?.id`, and collect `page.flows` / `shape.interactions` destinations. Cache
the result before deleting; no need to query flows one at a time.

## 6. No diff on the file
**Verdict: absent.** Version history can preview and restore a state; it cannot compare two states.
The Actions panel lists item-level changes for the current browser session, a change log, not a diff.
Exported images are therefore not the only evidence, but there is no element/property diff.
**Evidence**
- `penpot/penpot#12211`, "Version control: Compare a branch with main", opened 2026-10-08, open, label
  `IOP VC Preview`: "Version history lets you restore an earlier state, but not see the difference
  between two states."
- Penpot Help, Workspace basics, "File history versions": History supports preview, restore, pin and
  autosave; Actions shows "New, Modified, Deleted" items and reverts one action. Neither describes a
  comparison view.
**Workaround.** Pin a version before a pass, preview it in view-only mode next to the current file, and
use Actions for the list of touched layers. For a machine diff, export the two `.penpot` files and
compare their JSON objects by id.

## 7. Asymmetry: master descendant removable, instance descendant only hidden
**Verdict: partly-true.** The add/remove asymmetry is real: a master is structurally editable, a copy
is not. "Only hidden" is wrong — an existing child of a copy can be moved, overridden, swapped (if it
is a component copy) or have its variant switched; `detach()` is the escape hatch for a structural edit.
**Evidence**
- Community answer, 2024-09-23: "What you can't do is to add or remove layers to a component instance.
  But you may modify existing ones as you wish, including their position."
- `penpot/penpot#4631` (2024-05-26, open) confirms adding is blocked and detaching is the only
  workaround for arbitrary content.
**Workaround.** Override, hide, move or swap the existing child; call `detach()` only when the structure
itself must change, and accept that the copy becomes a plain group.

## What we should change in our own rules
- Replace "no instance swap" with `copy.swapComponent(target)`; keep a resize/override step, never
  delete and re-insert.
- Replace the `textBounds.y + 0.55 × fontSize` rule with a direct `textBounds` measurement; use an
  `H` probe for cap height and stop exporting PNGs to find ink.
- Treat dash/gap as a UI-only capability: "6 on / 4 off" is possible in the editor, not through the
  plugin `Stroke`; do not encode it as a preset limitation.
- A master may contain nested component copies and variants; "cannot host a nested segmented control"
  is false. Only arbitrary layer insertion is blocked.
- Copies are not hide-only: move, override, swap or switch variant the existing child; `detach()` only
  for structural change.

## Version drift: 2.18.7 vs 2.20.0
Newest stable: **2.20.0**, 2026-12-03. **2.21.0** is present only in `develop` (bullet lists,
auto-link libraries) and is not a released target.

| Version | Date | Relevant addition or fix | Closes a gap? |
| --- | --- | --- | --- |
| 2.19.0 | 2026-10-28 | Per-side stroke widths; component management in the plugin API (`duplicate`, `restore`, `remove`, `annotation`); dashed strokes keep their properties on colour change; token library sync | No; helps claim 4 reliability |
| 2.20.0 | 2026-12-03 | MCP multi-file and dashboard access; `execute_code` waits for the save; text boxes in component copies keep their size and are not clipped after sync; nested swapped-copy save fixes; WebGL default for new accounts | No; removes copy/text bugs behind claims 1, 3 and 7 |
| 2.21.0 | unreleased | Bullet lists, library auto-link on import | No |

None of the seven is closed by upgrading. The capability gaps (slots, reverse usage, diff) are still
open requests; the version drift is reliability around copies, text and dashed strokes.

## Sources
All accessed 2026-12-12.

- https://github.com/penpot/penpot/issues/11710 — Component slots, opened 2026-09-15, open.
- https://github.com/penpot/penpot/issues/4631 — permit adding objects to an instance, opened 2024-05-26, open.
- https://community.penpot.app/t/moving-nested-elements-in-a-component-instance/6625 — answer 2024-09-23.
- https://github.com/penpot/penpot/blob/2.18.7/plugins/libs/plugin-types/index.d.ts#L3968 — `swapComponent`.
- https://github.com/penpot/penpot/blob/2.18.7/plugins/libs/plugin-types/index.d.ts#L4328 — `textBounds`.
- https://github.com/penpot/penpot/blob/2.18.7/render-wasm/src/shapes/text.rs#L1560 — tight glyph rects.
- https://github.com/penpot/penpot/blob/develop/CHANGES.md#L699 — 2.17.0 dash/gap entry.
- https://help.penpot.app/user-guide/designing/color-stroke/ — dash and gap fields.
- https://help.penpot.app/user-guide/design-systems/components/ — swap components; no usage view.
- https://doc.plugins.penpot.app/interfaces/ShapeBase.html — `swapComponent`, `detach`, `remove`.
- https://doc.plugins.penpot.app/interfaces/Page.html — `findShapes` criteria.
- https://doc.plugins.penpot.app/interfaces/LibraryComponent.html — no usage member.
- https://help.penpot.app/user-guide/designing/workspace-basics/ — History and Actions panels.
- https://github.com/penpot/penpot/issues/12211 — compare versions, opened 2026-10-08, open.
- https://penpot.app/release-notes/2-19-is-this-it — 2.19.0, 2026-10-28.
- https://penpot.app/release-notes/2-20-harder-better-faster-stronger — 2.20.0, 2026-12-03.
- https://penpot.app/release-notes/2-17-the-universal — 2.17.0, 2026-07-08.
