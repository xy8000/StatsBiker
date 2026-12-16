# Component-to-code contract — StatsBiker design system

Read from the live Penpot file **V01.1** (`3e19deda-22d3-8124-8009-17052fda469b`), page `Page 1`, board `COMPONENTS`, on 2026-12-16 through the plugin API. No canvas writes, no export. Machine-readable twin: [`component-contract.json`](component-contract.json).

## What is in the file

- **67 library components** = **55 single masters** + **12 variant families**. The 12 families hold **36 variant master boards**, so the board carries **91 master boards** in total.
- `COMPONENTS` children: **75** = 55 single masters + 12 variant container boards + 7 `caption / …` strips + 1 `Text` layer. The caption strips and `Text` are annotations, not components.
- **64 of 67** components are used by at least one frame; **3 have 0 instances** (`cmp / tab-bar`, `cmp / session-strip`, `cmp / notice-card`). Total instance shapes on the 170 page roots: **9791** (nested copies included).
- **65 of 67** masters reference at least one design token; **2 reference none** (`cmp / scale-stepper`, `cmp / focus-ring`, both raw hex). Distinct tokens referenced by masters: **17**.
- **63 of 67** masters map to at least one requirement ID from `docs/requirements.md`; **4 map to none** (see *Gaps*).

> The task estimate said "about 44 masters". The file holds 67 components (55 single + 12 variant families over 36 variant boards) - the 2026-12-07 count of 24 masters and the 2026-12-12 sweep of 52 were both superseded by the dialog rebuild, the variant families and the shell/row masters added through 2026-12-15. This document uses the count read: 67.

## Vocabulary

Terms follow `docs/requirements.md`; the file's `cmp / …` names are the design names, the `codeName` is the proposed code component name.

| Term (requirements) | Masters in the file | Proposed code components |
|---|---|---|
| screen header | `cmp / screen-header`, `cmp / screen-header-phone`, `cmp / ride-topbar` | `ScreenHeader`, `ScreenHeaderPhone`, `RideTopbar` |
| nav rail | `cmp / nav-rail` | `NavRail` |
| bottom bar | `cmp / bottom-bar-2`, `cmp / bottom-bar-3` | `BottomBarTwoAction`, `BottomBarThreeAction` |
| tab bar | `cmp / tab-bar` | `TabBar` |
| dialog | `cmp / dialog`, `cmp / dialog — warning`, `cmp / dialog — danger`, `cmp / dialog — form`, `cmp / dialog-shell`, `cmp / notice-dialog` | `Dialog`, `DialogWarning`, `DialogDanger`, `DialogForm`, `DialogShell`, `NoticeDialog` |
| sheet | `cmp / sheet`, `cmp / sheet-shell` | `Sheet`, `SheetShell` |
| list tile | `cmp / list-tile` | `ListTile` |
| segmented control | `cmp / segmented`, `segmented-3` | `SegmentedControl`, `SegmentedControlThree` |
| stepper / scale stepper | `cmp / stepper`, `cmp / stepper-row`, `cmp / stepper-wide`, `cmp / scale-stepper` | `Stepper`, `StepperRow`, `StepperWide`, `ScaleStepper` |
| chip | `cmp / chip-status`, `cmp / sync-state-chip`, `cmp / device-chip`, `cmp / interval-chip`, `cmp / link-score` | `StatusChip`, `SyncStateChip`, `DeviceChip`, `Chip`, `LinkScore` |
| notice | `cmp / notice-row`, `cmp / notice-card`, `cmp / notice-badge`, `cmp / notice-dialog` | `Notice`, `NoticeCard`, `NoticeBadge`, `NoticeDialog` |
| list / preference / permission rows | `cmp / pref-row`, `cmp / pref-row-phone`, `cmp / pref-row-wide`, `cmp / toggle-row`, `cmp / queue-row`, `cmp / perm-row`, `cmp / permission-row`, `cmp / hr-zone-row`, `cmp / zone-row` | `PrefRow`, `PrefRowPhone`, `PrefRowWide`, `ToggleRow`, `QueueRow`, `PermissionRowPhone`, `PermissionRowLaptop`, `HrZoneRow`, `ZoneRow` |
| local cluster | `cmp / cluster-block`, `cmp / cluster-row-phone`, `cmp / cluster-row-wide` | `ClusterBlock`, `ClusterRowPhone`, `ClusterRowWide` |

Notes on the vocabulary: **scale** is always the Skalierung value (% FTP, WKT-29); the control is `ScaleStepper`. **local cluster** / **cluster** — never "server": the product is peer-to-peer with no server (PLT-06). DSN-11 … DSN-15 are frame families in `docs/penpot/`, not requirement IDs, and appear here only as notes.

## How each record is written

- **Design name** — exactly the library name in the file: `cmp / <name>`, or the bare name when the library path is empty (`switch`, `segmented-3`).
- **Kind / box** — single master or variant family; base master box (width × height in px).
- **Variants and states** — the variant property and every value whose main instance exists in the file; a single master has the one state `default`.
- **Overridable text** — every text layer of the master: layer path, sample copy, fontSize/fontWeight, and `hidden` when it ships `visible = false`. Any of these can be overridden per instance in Penpot; they are the candidate props of the code component. Samples longer than 40 characters are cut in this record and end with an ellipsis.
- **Tokens referenced** — unique token names bound anywhere in the master tree. A master with raw hex is flagged.
- **Requirements served** — feature, NFR and DSN IDs from `docs/requirements.md`. Where a master is a primitive that serves many rows, the rows named are the ones whose acceptance needs it.
- **Instances** — instance shapes on the page at any depth (a copy nested inside a shell is counted too) and the distinct frames they appear in.
- **Nested instances** — components instantiated inside this master; listed where present.

## Shells and chrome

### `cmp / screen-header` → `ScreenHeader`

- **Term / kind:** screen header · single master · 1440 × 64
- **States present:** `default` (no variant property)
- **Overridable text:** `title-block/title` (24/600, "Title") · `title-block/subtitle` (13/400, "Subtitle")
- **Tokens referenced:** `color.bg.surface`, `color.border.subtle`, `color.text.primary`, `color.text.secondary`
- **Nested instances:** `cmp / menu`
- **Requirements served:** `PLT-02`, `NFR-63`
- **Instances:** 357 in 51 frames
- **Notes:** Laptop screen header, 1440x64, fluid width. Nests cmp / menu in menu-slot (1372, 10, 44x44). Text layers title and subtitle (subtitle is hidden on most frames); back chevron is a shape, not text. Stretches to 100 % of its frame.

### `cmp / screen-header-phone` → `ScreenHeaderPhone`

- **Term / kind:** screen header · single master · 358 × 48
- **States present:** `default` (no variant property)
- **Overridable text:** `back-block/back/back-glyph` (18/600, "‹") · `title-block/title` (24/600, "Devices") · `title-block/subtitle` (13/400, "Sub-line") _hidden_ · `action-slot/action-icon` (18/600, "⚙") _hidden_
- **Tokens referenced:** `color.text.primary`, `color.text.secondary`
- **Requirements served:** `PLT-01`, `NFR-63`
- **Instances:** 459 in 51 frames
- **Notes:** Phone screen header, 358x48. back-block/back/back-glyph, title (24/600); subtitle and action-slot/action-icon ship hidden.

### `cmp / nav-rail` → `NavRail`

- **Term / kind:** nav rail · single master · 240 × 900
- **States present:** `default` (no variant property)
- **Overridable text:** `nav-item-1/icon` (18/400, "▮") · `nav-item-1/label` (15/400, "Ride") · `nav-item-2/icon` (18/400, "≡") · `nav-item-2/label` (15/400, "Workouts") · `nav-item-3/icon` (18/400, "◷") · `nav-item-3/label` (15/400, "History") · `nav-item-4/icon` (18/400, "◈") · `nav-item-4/label` (15/400, "Devices") · `nav-item-5/icon` (18/400, "⚙") · `nav-item-5/label` (15/400, "Settings") · `rail-foot/rail-caption` (11/400, "DEVICES") · `rail-foot/device-row-1/rail-device-1` (11/400, "Trainer · Kickr") · `rail-foot/device-row-2/rail-device-2` (11/400, "Power · Assioma") · `rail-foot/device-row-3/rail-device-3` (11/400, "Heart rate · HRM") · `rail-foot/athlete` (13/400, "Xy8000")
- **Tokens referenced:** `color.accent.brand`, `color.bg.subtle`, `color.bg.surface`, `color.border.subtle`, `color.status.success`, `color.text.secondary`
- **Requirements served:** `PLT-02`, `NFR-63`
- **Instances:** 1776 in 48 frames
- **Notes:** Laptop nav rail, 240x900, height fills the frame. Five nav items with icon + label, rail-foot with device rows and athlete name. History's active-bar ships visible in the master; every copy switches it.

### `cmp / laptop-shell` → `LaptopShell`

- **Term / kind:** shell · single master · 1440 × 900
- **States present:** `default` (no variant property)
- **Overridable text:** `nav-rail/nav-item-1/icon` (18/400, "▮") · `nav-rail/nav-item-1/label` (15/400, "Ride") · `nav-rail/nav-item-2/icon` (18/400, "≡") · `nav-rail/nav-item-2/label` (15/400, "Workouts") · `nav-rail/nav-item-3/icon` (18/400, "◷") · `nav-rail/nav-item-3/label` (15/400, "History") · `nav-rail/nav-item-4/icon` (18/400, "◈") · `nav-rail/nav-item-4/label` (15/400, "Devices") · `nav-rail/nav-item-5/icon` (18/400, "⚙") · `nav-rail/nav-item-5/label` (15/400, "Settings") · `nav-rail/rail-foot/rail-caption` (11/400, "DEVICES") · `nav-rail/rail-foot/device-row-1/rail-device-1` (11/400, "Trainer · Kickr") · `nav-rail/rail-foot/device-row-2/rail-device-2` (11/400, "Power · Assioma") · `nav-rail/rail-foot/device-row-3/rail-device-3` (11/400, "Heart rate · HRM") · `nav-rail/rail-foot/athlete` (13/400, "Xy8000") · `screen-header/title-block/title` (24/600, "Cluster") · `screen-header/title-block/subtitle` (13/400, "Subtitle") _hidden_
- **Tokens referenced:** `color.accent.brand`, `color.bg.subtle`, `color.bg.surface`, `color.border.subtle`, `color.status.success`, `color.text.primary`, `color.text.secondary`
- **Nested instances:** `cmp / nav-rail`, `cmp / screen-header`, `cmp / menu`
- **Requirements served:** `PLT-02`, `NFR-63`, `DSN-10`
- **Instances:** 6 in 6 frames
- **Notes:** Laptop shell: nests cmp / nav-rail and cmp / screen-header in a 1440x900 board. Only 6 instances (all DSN-10 cluster frames); the 12 base laptop screens still carry the nav rail and screen header as direct children.

### `cmp / ride-topbar` → `RideTopbar`

- **Term / kind:** screen header · single master · 1440 × 64
- **States present:** `default` (no variant property)
- **Overridable text:** `exit/exit-glyph` (18/600, "×") · `name-block/name` (24/600, "Sweet Spot · 40 min") · `cmp / scale-stepper/label` (11/400, "SCALE") · `cmp / scale-stepper/glyph-minus` (18/600, "−") · `cmp / scale-stepper/value-slot/value` (24/600, "100") · `cmp / scale-stepper/value-slot/unit` (13/400, "%") · `cmp / scale-stepper/glyph-plus` (18/600, "+")
- **Tokens referenced:** `color.bg.surface`, `color.border.subtle`, `color.text.primary`
- **Nested instances:** `cmp / scale-stepper`
- **Requirements served:** `WKT-26`, `WKT-29`
- **Instances:** 120 in 20 frames
- **Notes:** Laptop screen header, 1440x64: exit glyph, workout name, and a nested cmp / scale-stepper (1226, 4). Carries the in-ride scale control required by WKT-29.

### `cmp / tab-bar` → `TabBar`

- **Term / kind:** tab bar · single master · 390 × 56
- **States present:** `default` (no variant property)
- **Overridable text:** `tab-1/label` (11/400, "Home") · `tab-2/label` (11/400, "Workouts") · `tab-3/label` (11/400, "History") · `tab-4/label` (11/400, "Profile")
- **Tokens referenced:** `color.accent.brand`, `color.bg.surface`, `color.border.subtle`, `color.text.secondary`
- **Requirements served:** _none_
- **Instances:** 0 in 0 frames
- **Notes:** Phone tab bar, 390x56, labels Home / Workouts / History / Profile via tab-1..4/label. 0 instances: the tab bars on 01 Home and 13 History are hand-built. No requirement row names navigation tabs.

### `cmp / bottom-bar-2` → `BottomBarTwoAction`

- **Term / kind:** bottom bar · single master · 390 × 88
- **States present:** `default` (no variant property)
- **Overridable text:** `slot-secondary/slot-secondary-label` (18/600, "Back") · `slot-primary/slot-primary-label` (18/600, "Finish")
- **Tokens referenced:** `color.accent.brand`, `color.accent.on-brand`, `color.bg.surface`, `color.border.strong`, `color.border.subtle`, `color.text.primary`
- **Requirements served:** `PLT-15`, `PLT-16`, `LIVE-12`, `WKT-12`, `DATA-05`, `DSN-05`
- **Instances:** 168 in 24 frames
- **Notes:** Phone bottom bar with two slots (slot-secondary, slot-primary), 390x88, 18/600 labels. Carries Back/GO (three-tap path), Quit/Done (summary), Continue/End (paused) and Cancel/action (sheets).

### `cmp / bottom-bar-3` → `BottomBarThreeAction`

- **Term / kind:** bottom bar · single master · 390 × 88
- **States present:** `default` (no variant property)
- **Overridable text:** `slot-prev/slot-prev-label` (18/600, "Back") · `slot-primary/slot-primary-label` (18/600, "Start") · `slot-next/slot-next-label` (18/600, "Next")
- **Tokens referenced:** `color.accent.brand`, `color.accent.on-brand`, `color.bg.surface`, `color.border.strong`, `color.border.subtle`, `color.text.primary`
- **Requirements served:** `LIVE-04`, `WKT-12`, `LIVE-12`, `DSN-02`, `DSN-03`
- **Instances:** 81 in 9 frames
- **Notes:** Phone bottom bar with three slots (slot-prev, slot-primary, slot-next), 390x88. Used on the ride screens and every ride-state frame (Back / Pause / Next).

### `cmp / focus-ring` → `FocusRing`

- **Term / kind:** focus ring · single master · 206 × 46
- **States present:** `default` (no variant property)
- **Overridable text:** _none_
- **Tokens referenced:** _none (raw hex)_
- **Requirements served:** `NFR-23`, `TV-11`
- **Instances:** 10 in 5 frames
- **Notes:** Keyboard/remote focus ring, 206x46, single stroke #5B8CFF. Zero tokens referenced: the token color.focus.ring exists in both theme sets but the master's stroke is a raw hex.

## Controls

### `cmp / button-primary` → `ButtonPrimary`

- **Term / kind:** button · single master · 200 × 40
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (13/600, "Save")
- **Tokens referenced:** `color.accent.brand`, `color.accent.on-brand`
- **Requirements served:** `PLT-15`, `PLT-16`, `PLT-21`, `LIVE-12`, `DSN-04`
- **Instances:** 51 in 17 frames
- **Notes:** Primary action button, 200x40, label 13/600. Fill color.accent.brand, label color.accent.on-brand.

### `cmp / button-secondary` → `ButtonSecondary`

- **Term / kind:** button · single master · 200 × 40
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (13/600, "Cancel")
- **Tokens referenced:** `color.border.strong`, `color.text.primary`
- **Requirements served:** `PLT-15`, `PLT-21`, `DSN-05`, `DATA-05`, `DSN-01`
- **Instances:** 81 in 18 frames
- **Notes:** Secondary/cancel action button, 200x40, label 13/600. Transparent fill with color.border.strong stroke.

### `cmp / menu` → `MenuButton`

- **Term / kind:** menu · single master · 44 × 44
- **States present:** `default` (no variant property)
- **Overridable text:** _none_
- **Tokens referenced:** `color.text.secondary`
- **Requirements served:** `DSN-05`, `DSN-06`
- **Instances:** 240 in 60 frames
- **Notes:** 44x44 three-dot affordance (no text layer), colour color.text.secondary. Nested as menu-slot in 52/52 screen-header copies. No requirement row names a kebab menu; it is the shared more-actions entry on headers and history rows.

### `cmp / segmented` → `SegmentedControl`

- **Term / kind:** segmented control · variant family · 176 × 40
- **Variant property:** `Mode` → SIM (176 × 40), ERG (176 × 40) (2 variant masters)
- **States present:** `SIM`, `ERG` (2 variant masters; library default `Mode=ERG`)
- **Overridable text:** `opt-erg/Text` (13/600, "ERG") · `opt-sim/Text` (13/600, "SIM")
- **Tokens per variant:** `SIM` → `color.accent.brand`, `color.accent.on-brand`, `color.bg.surface`, `color.text.secondary`; `ERG` → `color.accent.brand`, `color.accent.on-brand`, `color.bg.surface`, `color.border.subtle`, `color.text.secondary`
- **Tokens referenced:** `color.accent.brand`, `color.accent.on-brand`, `color.bg.surface`, `color.border.subtle`, `color.text.secondary`
- **Requirements served:** `DEV-08`, `WKT-17`, `WKT-18`, `WKT-29`
- **Instances:** 230 in 46 frames
- **Notes:** Variant family, property Mode = ERG | SIM, 176x40. Options opt-erg/Text and opt-sim/Text (13/600). Active option carries color.accent.brand; the ERG variant also carries color.border.subtle.

### `segmented-3` → `SegmentedControlThree`

- **Term / kind:** segmented control · single master · 358 × 40
- **States present:** `default` (no variant property)
- **Overridable text:** `opt-1/Text` (12/600, "Off") · `opt-2/Text` (12/600, "Download") · `opt-3/Text` (12/600, "Two-way")
- **Tokens referenced:** `color.accent.brand`, `color.accent.on-brand`, `color.bg.surface`, `color.text.secondary`
- **Requirements served:** `DATA-05`, `SYNC-16`, `DSN-07`
- **Instances:** 140 in 20 frames
- **Notes:** Three-option segmented control, 358x40, texts opt-1..3/Text (12/600). Master labels Off / Download / Two-way; on export frames the options are text-overridden to FIT / TCX / CSV. Library path is empty (component name 'segmented-3' instead of 'cmp / segmented-3').

### `switch` → `Switch`

- **Term / kind:** switch · variant family · 44 × 24
- **Variant property:** `State` → On (44 × 24), Off (44 × 24) (2 variant masters)
- **States present:** `On`, `Off` (2 variant masters; library default `State=Off`)
- **Overridable text:** _none_
- **Tokens per variant:** `On` → `color.accent.brand`, `color.text.primary`; `Off` → `color.bg.subtle`, `color.text.secondary`
- **Tokens referenced:** `color.accent.brand`, `color.bg.subtle`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `SYNC-16`, `WKT-21`
- **Instances:** 22 in 3 frames
- **Notes:** Variant family, property State = On | Off, 44x24, no text. On: color.accent.brand track; Off: color.bg.subtle track. Library path is empty (component name 'switch' instead of 'cmp / switch').

### `cmp / stepper` → `Stepper`

- **Term / kind:** stepper · variant family · 190 × 96
- **Variant property:** `State` → at bound (190 × 96), default (190 × 96) (2 variant masters)
- **States present:** `at bound`, `default` (2 variant masters; library default `State=default`)
- **Overridable text:** `label` (11/400, "FTP") · `glyph-minus` (18/600, "−") · `value-slot/value` (24/600, "225") · `value-slot/unit` (13/400, "W") · `glyph-plus` (18/600, "+") · `bounds` (11/400, "150 – 300 W")
- **Tokens per variant:** identical in every variant (`color.border.strong`, `color.text.primary`, `color.text.secondary`)
- **Tokens referenced:** `color.border.strong`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `WKT-16`, `ANA-12`, `PLT-17`, `DSN-08`
- **Instances:** 30 in 1 frame
- **Notes:** Variant family, property State = at bound | default, 190x96. label, glyph-minus, value-slot/value (24/600), value-slot/unit, glyph-plus, bounds (e.g. 150 - 300 W). Used for FTP / max HR on L02 (30 instances in one frame).

### `cmp / stepper-row` → `StepperRow`

- **Term / kind:** stepper · single master · 358 × 56
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (11/400, "FTP") · `btn-minus/glyph-minus` (18/600, "−") · `btn-plus/glyph-plus` (18/600, "+") · `value` (32/600, "225") · `unit` (13/400, "W")
- **Tokens referenced:** `color.bg.raised`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `WKT-16`, `ANA-12`, `DSN-08`
- **Instances:** 32 in 2 frames
- **Notes:** Phone stepper row, 358x56: label, btn-minus/glyph-minus, value (32/600), unit, btn-plus/glyph-plus. Used on 08 Setup and 09 Settings for FTP and max HR.

### `cmp / stepper-wide` → `StepperWide`

- **Term / kind:** stepper · single master · 560 × 96
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (11/400, "FTP") · `glyph-minus` (18/600, "−") · `value-slot/value` (24/600, "225") · `value-slot/unit` (13/400, "W") · `glyph-plus` (18/600, "+") · `bounds` (11/400, "150 – 300 W")
- **Tokens referenced:** `color.border.strong`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `WKT-16`, `ANA-12`, `DSN-08`
- **Instances:** 40 in 2 frames
- **Notes:** Wide stepper, 560x96, same anatomy as cmp / stepper (label, value-slot/value, value-slot/unit, bounds, glyphs). Used for FTP and max HR on L06 Setup and L07 Settings.

### `cmp / scale-stepper` → `ScaleStepper`

- **Term / kind:** stepper (scale) · variant family · 190 × 56
- **Variant property:** `State` → at min (190 × 56), at max (190 × 56), default (190 × 56) (3 variant masters)
- **States present:** `at min`, `at max`, `default` (3 variant masters; library default `State=default`)
- **Overridable text:** `label` (11/400, "SCALE") · `glyph-minus` (18/600, "−") · `value-slot/value` (24/600, "100") · `value-slot/unit` (13/400, "%") · `glyph-plus` (18/600, "+")
- **Tokens per variant:** identical in every variant (none)
- **Tokens referenced:** _none (raw hex)_
- **Requirements served:** `WKT-19`, `WKT-29`, `NFR-59`
- **Instances:** 306 in 34 frames
- **Notes:** Variant family, property State = default | at min | at max, 190x56. label SCALE, glyph-minus, value-slot/value (24/600), value-slot/unit %, glyph-plus. Zero tokens referenced: the master paints raw hex (#A7B1C0, #F2F5F9, #46536A, dimmed #F2F5F9 at 35 %). 306 instances in 34 frames; the busiest master with no token binding.

## Chips, status and notices

### `cmp / chip-status` → `StatusChip`

- **Term / kind:** chip · single master · 120 × 24
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (12/600, "Synced")
- **Tokens referenced:** `color.bg.raised`, `color.text.secondary`
- **Requirements served:** `CLU-03`, `SYNC-07`, `DSN-01`, `DSN-10`
- **Instances:** 87 in 25 frames
- **Notes:** Status chip, 120x24, label 12/600 (master text 'Synced'). Fixed 120 width with label at x 22: a shorter word renders as a stretched pill (known). Includes the quorum chip in cluster-block (label overridden to 'Quorum 2 of 3').

### `cmp / sync-state-chip` → `SyncStateChip`

- **Term / kind:** chip · variant family · 120 × 24
- **Variant property:** `State` → Failed (120 × 24), Conflict (120 × 24), Uploading (120 × 24), Queued (120 × 24), Synced (120 × 24) (5 variant masters)
- **States present:** `Failed`, `Conflict`, `Uploading`, `Queued`, `Synced` (5 variant masters; library default `State=Synced`)
- **Overridable text:** `label` (12/600, "Synced")
- **Text changed per variant:** `Failed`: label="Failed" · `Conflict`: label="Conflict" · `Uploading`: label="Uploading" · `Queued`: label="Queued"
- **Tokens per variant:** `Failed` → `color.bg.raised`, `color.status.danger`, `color.text.secondary`; `Conflict` → `color.bg.raised`, `color.status.warning`, `color.text.secondary`; `Uploading` → `color.accent.brand`, `color.bg.raised`, `color.text.secondary`; `Queued` → `color.bg.raised`, `color.text.secondary`; `Synced` → `color.bg.raised`, `color.status.success`, `color.text.secondary`
- **Tokens referenced:** `color.accent.brand`, `color.bg.raised`, `color.status.danger`, `color.status.success`, `color.status.warning`, `color.text.secondary`
- **Requirements served:** `SYNC-02`, `SYNC-05`, `SYNC-06`, `SYNC-07`, `DSN-07`
- **Instances:** 78 in 6 frames
- **Notes:** Variant family, property State = Synced | Queued | Uploading | Conflict | Failed, 120x24. The label is the state word itself (12/600); the dot colour follows the state (success / secondary / brand / warning / danger).

### `cmp / device-chip` → `DeviceChip`

- **Term / kind:** chip · single master · 96 × 20
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (12/400, "Kickr")
- **Tokens referenced:** `color.status.success`, `color.text.secondary`
- **Requirements served:** `WKT-23`, `DSN-05`
- **Instances:** 45 in 5 frames
- **Notes:** Device chip, 96x20, label 12/400 (master text 'Kickr') next to a status dot (color.status.success). Used on the phone summary and export frames for the devices line.

### `cmp / interval-chip` → `Chip`

- **Term / kind:** chip · single master · 124 × 40
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (13/600, "INTERVAL 3 / 7")
- **Tokens referenced:** `color.bg.raised`, `color.border.subtle`, `color.text.secondary`
- **Requirements served:** `LIVE-04`, `DSN-06`
- **Instances:** 27 in 6 frames
- **Notes:** Generic chip, 124x40, label 13/600; master text 'INTERVAL 3 / 7'. On history frames (L12, 13, DSN-06) the same master is text-overridden to 'ALL TEMPLATES' as the template filter chip - the name understates its use.

### `cmp / link-score` → `LinkScore`

- **Term / kind:** chip · variant family · 16 × 8
- **Variant property:** `Score` → 1 (16 × 8), 2 (16 × 8), 3 (16 × 8) (3 variant masters)
- **States present:** `1`, `2`, `3` (3 variant masters; library default `Score=3`)
- **Overridable text:** _none_
- **Tokens per variant:** `1` → `color.border.subtle`, `color.status.danger`; `2` → `color.border.subtle`, `color.status.warning`; `3` → `color.status.success`
- **Tokens referenced:** `color.border.subtle`, `color.status.danger`, `color.status.success`, `color.status.warning`
- **Requirements served:** `CLU-04`, `DSN-10`
- **Instances:** 12 in 1 frame
- **Notes:** Variant family, property Score = 1 | 2 | 3, 16x8 three-bar glyph, no text. Score 1: danger dot + subtle bars; Score 2: warning; Score 3: success. Serves the per-peripheral link score.

### `cmp / notice-badge` → `NoticeBadge`

- **Term / kind:** notice · variant family · 44 × 44
- **Variant property:** `Tone` → danger (44 × 44), info (44 × 44), success (44 × 44), warning (44 × 44) (4 variant masters)
- **States present:** `danger`, `info`, `success`, `warning` (4 variant masters; library default `Tone=warning`)
- **Overridable text:** `notice-icon/mark` (18/600, "!") · `count-badge-label` (12/600, "2") _hidden_ · `cleared-num` (11/600, "1") _hidden_
- **Tokens per variant:** `danger` → `color.bg.canvas`, `color.bg.raised`, `color.status.danger`, `color.text.secondary`; `info` → `color.bg.canvas`, `color.bg.raised`, `color.text.secondary`; `success` → `color.bg.canvas`, `color.bg.raised`, `color.status.success`, `color.text.secondary`; `warning` → `color.bg.canvas`, `color.bg.raised`, `color.status.warning`, `color.text.secondary`
- **Tokens referenced:** `color.bg.canvas`, `color.bg.raised`, `color.status.danger`, `color.status.success`, `color.status.warning`, `color.text.secondary`
- **Requirements served:** `NTC-01`, `NTC-02`, `NFR-29`, `DSN-03`
- **Instances:** 112 in 14 frames
- **Notes:** Variant family, property Tone = danger | info | success | warning, 44x44. notice-icon/mark is the only visible text (18/600); count-badge-label and cleared-num ship hidden slots. Tone recolours the mark.

### `cmp / notice-row` → `Notice`

- **Term / kind:** notice · variant family · 358 × 44
- **Variant property:** `Tone` → danger (358 × 44), info (358 × 44), success (358 × 44), warning (358 × 44) (4 variant masters)
- **States present:** `danger`, `info`, `success`, `warning` (4 variant masters; library default `Tone=warning`)
- **Overridable text:** `text-block/label` (12/600, "Stale · 18 s") · `text-block/cause` (11/400, "last sample 18 s ago")
- **Tokens per variant:** `danger` → `color.status.danger`, `color.text.primary`, `color.text.secondary`; `info` → `color.accent.brand`, `color.text.primary`, `color.text.secondary`; `success` → `color.status.success`, `color.text.primary`, `color.text.secondary`; `warning` → `color.status.warning`, `color.text.primary`, `color.text.secondary`
- **Tokens referenced:** `color.accent.brand`, `color.status.danger`, `color.status.success`, `color.status.warning`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `NTC-01`, `NTC-04`, `ERG-01`, `ERG-03`, `NFR-30`, `CLU-12`, `DSN-03`
- **Instances:** 192 in 32 frames
- **Notes:** Variant family, property Tone = danger | info | success | warning, 358x44. text-block/label (12/600) and text-block/cause (11/400); the tone colour is the leading dot. This is the laptop reserved-rail row and the phone notice strip.

### `cmp / notice-card` → `NoticeCard`

- **Term / kind:** notice · variant family · 288 × 236
- **Variant property:** `Tone` → danger (288 × 236), info (288 × 236), success (288 × 236), warning (288 × 236) (4 variant masters)
- **States present:** `danger`, `info`, `success`, `warning` (4 variant masters; library default `Tone=warning`)
- **Overridable text:** `title` (13/600, "ERG target not taken") · `phase` (11/600, "PHASE · WARM-UP") · `body` (12/400, "The trainer took 203 W but power did not…") · `action-pair/action-pause/label` (12/600, "Pause") · `action-pair/action-sim/label` (12/600, "Sim") · `caption` (11/400, "cleared automatically in 8 s") _hidden_
- **Tokens per variant:** `danger` → `color.accent.brand`, `color.accent.on-brand`, `color.bg.raised`, `color.bg.subtle`, `color.status.danger`, `color.text.primary`, `color.text.secondary`; `info` → `color.accent.brand`, `color.accent.on-brand`, `color.bg.raised`, `color.bg.subtle`, `color.text.primary`, `color.text.secondary`; `success` → `color.accent.brand`, `color.accent.on-brand`, `color.bg.raised`, `color.bg.subtle`, `color.status.success`, `color.text.primary`, `color.text.secondary`; `warning` → `color.accent.brand`, `color.accent.on-brand`, `color.bg.raised`, `color.bg.subtle`, `color.status.warning`, `color.text.primary`, `color.text.secondary`
- **Tokens referenced:** `color.accent.brand`, `color.accent.on-brand`, `color.bg.raised`, `color.bg.subtle`, `color.status.danger`, `color.status.success`, `color.status.warning`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** _none_
- **Instances:** 0 in 0 frames
- **Notes:** Variant family, property Tone = danger | info | success | warning, 288x236 (title, phase, body, action-pair Pause/Sim, hidden caption). 0 instances: the 236-high rail column it described was retired; the reserved rail carries cmp / notice-row instead and NTC-02 forbids a laptop notice dialog. Kept as the anatomy record.

### `cmp / notice-dialog` → `NoticeDialog`

- **Term / kind:** dialog · single master · 358 × 228
- **States present:** `default` (no variant property)
- **Overridable text:** `head/severity-icon/mark` (12/600, "!") · `head/notice-title` (18/600, "ERG target not taken") · `notice-body` (15/400, "The trainer accepted the target but powe…") · `actions/action-primary/label` (15/600, "Pause") · `actions/action-secondary/label` (15/600, "Sim") · `countdown-caption` (11/400, "Clears itself in 8 s · logs cleared auto…")
- **Tokens referenced:** `color.accent.brand`, `color.accent.on-brand`, `color.bg.canvas`, `color.bg.raised`, `color.border.strong`, `color.border.subtle`, `color.status.warning`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `NTC-01`, `NTC-02`, `NTC-04`, `NFR-27`, `ERG-02`, `DSN-03`
- **Instances:** 221 in 13 frames
- **Notes:** Phone notice dialog, 358x228: head/severity-icon/mark, head/notice-title (18/600), notice-body (15/400), actions/action-primary + actions/action-secondary (15/600, fixed Pause/Sim slots), countdown-caption. Also used for confirm dialogs (Take over, delete, keep remote/local, repair).

## Dialogs, sheets and surfaces

### `cmp / dialog` → `Dialog`

- **Term / kind:** dialog · single master · 406 × 190
- **States present:** `default` (no variant property)
- **Overridable text:** `head/title` (18/600, "Dialog title") · `body/line` (15/400, "One line of consequence.") · `actions/row-split/btn-1/label` (13/600, "Cancel") · `actions/row-split/btn-2/label` (13/600, "Primary")
- **Tokens referenced:** `color.accent.brand`, `color.accent.on-brand`, `color.bg.raised`, `color.border.subtle`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `DATA-07`, `SYNC-05`, `DSN-06`
- **Instances:** 14 in 1 frame
- **Notes:** Accent dialog card, 406x190: head/title (18/600), body/line (15/400), actions/row-split/btn-1 + btn-2 labels (13/600). Same anatomy as dialog - warning and dialog - danger; the three are separate masters because no Tone variant property was available at the rebuild.

### `cmp / dialog — warning` → `DialogWarning`

- **Term / kind:** dialog · single master · 406 × 190
- **States present:** `default` (no variant property)
- **Overridable text:** `head/title` (18/600, "Dialog title") · `body/line` (15/400, "One line of consequence.") · `actions/row-split/btn-1/label` (13/600, "Cancel") · `actions/row-split/btn-2/label` (13/600, "Primary")
- **Tokens referenced:** `color.accent.on-brand`, `color.bg.raised`, `color.status.warning`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `DATA-09`, `DATA-10`, `DSN-08`
- **Instances:** 14 in 1 frame
- **Notes:** Warning-tone dialog card, 406x190 - identical anatomy to cmp / dialog, differs in two fills (warning rule and primary action). Used for the restore-backup prompt.

### `cmp / dialog — danger` → `DialogDanger`

- **Term / kind:** dialog · single master · 406 × 190
- **States present:** `default` (no variant property)
- **Overridable text:** `head/title` (18/600, "Dialog title") · `body/line` (15/400, "One line of consequence.") · `actions/row-split/btn-1/label` (13/600, "Cancel") · `actions/row-split/btn-2/label` (13/600, "Primary")
- **Tokens referenced:** `color.accent.on-brand`, `color.bg.raised`, `color.status.danger`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `DATA-09`, `DATA-10`, `DSN-01`, `DSN-08`
- **Instances:** 28 in 2 frames
- **Notes:** Danger-tone dialog card, 406x190 - identical anatomy to cmp / dialog, danger fill (#FF6B6B). Used for delete-old-rides and forget-device.

### `cmp / dialog — form` → `DialogForm`

- **Term / kind:** dialog · single master · 406 × 274
- **States present:** `default` (no variant property)
- **Overridable text:** `head/title` (18/600, "Dialog title") · `head/close` (12/600, "✕") · `body/slot-hint` (11/400, "Body slot · 358 × 136 — insert content h…") · `body/fmt/opt-1/Text` (12/600, "FIT") · `body/fmt/opt-2/Text` (12/600, "TCX") · `body/fmt/opt-3/Text` (12/600, "CSV") · `actions/row-split/btn-1/label` (13/600, "Cancel") · `actions/row-split/btn-2/label` (13/600, "Primary") · `actions/row-split-rev/btn-1/label` (13/600, "Primary") · `actions/row-split-rev/btn-2/label` (13/600, "Cancel") · `actions/row-single/btn-full/label` (13/600, "Cancel")
- **Tokens referenced:** `color.accent.brand`, `color.accent.on-brand`, `color.bg.raised`, `color.bg.surface`, `color.border.strong`, `color.border.subtle`, `color.text.disabled`, `color.text.primary`, `color.text.secondary`
- **Nested instances:** `segmented-3`
- **Requirements served:** `DATA-05`, `DATA-07`, `LIVE-12`, `WKT-13`
- **Instances:** 286 in 11 frames
- **Notes:** Form dialog, 406x274: head/title, head/close, body/slot-hint, nested body/fmt segmented control (FIT | TCX | CSV labels), three action rows (row-split, row-split-rev, row-single) with btn labels. Used for export format, duplicate ride, paused-ride sheet content and the library error.

### `cmp / dialog-shell` → `DialogShell`

- **Term / kind:** dialog · single master · 390 × 844
- **States present:** `default` (no variant property)
- **Overridable text:** `card/head/severity-icon/mark` (12/600, "!") · `card/head/notice-title` (18/600, "ERG target not taken") · `card/notice-body` (15/400, "The trainer accepted the target but powe…") · `card/actions/action-primary/label` (15/600, "Pause") · `card/actions/action-secondary/label` (15/600, "Sim") · `card/countdown-caption` (11/400, "Clears itself in 8 s · logs cleared auto…") _hidden_
- **Tokens referenced:** `color.accent.brand`, `color.accent.on-brand`, `color.bg.canvas`, `color.bg.raised`, `color.border.strong`, `color.border.subtle`, `color.status.warning`, `color.text.primary`, `color.text.secondary`
- **Nested instances:** `cmp / notice-dialog`
- **Requirements served:** `NTC-02`, `SYNC-05`, `DATA-07`, `DATA-10`, `DSN-07`, `DSN-10`
- **Instances:** 20 in 10 frames
- **Notes:** Dialog shell, 390x844: scrim + centred card that nests the dialog/notice-dialog instance (named card). 20 instances across 10 dialog frames - the shell every phone dialog sits in.

### `cmp / sheet` → `Sheet`

- **Term / kind:** sheet · variant family · 390 × 380
- **Variant property:** `Breakpoint` → laptop (406 × 324), phone (390 × 380) (2 variant masters)
- **States present:** `laptop`, `phone` (2 variant masters; library default `Breakpoint=phone`)
- **Overridable text:** `head/title` (18/600, "Pair as control") · `head/cancel` (13/600, "Cancel") · `head/close` (15/400, "✕") · `line` (12/400, "Wahoo Kickr V5 · BLE and ANT+") · `btn-action/label` (13/600, "Pair as control")
- **Text changed per variant:** `laptop`: head/title="Add device"; line="Wahoo Kickr V5 · found · BLE and ANT+"; actions/btn-cancel/label="Cancel"; actions/btn-primary/label="Pair device"
- **Tokens per variant:** `laptop` → `color.accent.brand`, `color.accent.on-brand`, `color.bg.raised`, `color.border.strong`, `color.border.subtle`, `color.text.primary`, `color.text.secondary`; `phone` → `color.accent.brand`, `color.accent.on-brand`, `color.bg.surface`, `color.border.subtle`, `color.text.primary`, `color.text.secondary`
- **Tokens referenced:** `color.accent.brand`, `color.accent.on-brand`, `color.bg.raised`, `color.bg.surface`, `color.border.strong`, `color.border.subtle`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `SYNC-05`, `SYNC-08`, `DATA-05`, `DSN-01`, `DSN-07`
- **Instances:** 120 in 10 frames
- **Notes:** Variant family, property Breakpoint = phone | laptop, card 390x380 / 406x324. Phone: head/title, head/cancel, head/close, line, btn-action/label. Laptop: head/title, head/close, line, actions/btn-cancel + actions/btn-primary labels, raised background.

### `cmp / sheet-shell` → `SheetShell`

- **Term / kind:** sheet · single master · 390 × 844
- **States present:** `default` (no variant property)
- **Overridable text:** `sheet/head/title` (18/600, "Pair as control") · `sheet/head/cancel` (13/600, "Cancel") · `sheet/head/close` (15/400, "✕") · `sheet/line` (12/400, "Wahoo Kickr V5 · BLE and ANT+") · `sheet/btn-action/label` (13/600, "Pair as control")
- **Tokens referenced:** `color.accent.brand`, `color.accent.on-brand`, `color.bg.surface`, `color.border.subtle`, `color.text.primary`, `color.text.secondary`
- **Nested instances:** `cmp / sheet`
- **Requirements served:** `SYNC-05`, `SYNC-08`, `DATA-05`, `DSN-07`
- **Instances:** 20 in 10 frames
- **Notes:** Sheet shell, 390x844: scrim + nested cmp / sheet instance (named sheet). 20 instances across 10 sheet frames.

### `cmp / detail-panel` → `DetailPanel`

- **Term / kind:** detail panel · single master · 320 × 900
- **States present:** `default` (no variant property)
- **Overridable text:** `panel-label` (11/400, "SELECTED DEVICE") · `device-name` (18/600, "Power · Assioma Duo") · `chip-status/label` (12/600, "Connected") · `pref-row-1/row/label` (13/400, "Transport") · `pref-row-1/row/value` (13/600, "BLE / ANT+") · `pref-row-2/row/label` (13/400, "Role") · `pref-row-2/row/value` (13/600, "Control") · `pref-row-3/row/label` (13/400, "Last sample") · `pref-row-3/row/value` (13/600, "4 s ago") · `pref-row-4/row/label` (13/400, "Battery") · `pref-row-4/row/value` (13/600, "87 %") · `fallback-caption` (11/400, "Fallback if this device drops: Kickr tra…") · `panel-footer/btn-change-role/label` (13/600, "Change role") · `panel-footer/btn-forget/label` (13/600, "Forget")
- **Tokens referenced:** `color.bg.raised`, `color.bg.surface`, `color.border.strong`, `color.border.subtle`, `color.status.danger`, `color.status.success`, `color.text.primary`, `color.text.secondary`
- **Nested instances:** `cmp / chip-status`, `cmp / pref-row`, `cmp / button-secondary`
- **Requirements served:** `DEV-04`, `DEV-05`, `DEV-13`, `DSN-01`
- **Instances:** 28 in 4 frames
- **Notes:** Laptop device detail panel, 320x900: panel-label, device-name (18/600), nested chip-status/label, four pref-rows (label/value), fallback-caption, footer buttons btn-change-role and btn-forget.

### `cmp / chart-panel` → `ChartPanel`

- **Term / kind:** chart panel · variant family · 358 × 240
- **Variant property:** `BP` → Wide (736 × 460), Medium (552 × 460), Compact (358 × 240) (3 variant masters)
- **States present:** `Wide`, `Medium`, `Compact` (3 variant masters; library default `BP=Compact`)
- **Overridable text:** `panel-label` (11/600, "PROFILE · 88 % FTP") · `panel-meta` (11/400, "60:00 · 3 × 10") · `axis-power-unit` (11/400, "Power (W)") · `tick-0` (11/400, "0") · `tick-50` (11/400, "50") · `tick-100` (11/400, "100") · `tick-150` (11/400, "150") · `tick-200` (11/400, "200") · `tick-250` (11/400, "250")
- **Text changed per variant:** `Wide`: panel-label="PROFILE · 3 × 10 MIN AT 88 % FTP"; panel-meta="60:00 · 512 kJ · load 62" · `Medium`: panel-label="PROFILE · 3 × 10 MIN AT 88 % FTP"; panel-meta="60:00 · 512 kJ · load 62"
- **Tokens per variant:** identical in every variant (`color.bg.surface`, `color.border.subtle`, `color.text.secondary`)
- **Tokens referenced:** `color.bg.surface`, `color.border.subtle`, `color.text.secondary`
- **Requirements served:** `WKT-04`, `DSN-04`
- **Instances:** 68 in 4 frames
- **Notes:** Variant family, property BP = Wide | Medium | Compact (736x460, 552x460, 358x240). Chart furniture only: panel-label, panel-meta, axis-power-unit, tick-0..tick-250. No plot/trace layer - the profile curves are frame children drawn beside the panel. Used only on the DSN-04 detail frames.

### `cmp / empty-state` → `EmptyState`

- **Term / kind:** empty state · single master · 358 × 180
- **States present:** `default` (no variant property)
- **Overridable text:** `title` (15/600, "Nothing here yet") · `action/action-label` (13/600, "Clear filter") · `body` (13/400, "What you add appears here.")
- **Tokens referenced:** `color.accent.brand`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `DSN-01`, `DSN-06`, `DSN-09`
- **Instances:** 27 in 3 frames
- **Notes:** Empty-state block, 358x180: title (15/600), action/action-label (13/600, master text 'Clear filter'), body (13/400). Stroke color.text.secondary on the action.

### `cmp / statement-block` → `StatementBlock`

- **Term / kind:** statement block · single master · 1152 × 200
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (12/600, "Section") · `line-0` (13/400, "Statement line 1") · `line-1` (13/400, "Statement line 2") · `line-2` (13/400, "Statement line 3") · `line-3` (13/400, "Statement line 4") · `line-4` (13/400, "Statement line 5") _hidden_ · `line-5` (13/400, "Statement line 6") _hidden_
- **Tokens referenced:** `color.border.subtle`, `color.text.secondary`
- **Requirements served:** _none_
- **Instances:** 63 in 5 frames
- **Notes:** 1152x200 text block (label 12/600, line-0..line-5 13/400, lines 4-5 hidden). 63 instances in 5 frames, all DSN-10 statement panels (Parity and four cluster spec frames). This is a documentation block inside design frames, not a product surface.

## Rows and lists

### `cmp / list-tile` → `ListTile`

- **Term / kind:** list tile · single master · 358 × 72
- **States present:** `default` (no variant property)
- **Overridable text:** `name` (13/400, "Workout name") · `meta` (11/400, "Meta line") · `status-label` (12/600, "Synced")
- **Tokens referenced:** `color.bg.surface`, `color.status.success`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `PLT-21`, `PLT-22`, `DEV-01`, `DSN-01`, `DSN-07`
- **Instances:** 138 in 11 frames
- **Notes:** List tile, 358x72: name, meta, status-label with a status dot. 138 instances in 11 frames: setup permission rows (08 Setup), pair-device tiles (10), sync list (12), summary rows (05), export sheets.

### `cmp / pref-row` → `PrefRow`

- **Term / kind:** preference row · single master · 464 × 56
- **States present:** `default` (no variant property)
- **Overridable text:** `row/label` (13/400, "Units") · `row/value` (13/600, "BLE / ANT+")
- **Tokens referenced:** `color.border.subtle`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `DEV-04`, `DSN-01`, `SYNC-16`
- **Instances:** 85 in 5 frames
- **Notes:** Label/value row, 464x56: row/label (13/400), row/value (13/600), divider color.border.subtle. Used inside detail-panel, the sheets and 12 Sync.

### `cmp / pref-row-phone` → `PrefRowPhone`

- **Term / kind:** preference row · single master · 358 × 48
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (15/600, "Paired devices") · `value` (13/400, "3") · `chevron` (16/400, "›")
- **Tokens referenced:** `color.text.primary`, `color.text.secondary`
- **Requirements served:** `DSN-06`, `DSN-07`, `DSN-08`, `DSN-09`
- **Instances:** 100 in 7 frames
- **Notes:** Phone settings row, 358x48: label (15/600), value (13/400), chevron (16/400). Used on 09 Settings, data & privacy, permissions, diagnostics, export sheet, ride actions.

### `cmp / pref-row-wide` → `PrefRowWide`

- **Term / kind:** preference row · single master · 1152 × 56
- **States present:** `default` (no variant property)
- **Overridable text:** `row/label-block/label` (15/600, "Label") · `row/label-block/meta` (13/400, "Meta") _hidden_ · `row/value-block/value` (13/400, "Value") · `row/value-block/chevron` (16/400, "›") _hidden_
- **Tokens referenced:** `color.border.subtle`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `WKT-25`, `SYNC-16`, `PLT-08`, `DSN-08`, `DATA-09`
- **Instances:** 306 in 6 frames
- **Notes:** Laptop settings row, 1152x56: row/label-block/label (15/600), hidden meta, row/value-block/value (13/400), hidden chevron. 306 instances across L07, sync, data & privacy, file, trusted devices and HR zones.

### `cmp / toggle-row` → `ToggleRow`

- **Term / kind:** toggle row · single master · 1152 × 56
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (15/600, "Metadata (FTP, max HR)") · `meta` (13/400, "Meta line") _hidden_ · `state` (13/600, "Off") _hidden_
- **Tokens referenced:** `color.bg.subtle`, `color.text.primary`, `color.text.secondary`
- **Nested instances:** `switch`
- **Requirements served:** `WKT-21`, `SYNC-16`, `DSN-07`
- **Instances:** 55 in 3 frames
- **Notes:** Toggle row, 1152x56: label (15/600), hidden meta and state text. Used on L10 Sync and L07 Settings for the category switches and the interval-signal toggles.

### `cmp / queue-row` → `QueueRow`

- **Term / kind:** queue row · single master · 1152 × 56
- **States present:** `default` (no variant property)
- **Overridable text:** `text-block/label` (13/600, "Metadata (FTP, max HR)") · `text-block/meta` (11/400, "FTP 285 vs 292 W · 1 field differs · ope…") · `cmp / sync-state-chip/label` (12/600, "Queued")
- **Tokens referenced:** `color.bg.raised`, `color.border.subtle`, `color.text.primary`, `color.text.secondary`
- **Nested instances:** `cmp / sync-state-chip`
- **Requirements served:** `SYNC-02`, `SYNC-06`, `SYNC-07`, `DSN-07`
- **Instances:** 25 in 1 frame
- **Notes:** Sync queue row, 1152x56: text-block/label (13/600), text-block/meta (11/400), and a nested sync-state-chip instance (Queued). 25 instances on L10 Sync only.

### `cmp / perm-row` → `PermissionRowPhone`

- **Term / kind:** permission row · single master · 358 × 64
- **States present:** `default` (no variant property)
- **Overridable text:** `check-glyph` (12/600, "✓") _hidden_ · `label` (15/600, "Bluetooth") · `purpose` (12/400, "Scan and connect to trainer and sensors") · `state` (12/600, "Granted")
- **Tokens referenced:** `color.bg.raised`, `color.border.subtle`, `color.status.success`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `PLT-21`, `PLT-22`, `DSN-08`
- **Instances:** 78 in 3 frames
- **Notes:** Phone permission row, 358x64: hidden check-glyph, label (15/600), purpose (12/400), state (12/600). Used on permissions, diagnostics and the phone export sheet. The file's two permission masters carry different names (perm-row vs permission-row) for what is one row at two sizes.

### `cmp / permission-row` → `PermissionRowLaptop`

- **Term / kind:** permission row · single master · 1152 × 64
- **States present:** `default` (no variant property)
- **Overridable text:** `checkbox/tick` (13/600, "✓") _hidden_ · `title` (15/600, "Background activity") · `purpose` (13/400, "Keep recording with the screen off") · `status/status-label` (12/400, "Not asked") · `status/icon/bang` (11/600, "!") _hidden_ · `action-slot/label` (13/600, "Open settings")
- **Tokens referenced:** `color.accent.on-brand`, `color.bg.canvas`, `color.border.strong`, `color.status.danger`, `color.text.primary`, `color.text.secondary`
- **Nested instances:** `cmp / button-secondary`
- **Requirements served:** `PLT-21`, `PLT-22`, `DSN-08`
- **Instances:** 60 in 1 frame
- **Notes:** Laptop permission row, 1152x64: checkbox/tick (hidden), title (15/600), purpose (13/400), status/status-label (12/400), hidden bang, action-slot/label (13/600, master text 'Open settings'). 60 instances on L06 Setup.

### `cmp / hr-zone-row` → `HrZoneRow`

- **Term / kind:** zone row · single master · 358 × 44
- **States present:** `default` (no variant property)
- **Overridable text:** `name` (13/400, "Z1 50–60 %") · `range` (13/400, "93–111 bpm") · `pct` (13/400, "50–60 %")
- **Tokens referenced:** `color.text.primary`, `color.text.secondary`
- **Requirements served:** `ANA-12`, `DSN-08`
- **Instances:** 25 in 1 frame
- **Notes:** Heart-rate zone row, 358x44: name (13/400), range (13/400), pct (13/400). 25 instances on DSN-08 Heart-rate zones - phone. No zone colour.

### `cmp / zone-row` → `ZoneRow`

- **Term / kind:** zone row · single master · 358 × 44
- **States present:** `default` (no variant property)
- **Overridable text:** `name` (13/400, "Z1 Active recovery") · `time` (13/400, "05:00") · `pct` (13/600, "10 %")
- **Tokens referenced:** `color.bg.subtle`, `color.border.subtle`, `color.text.primary`, `color.text.secondary`, `zone.z1`
- **Requirements served:** `ANA-11`, `WKT-23`
- **Instances:** 56 in 1 frame
- **Notes:** Power zone row, 358x44: name (13/400), time (13/400), pct (13/600) on color.bg.subtle with the zone colour (zone.z1 in the master). 56 instances on DSN-05 Zones - phone, serving the seven-zone distribution.

### `cmp / zone-legend-item` → `ZoneLegendItem`

- **Term / kind:** legend item · single master · 140 × 20
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (11/400, "Z1 Recovery")
- **Tokens referenced:** `color.text.secondary`, `zone.z1`
- **Requirements served:** `ANA-11`, `WKT-04`
- **Instances:** 12 in 1 frame
- **Notes:** Zone legend item, 140x20: colour swatch bound to zone.z1 + label (11/400). 12 instances on DSN-04 Detail - laptop.

### `cmp / log-row` → `LogRow`

- **Term / kind:** log row · single master · 358 × 56
- **States present:** `default` (no variant property)
- **Overridable text:** `time` (11/400, "12:04:31") · `source` (11/600, "BLE") · `code` (11/600, "0x05") · `msg` (13/400, "Trainer disconnected")
- **Tokens referenced:** `color.border.subtle`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `DEV-10`, `DSN-09`
- **Instances:** 54 in 1 frame
- **Notes:** Connection-log row, 358x56: time (11/400), source (11/600), code (11/600), msg (13/400). 54 instances on DSN-09 Connection log - phone.

### `cmp / log-row-wide` → `LogRowWide`

- **Term / kind:** log row · single master · 1152 × 44
- **States present:** `default` (no variant property)
- **Overridable text:** `time` (11/400, "18:12:47") · `source` (11/600, "CONTROL") · `code` (11/600, "0x05") · `msg` (13/400, "Setpoint 240 W rejected by the control p…")
- **Tokens referenced:** `color.border.subtle`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `DEV-10`, `DSN-09`
- **Instances:** 78 in 1 frame
- **Notes:** Connection-log row, 1152x44: time, source, code, msg. 78 instances on DSN-09 Connection log - laptop.

### `cmp / cap-row-wide` → `CapabilityRow`

- **Term / kind:** capability row · single master · 560 × 56
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (15/600, "Bluetooth LE") · `state` (13/400, "Available") · `chevron` (13/400, "›")
- **Tokens referenced:** `color.border.subtle`, `color.status.success`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `PLT-12`, `DSN-09`
- **Instances:** 132 in 2 frames
- **Notes:** Capability row, 560x56: label (15/600), state (13/400), chevron. 66 instances on DSN-09 Diagnostics - laptop and 66 on sheet / Export - laptop (BLE, ANT+, background recording capability list).

### `cmp / device-row` → `DeviceRow`

- **Term / kind:** device row · single master · 512 × 60
- **States present:** `default` (no variant property)
- **Overridable text:** `name` (16/600, "Wahoo Kickr V5") · `meta` (13/400, "Trainer · FTMS · Control Point") · `state` (12/600, "available")
- **Tokens referenced:** `color.accent.brand`, `color.border.subtle`, `color.status.success`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `DEV-01`, `DSN-01`
- **Instances:** 24 in 1 frame
- **Notes:** Device row, 512x60: dot, name (16/600), meta (13/400), state (12/600), divider. 24 instances on DSN-01 Add device - laptop only.

### `cmp / device-row-tile` → `DeviceRowTile`

- **Term / kind:** device row · single master · 358 × 48
- **States present:** `default` (no variant property)
- **Overridable text:** `name` (16/600, "Wahoo Kickr V5") · `meta` (13/400, "Trainer · FTMS · Control Point") · `state` (12/600, "available")
- **Tokens referenced:** `color.accent.brand`, `color.border.subtle`, `color.status.success`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `DEV-11`, `DSN-01`, `DSN-04`, `PLT-15`
- **Instances:** 48 in 3 frames
- **Notes:** Device row, 358x48, fluid by constraints (320/480 measured 2026-12-16): name, meta, state. 48 instances: DSN-04 Pre-start, DSN-01 Pair nearby, sheet / Pair as control phone.

### `cmp / device-table-row` → `DeviceTableRow`

- **Term / kind:** device table row · single master · 808 × 56
- **States present:** `default` (no variant property)
- **Overridable text:** `category` (13/400, "Category") · `device` (15/600, "Device") · `device-sub` (11/400, "Transport · note") · `connection` (13/400, "BLE") · `connection-sub` (11/400, "standby") · `signal` (13/400, "Good") · `signal-sub` (11/400, "3/3 · 1 s ago") · `priority` (15/600, "1") · `priority-sub` (11/400, "fallback: —")
- **Tokens referenced:** `color.border.subtle`, `color.status.success`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `DEV-04`, `DEV-05`, `DEV-13`, `DSN-01`
- **Instances:** 216 in 2 frames
- **Notes:** Laptop device table row, 808x56, nine fields (category, device, device-sub, connection, connection-sub, signal, signal-sub, priority, priority-sub). 216 instances across DSN-01 Devices and sheet / Add device.

### `cmp / device-table-row-wide` → `DeviceTableRowWide`

- **Term / kind:** device table row · variant family · 1152 × 56
- **Variant property:** `Density` → Compact (1152 × 52), Regular (1152 × 56) (2 variant masters)
- **States present:** `Compact`, `Regular` (2 variant masters; library default `Density=Regular`)
- **Overridable text:** `category` (13/400, "Power measurement") · `device` (15/600, "Assioma pedals") · `connection` (13/400, "BLE") · `signal-cell/signal-word` (13/400, "Good") _hidden_ · `signal-cell/signal-label` (13/400, "Good") · `priority` (13/400, "1")
- **Text changed per variant:** `Compact`: signal-cell/signal-word="Good"; signal-cell/signal-label="Good" (hidden)
- **Tokens per variant:** identical in every variant (`color.border.subtle`, `color.status.success`, `color.text.primary`, `color.text.secondary`)
- **Tokens referenced:** `color.border.subtle`, `color.status.success`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `DEV-04`, `DEV-05`, `DEV-13`, `DSN-01`
- **Instances:** 210 in 3 frames
- **Notes:** Variant family, property Density = Compact | Regular, 1152x52 / 1152x56: category, device, connection, signal-cell/signal-word (visible in Compact, hidden in Regular) or signal-cell/signal-label (hidden in Compact, visible in Regular), priority (15/600 Compact, 13/400 Regular). 210 instances across L08 Devices, DSN-01 Add device, sheet / Pair as control laptop.

### `cmp / section-label` → `SectionLabel`

- **Term / kind:** section label · single master · 464 × 20
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (12/600, "Preferences")
- **Tokens referenced:** `color.text.secondary`
- **Requirements served:** `DSN-06`, `DSN-08`, `DSN-10`
- **Instances:** 42 in 13 frames
- **Notes:** Section label, 464x20, label 12/600 in color.text.secondary. 42 instances on settings, cluster, file, summary and history frames.

## Local cluster

### `cmp / cluster-block` → `ClusterBlock`

- **Term / kind:** cluster block · single master · 1152 × 774
- **States present:** `default` (no variant property)
- **Overridable text:** `sec-members` (12/600, "MEMBERS") · `cap-members-0` (11/600, "DEVICE") · `cap-members-1` (11/600, "ROLE") · `cap-members-2` (11/600, "OWNS") · `cap-members-3` (11/600, "CONTROLS") · `cap-members-4` (11/600, "TRANSPORT") · `cap-members-5` (11/600, "STATE") · `member-0/name` (16/600, "LP-XPS 15 · laptop · id 8f3c") · `member-0/role` (12/600, "Main") · `member-0/owns` (13/400, "owns Trainer") · `member-0/controls` (13/400, "controls Trainer") · `member-0/fence` (12/400, "Wired") · `member-0/state` (12/600, "writes") · `member-1/name` (16/600, "Pixel 8 · phone · id a41f") · `member-1/role` (12/600, "Mirrored") · `member-1/owns` (13/400, "owns HR strap") · `member-1/controls` (13/400, "—") · `member-1/fence` (12/400, "Wi-Fi") · `member-1/state` (12/600, "read-only") · `member-2/name` (16/600, "Tab S6 · tablet · id b07d") · `member-2/role` (12/600, "joining") · `member-2/owns` (13/400, "—") · `member-2/controls` (13/400, "—") · `member-2/fence` (12/400, "Wi-Fi") · `member-2/state` (12/600, "snapshot 68 %") · `sec-quorum` (12/600, "QUORUM") · `cmp / chip-status/label` (12/600, "Quorum 2 of 3") · `store-line` (13/400, "STORE — complete replica on every member…") · `sec-leases` (12/600, "LEASES — one per peripheral · BLE traine…") · `cap-leases-0` (11/600, "PERIPHERAL") · `cap-leases-1` (11/600, "ROLE") · `cap-leases-2` (11/600, "OWNER") · `cap-leases-3` (11/600, "CONTROLLER") · `cap-leases-4` (11/600, "FENCE") · `cap-leases-5` (11/600, "TTL") · `lease-0/name` (16/600, "Trainer · Tacx NEO 2T · ●●● · −52 dBm") · `lease-0/role` (12/600, "lease") · `lease-0/owns` (13/400, "LP-XPS 15") · `lease-0/controls` (13/400, "LP-XPS 15 · control") · `lease-0/fence` (12/400, "fence 41") · `lease-0/state` (12/600, "2.1 s left") · `lease-1/name` (16/600, "HR strap · Polar H10 · ●●○ · −66 dBm") · `lease-1/role` (12/600, "lease") · `lease-1/owns` (13/400, "Pixel 8") · `lease-1/controls` (13/400, "Pixel 8 · read") · `lease-1/fence` (12/400, "fence 12") · `lease-1/state` (12/600, "2.8 s left") · `lease-2/name` (16/600, "Power meter · 4iiii") · `lease-2/role` (12/600, "lost") · `lease-2/owns` (13/400, "no member in reach") · `lease-2/controls` (13/400, "—") · `lease-2/fence` (12/400, "—") · `lease-2/state` (12/600, "re-claim") · `sec-replica` (12/600, "REPLICATION — settings, athlete values, …") · `cap-replica-0` (11/600, "DEVICE") · `cap-replica-1` (11/600, "ROLE") · `cap-replica-2` (11/600, "LAST CONVERGED") · `cap-replica-3` (11/600, "PENDING") · `cap-replica-5` (11/600, "STATE") · `replica-0/name` (16/600, "LP-XPS 15") · `replica-0/role` (12/600, "Main") · `replica-0/owns` (13/400, "0.2 s ago") · `replica-0/controls` (13/400, "0 changes") · `replica-0/fence` (12/400, "—") · `replica-0/state` (12/600, "current") · `replica-1/name` (16/600, "Pixel 8") · `replica-1/role` (12/600, "Mirrored") · `replica-1/owns` (13/400, "0.4 s ago") · `replica-1/controls` (13/400, "2 changes") · `replica-1/fence` (12/400, "—") · `replica-1/state` (12/600, "sending") · `replica-2/name` (16/600, "Tab S6") · `replica-2/role` (12/600, "joining") · `replica-2/owns` (13/400, "—") · `replica-2/controls` (13/400, "snapshot 1.2/1.8 MB") · `replica-2/fence` (12/400, "—") · `replica-2/state` (12/600, "68 %")
- **Tokens referenced:** `color.bg.raised`, `color.border.subtle`, `color.status.success`, `color.text.disabled`, `color.text.primary`, `color.text.secondary`
- **Nested instances:** `cmp / cluster-row-wide`, `cmp / chip-status`
- **Requirements served:** `CLU-03`, `CLU-06`, `CLU-07`, `CLU-08`, `CLU-12`, `CLU-23`, `DSN-10`
- **Instances:** 135 in 5 frames
- **Notes:** Laptop cluster block, 1152x774: MEMBERS table (3 rows x name/role/owns/controls/fence/state), QUORUM line with a nested chip-status, LEASES table (3 rows x name/role/owns/controls/fence/state), REPLICATION table (3 rows). 77 text layers (including the nested chip-status label); 135 instances in 5 DSN-10 frames.

### `cmp / cluster-row-phone` → `ClusterRowPhone`

- **Term / kind:** cluster row · single master · 358 × 64
- **States present:** `default` (no variant property)
- **Overridable text:** `name` (15/600, "LP-XPS 15 · laptop") · `meta` (12/400, "Main · owns Trainer") · `state` (12/600, "writes")
- **Tokens referenced:** `color.border.subtle`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `CLU-03`, `CLU-12`, `DSN-10`
- **Instances:** 240 in 5 frames
- **Notes:** Phone cluster row, 358x64: name (15/600), meta (12/400), state (12/600). 240 instances across the five phone cluster frames.

### `cmp / cluster-row-wide` → `ClusterRowWide`

- **Term / kind:** cluster row · single master · 1152 × 56
- **States present:** `default` (no variant property)
- **Overridable text:** `name` (16/600, "LP-XPS 15 · laptop") · `role` (12/600, "Main") · `owns` (13/400, "owns Trainer") · `controls` (13/400, "controls Trainer") · `fence` (12/400, "fence 41") · `state` (12/600, "0.2 s ago · current")
- **Tokens referenced:** `color.border.subtle`, `color.status.success`, `color.text.disabled`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `CLU-03`, `CLU-07`, `CLU-16`, `CLU-18`, `CLU-23`, `DSN-10`
- **Instances:** 1143 in 15 frames
- **Notes:** Laptop cluster row, 1152x56: name, role, owns, controls, fence, state. 1143 instances across 15 cluster frames.

## Ride readouts

### `cmp / stat-power` → `StatPower`

- **Term / kind:** stat · single master · 360 × 128
- **States present:** `default` (no variant property)
- **Overridable text:** `label` (11/400, "POWER · NOW") · `value` (64/700, "206") · `unit` (24/600, "W") · `delta` (15/400, "+3 W · effective FTP 225 W")
- **Tokens referenced:** `color.status.success`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** `LIVE-01`, `LIVE-03`, `LIVE-06`
- **Instances:** 90 in 18 frames
- **Notes:** Live power stat, 360x128: label (11/400), value (64/700), unit (24/600), delta (15/400). 90 instances in 18 laptop ride frames.

### `cmp / stat-target` → `StatTarget`

- **Term / kind:** stat · single master · 360 × 68
- **States present:** `default` (no variant property)
- **Overridable text:** `text-block/label` (11/400, "TARGET · Z3 · ENFORCED IN ERG") · `text-block/value` (32/600, "203 W") · `zone-block/zone-label` (12/600, "Z3")
- **Tokens referenced:** `color.text.primary`, `color.text.secondary`, `zone.z3`
- **Requirements served:** `LIVE-01`, `LIVE-03`, `ANA-11`, `ERG-01`, `WKT-29`
- **Instances:** 126 in 18 frames
- **Notes:** Target stat, 360x68: text-block/label (11/400, 'TARGET - Z3 - ENFORCED IN ERG'), text-block/value (32/600), zone-block/zone-label (12/600) on zone.z3.

### `cmp / stat-trio` → `StatTrio`

- **Term / kind:** stat · single master · 360 × 96
- **States present:** `default` (no variant property)
- **Overridable text:** `cell-0/cell-0-label` (11/400, "HEART RATE") · `cell-0/cell-0-value` (32/600, "148") · `cell-0/cell-0-sub` (12/400, "bpm") · `cell-1/cell-1-label` (11/400, "CADENCE") · `cell-1/cell-1-value` (32/600, "88") · `cell-1/cell-1-sub` (12/400, "rpm") · `cell-2/cell-2-label` (11/400, "INTERVAL LEFT") · `cell-2/cell-2-value` (32/600, "8:30") · `cell-2/cell-2-sub` (12/400, "of 10:00")
- **Tokens referenced:** `color.text.primary`, `color.text.secondary`
- **Requirements served:** `LIVE-01`, `LIVE-04`, `LIVE-10`
- **Instances:** 234 in 18 frames
- **Notes:** Three-cell stat row, 360x96: HEART RATE / CADENCE / INTERVAL LEFT, each label 11/400, value 32/600, sub 12/400.

### `cmp / current` → `CurrentBlock`

- **Term / kind:** current block · single master · 360 × 72
- **States present:** `default` (no variant property)
- **Overridable text:** `main-row/name-block/current-name` (15/600, "SWEET SPOT") · `main-row/name-block/current-sub` (12/400, "203 W · 90 % FTP") · `main-row/current-duration` (18/600, "10:00")
- **Tokens referenced:** `color.accent.brand`, `color.bg.raised`, `color.border.subtle`, `color.text.primary`, `color.text.secondary`, `zone.z3`
- **Requirements served:** `LIVE-04`, `WKT-12`, `WKT-29`
- **Instances:** 180 in 18 frames
- **Notes:** Current block card, 360x72: current-name (15/600), current-sub (12/400), current-duration (18/600) on color.bg.raised with a zone colour accent.

### `cmp / overview` → `OverviewStrip`

- **Term / kind:** overview strip · single master · 984 × 64
- **States present:** `default` (no variant property)
- **Overridable text:** `ov-label-0` (11/400, "WU") · `ov-label-1` (11/400, "SS") · `ov-label-2` (11/400, "EC") · `ov-label-3` (11/400, "SS") · `ov-label-4` (11/400, "EC") · `ov-label-5` (11/400, "SS") · `ov-label-6` (11/400, "CD")
- **Tokens referenced:** `color.text.primary`, `color.text.secondary`, `zone.z1`, `zone.z2`, `zone.z3`
- **Requirements served:** `LIVE-04`, `LIVE-11`
- **Instances:** 288 in 18 frames
- **Notes:** Block overview strip, 984x64: seven ov-label-* labels (11/400) over zone-coloured segments (zone.z1/z2/z3). The laptop counterpart of the phone's zone progress bar.

### `cmp / session-strip` → `SessionStrip`

- **Term / kind:** session strip · single master · 358 × 64
- **States present:** `default` (no variant property)
- **Overridable text:** `cell-1/caption` (11/400, "TIME") · `cell-1/value` (15/600, "32:14") · `cell-2/caption` (11/400, "WORK") · `cell-2/value` (15/600, "412 kJ") · `cell-3/caption` (11/400, "AVG W") · `cell-3/value` (15/600, "218 W") · `cell-4/caption` (11/400, "CADENCE") · `cell-4/value` (15/600, "91 rpm") · `cell-5/caption` (11/400, "LEFT") · `cell-5/value` (15/600, "17:46")
- **Tokens referenced:** `color.border.subtle`, `color.text.primary`, `color.text.secondary`
- **Requirements served:** _none_
- **Instances:** 0 in 0 frames
- **Notes:** Five-cell session strip, 358x64: TIME / WORK / AVG W / CADENCE / LEFT with caption (11/400) + value (15/600). 0 instances - the five-cell strip on L03 Ride is hand-built; no requirement row names this strip.

## Gaps

### Masters with no requirement

| Master | Code name | Instances / frames | Why it has no requirement |
|---|---|---:|---|
| `cmp / statement-block` | `StatementBlock` | 63 / 5 | Only in DSN-10 statement panels (DSN-10 Parity - laptop and four cluster spec frames). It is a documentation text block inside design frames, not a product surface; keep it out of the code contract or retire it from COMPONENTS. |
| `cmp / tab-bar` | `TabBar` | 0 / 0 | 0 instances. No requirement row names a phone tab bar; the tab bars on 01 Home and 13 History are hand-built. Adopt it (phone navigation shell) or retire it. |
| `cmp / session-strip` | `SessionStrip` | 0 / 0 | 0 instances. The five-cell strip on L03 Ride is hand-built; the closest requirements are LIVE-01 (live numbers) and WKT-23 (summary statistics) but neither names this strip. Adopt it on L03 or retire it. |
| `cmp / notice-card` | `NoticeCard` | 0 / 0 | 0 instances. Its surface (expanded notice popover / 236-high notice column) was retired by the operator on 2026-12-13 and NTC-02 forbids a laptop notice dialog; the reserved rail uses cmp / notice-row. Kept as the anatomy record only. |

### Requirements that need a component the file does not have

1. **`LIVE-01`, `WKT-29` — missing master: Gauge (zoned gauge).** The 240-degree zoned gauge: warning-coloured outer thirds, success-coloured middle third equal to the tolerance band, value dot on the arc, target in watts. *Evidence:* LIVE-01 defines the gauge anatomy. WKT-29 records the phone gauge as 358 x 280 at 16,80 with 19 shapes, hand-built inside the frames; no component in the library draws it.
2. **`LIVE-11` — missing master: ZoneProgressBar (multi-colour progress bar).** Time-proportional progress bar coloured per zone segment, completed part whitened. *Evidence:* LIVE-11 requires it directly under the gauge and on the summary; the 12 px zone bar on 04 and the zone bars on 05 / L04 are frame-drawn rectangles, no master.
3. **`LIVE-02`, `LIVE-03` — missing master: RideGraph (two-axis live graph).** The live plot: watts on the left axis (actual solid, plan dashed and tinted in the zone colour as a filled area), heart rate on the right axis, gap band, legend. *Evidence:* LIVE-02/LIVE-03 define the plot; L03 records the graph as 984 x 484 with 59 shapes of frame children. cmp / chart-panel carries furniture only (label, meta, axis unit, ticks) and is instantiated on the four DSN-04 detail frames only - never on a ride screen or the TV.
4. **`WKT-03`, `WKT-04`, `WKT-05` — missing master: WorkoutProfile (thumbnail and full-size profile).** Generated segment/repeat profile: thumbnail in the library row, full-size profile with segment boundaries and repeat-group brackets in the detail. *Evidence:* WKT-05 requires runtime generation from template data; every library row preview and the four DSN-04 detail profiles are frame children. cmp / chart-panel supplies the panel furniture, not the profile.
5. **`DSN-06`, `DATA-03` — missing master: FilterBar / FilterChip.** History filter controls: date range and template filter (and sort), used on 13 History, L12 History and DSN-06 Rides filtered. *Evidence:* cmp / interval-chip - named for the ride interval indicator - is text-overridden to 'ALL TEMPLATES' on L12 History, 13 History and the DSN-06 frames as the template filter chip; L12 History carries no filter or sort control (coverage-matrix 1). No filter master exists.
6. **`PLT-07`, `CLU-02` — missing master: CodeCells / QrPanel (trust-step code).** The six-digit rolling code display (and QR affordance) of the device trust step. *Evidence:* DSN-13 Pair a device - phone draws the code cells as frame children ('OR TYPE THIS CODE', 'Scan a QR code instead'); no master contains a six-digit code or a code cell.
7. **`TV-03`, `TV-11` — missing master: TV density masters (10-foot workout / connect).** The 1920 x 1080 TV surfaces: dominant power number with target and zone, two-axis graph, stats strip at 10-foot density. *Evidence:* TV1 Connect and TV2 Workout instantiate no library component at all (0 instances across 67 masters); the TV typography and graph are hand-built in the two frames.
8. **`SYNC-05`, `DSN-07` — missing master: ConflictFieldList (differing-field rows).** The conflict view's list of differing fields with keep-local / keep-remote-metadata / detach. *Evidence:* No dedicated master; the dialog shells reuse cmp / pref-row for the field lines. Reuse is possible - listed as a naming gap rather than a hard absence.

### Structural and naming gaps (found while reading)

1. Dialog tones are three independent masters (`cmp / dialog`, `cmp / dialog — warning`, `cmp / dialog — danger`), identical anatomy (406 x 190, same four text slots) differing in two fills; there is no `Tone` variant property. The code contract should collapse them into one Dialog with tone = accent | warning | danger.
2. Two components sit outside the `cmp` path: `switch` (44 x 24) and `segmented-3` (358 x 40), so their library names carry no `cmp / ` prefix. Both are in heavy use (22 / 140 instances).
3. The permission row has two masters with two spellings for one concept: `cmp / perm-row` (phone, 358 x 64) and `cmp / permission-row` (laptop, 1152 x 64).
4. `cmp / interval-chip` is named for the ride indicator ('INTERVAL 3 / 7') but is reused as the history template-filter chip through a text override ('ALL TEMPLATES'); the code name proposed is the generic `Chip`.
5. `cmp / sheet` Breakpoint changes the anatomy, not just a value: phone carries a cancel link in the head plus one btn-action and sits on `color.bg.surface`; laptop carries a close glyph plus btn-cancel / btn-primary and sits on `color.bg.raised`. Treat Breakpoint as a size/medium variant, not a tone.
6. `cmp / device-table-row-wide` Density Compact | Regular swaps which signal layer is visible (signal-word in Compact, signal-label in Regular) and changes priority to 15/600 in Compact.
7. Masters that reference zero tokens: `cmp / scale-stepper` (306 instances, 34 frames - raw #A7B1C0, #F2F5F9, #46536A, dimmed #F2F5F9 at 35 %) and `cmp / focus-ring` (raw stroke #5B8CFF although color.focus.ring exists in both themes). The other 65 masters reference at least one token.
8. Three masters have 0 instances on the page: `cmp / tab-bar`, `cmp / session-strip`, `cmp / notice-card`. 64 of 67 components are adopted.
9. The COMPONENTS board also holds 7 `caption / ...` text strips and one `Text` layer; they are board annotations, not components.

## Requirements index

Every requirement ID named above, with the masters that serve it. Omitted IDs are served by no master (see *Requirements that need a component the file does not have* and the coverage matrix for surface-level coverage).

| Requirement | Masters |
|---|---|
| `ANA-11` | `cmp / zone-row`, `cmp / zone-legend-item`, `cmp / stat-target` |
| `ANA-12` | `cmp / stepper`, `cmp / stepper-row`, `cmp / stepper-wide`, `cmp / hr-zone-row` |
| `CLU-03` | `cmp / chip-status`, `cmp / cluster-block`, `cmp / cluster-row-phone`, `cmp / cluster-row-wide` |
| `CLU-04` | `cmp / link-score` |
| `CLU-06` | `cmp / cluster-block` |
| `CLU-07` | `cmp / cluster-block`, `cmp / cluster-row-wide` |
| `CLU-08` | `cmp / cluster-block` |
| `CLU-12` | `cmp / notice-row`, `cmp / cluster-block`, `cmp / cluster-row-phone` |
| `CLU-16` | `cmp / cluster-row-wide` |
| `CLU-18` | `cmp / cluster-row-wide` |
| `CLU-23` | `cmp / cluster-block`, `cmp / cluster-row-wide` |
| `DATA-05` | `cmp / bottom-bar-2`, `cmp / button-secondary`, `segmented-3`, `cmp / dialog — form`, `cmp / sheet`, `cmp / sheet-shell` |
| `DATA-07` | `cmp / dialog`, `cmp / dialog — form`, `cmp / dialog-shell` |
| `DATA-09` | `cmp / dialog — warning`, `cmp / dialog — danger`, `cmp / pref-row-wide` |
| `DATA-10` | `cmp / dialog — warning`, `cmp / dialog — danger`, `cmp / dialog-shell` |
| `DEV-01` | `cmp / list-tile`, `cmp / device-row` |
| `DEV-04` | `cmp / detail-panel`, `cmp / pref-row`, `cmp / device-table-row`, `cmp / device-table-row-wide` |
| `DEV-05` | `cmp / detail-panel`, `cmp / device-table-row`, `cmp / device-table-row-wide` |
| `DEV-08` | `cmp / segmented` |
| `DEV-10` | `cmp / log-row`, `cmp / log-row-wide` |
| `DEV-11` | `cmp / device-row-tile` |
| `DEV-13` | `cmp / detail-panel`, `cmp / device-table-row`, `cmp / device-table-row-wide` |
| `DSN-01` | `cmp / button-secondary`, `cmp / chip-status`, `cmp / dialog — danger`, `cmp / sheet`, `cmp / detail-panel`, `cmp / empty-state`, `cmp / list-tile`, `cmp / pref-row`, `cmp / device-row`, `cmp / device-row-tile`, `cmp / device-table-row`, `cmp / device-table-row-wide` |
| `DSN-02` | `cmp / bottom-bar-3` |
| `DSN-03` | `cmp / bottom-bar-3`, `cmp / notice-badge`, `cmp / notice-row`, `cmp / notice-dialog` |
| `DSN-04` | `cmp / button-primary`, `cmp / chart-panel`, `cmp / device-row-tile` |
| `DSN-05` | `cmp / bottom-bar-2`, `cmp / button-secondary`, `cmp / menu`, `cmp / device-chip` |
| `DSN-06` | `cmp / menu`, `cmp / interval-chip`, `cmp / dialog`, `cmp / empty-state`, `cmp / pref-row-phone`, `cmp / section-label` |
| `DSN-07` | `segmented-3`, `cmp / sync-state-chip`, `cmp / dialog-shell`, `cmp / sheet`, `cmp / sheet-shell`, `cmp / list-tile`, `cmp / pref-row-phone`, `cmp / toggle-row`, `cmp / queue-row` |
| `DSN-08` | `cmp / stepper`, `cmp / stepper-row`, `cmp / stepper-wide`, `cmp / dialog — warning`, `cmp / dialog — danger`, `cmp / pref-row-phone`, `cmp / pref-row-wide`, `cmp / perm-row`, `cmp / permission-row`, `cmp / hr-zone-row`, `cmp / section-label` |
| `DSN-09` | `cmp / empty-state`, `cmp / pref-row-phone`, `cmp / log-row`, `cmp / log-row-wide`, `cmp / cap-row-wide` |
| `DSN-10` | `cmp / laptop-shell`, `cmp / chip-status`, `cmp / link-score`, `cmp / dialog-shell`, `cmp / section-label`, `cmp / cluster-block`, `cmp / cluster-row-phone`, `cmp / cluster-row-wide` |
| `ERG-01` | `cmp / notice-row`, `cmp / stat-target` |
| `ERG-02` | `cmp / notice-dialog` |
| `ERG-03` | `cmp / notice-row` |
| `LIVE-01` | `cmp / stat-power`, `cmp / stat-target`, `cmp / stat-trio` |
| `LIVE-03` | `cmp / stat-power`, `cmp / stat-target` |
| `LIVE-04` | `cmp / bottom-bar-3`, `cmp / interval-chip`, `cmp / stat-trio`, `cmp / current`, `cmp / overview` |
| `LIVE-06` | `cmp / stat-power` |
| `LIVE-10` | `cmp / stat-trio` |
| `LIVE-11` | `cmp / overview` |
| `LIVE-12` | `cmp / bottom-bar-2`, `cmp / bottom-bar-3`, `cmp / button-primary`, `cmp / dialog — form` |
| `NFR-23` | `cmp / focus-ring` |
| `NFR-27` | `cmp / notice-dialog` |
| `NFR-29` | `cmp / notice-badge` |
| `NFR-30` | `cmp / notice-row` |
| `NFR-59` | `cmp / scale-stepper` |
| `NFR-63` | `cmp / screen-header`, `cmp / screen-header-phone`, `cmp / nav-rail`, `cmp / laptop-shell` |
| `NTC-01` | `cmp / notice-badge`, `cmp / notice-row`, `cmp / notice-dialog` |
| `NTC-02` | `cmp / notice-badge`, `cmp / notice-dialog`, `cmp / dialog-shell` |
| `NTC-04` | `cmp / notice-row`, `cmp / notice-dialog` |
| `PLT-01` | `cmp / screen-header-phone` |
| `PLT-02` | `cmp / screen-header`, `cmp / nav-rail`, `cmp / laptop-shell` |
| `PLT-08` | `cmp / pref-row-wide` |
| `PLT-12` | `cmp / cap-row-wide` |
| `PLT-15` | `cmp / bottom-bar-2`, `cmp / button-primary`, `cmp / button-secondary`, `cmp / device-row-tile` |
| `PLT-16` | `cmp / bottom-bar-2`, `cmp / button-primary` |
| `PLT-17` | `cmp / stepper` |
| `PLT-21` | `cmp / button-primary`, `cmp / button-secondary`, `cmp / list-tile`, `cmp / perm-row`, `cmp / permission-row` |
| `PLT-22` | `cmp / list-tile`, `cmp / perm-row`, `cmp / permission-row` |
| `SYNC-02` | `cmp / sync-state-chip`, `cmp / queue-row` |
| `SYNC-05` | `cmp / sync-state-chip`, `cmp / dialog`, `cmp / dialog-shell`, `cmp / sheet`, `cmp / sheet-shell` |
| `SYNC-06` | `cmp / sync-state-chip`, `cmp / queue-row` |
| `SYNC-07` | `cmp / chip-status`, `cmp / sync-state-chip`, `cmp / queue-row` |
| `SYNC-08` | `cmp / sheet`, `cmp / sheet-shell` |
| `SYNC-16` | `segmented-3`, `switch`, `cmp / pref-row`, `cmp / pref-row-wide`, `cmp / toggle-row` |
| `TV-11` | `cmp / focus-ring` |
| `WKT-04` | `cmp / chart-panel`, `cmp / zone-legend-item` |
| `WKT-12` | `cmp / bottom-bar-2`, `cmp / bottom-bar-3`, `cmp / current` |
| `WKT-13` | `cmp / dialog — form` |
| `WKT-16` | `cmp / stepper`, `cmp / stepper-row`, `cmp / stepper-wide` |
| `WKT-17` | `cmp / segmented` |
| `WKT-18` | `cmp / segmented` |
| `WKT-19` | `cmp / scale-stepper` |
| `WKT-21` | `switch`, `cmp / toggle-row` |
| `WKT-23` | `cmp / device-chip`, `cmp / zone-row` |
| `WKT-25` | `cmp / pref-row-wide` |
| `WKT-26` | `cmp / ride-topbar` |
| `WKT-29` | `cmp / ride-topbar`, `cmp / segmented`, `cmp / scale-stepper`, `cmp / stat-target`, `cmp / current` |

---

## Sources and method

- **Live read (2026-12-16):** `penpot.library.local.components` (67 entries; `mainInstance()`, `variantProps`, `path`/`name`); variant main instances enumerated from the children of each container board; every master tree walked for text layers (`type === 'text'`), `shape.tokens` and `visible`; instance counts from a walk of all 170 page roots excluding `COMPONENTS`, attributing each instance to `component().path/name`.
- **Token catalog read (same call series):** sets `core` 25, `zone` 8, `theme.dark` 30, `theme.light` 30 = **93 tokens**. Authored values come from `token.value`; `resolvedValue` returns the active theme's value and must not be used for the inactive set. This supersedes the **67 tokens** figure measured on 2026-12-12 (`docs/penpot/tokens.md`), which predates the zone-role, series and scrim tokens.
- **Requirements:** IDs parsed from the feature tables, the NFR table and the DSN table of `docs/requirements.md`; mapping was checked against that ID set (an unknown ID fails the build).
- **Rebuild:** `docs/design-system/component-contract.json` is generated; this markdown is generated from the same data, so the two cannot drift apart.
