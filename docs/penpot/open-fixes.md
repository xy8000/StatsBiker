# Open design fixes (operator review, 2026-12-06)

Working list. Each line is an operator comment, kept verbatim in meaning, with the fix
that resolves it. Screens listed by frame name.

## Laptop

1. **L03** — the green device dot in the topbar can go. The device state is already in the
   bottom bar's chips; a second dot in the header is noise. → delete `device-dot`.
2. **L03** — the three-dot menu can go too. → delete `menu`.
3. **L02** — `Back` and `GO` sit too high on the screen. → move both to the content floor
   (footer band at y 800–860), `GO` right-aligned in the right column, `Back` left.
4. **L06 and L07** — the FTP / max-HR steppers are not congruent with the pre-workout
   screen. → one **Stepper component** (44 / 8 / 86 / 8 / 44, label above, bounds below)
   used on `L06`, `L07` and `L02`; no local re-drawing.
5. **L06** — `Continue` sits too high. → footer band, y 800.
6. **L08** — the device table needs the fallback rows: *Fallback power measurement* and
   *Fallback trainer*, next to the primary rows. → add two rows with their own category
   labels and status.
7. **L10** — too much space under the screen name. → name block tightens to a 24 px title
   + 20 px subtitle, content starts 24 px below; the header itself becomes a **component**
   (Screen header: title + subtitle + right slot) reused on `L08`, `L10`, `L12`.
8. **L12** — the `Ride` column icon does not render. → redraw the 16 px ride glyph as a
   path (same family as the rail icons), or drop the column if the row already reads.
9. **L12** — the three-dot menu should be a **component** as well (used on every screen
   header).

## Mobile

10. **01 Home** — the `Settings` tab icon can go. → four tabs: Home · Workouts · History ·
    Ride.
11. **01 Home** — use the footer consistently: an active workout can be **pushed into the
    background** and continues running; a footer strip shows it and returns to the ride.
    Backgrounding never aborts. → add the session footer to `01`, `02`, `13` and the setup
    screens.
12. **08 Setup** — permission rows should use the same **list tile** as `10 Pair device`
    (one tile per item, status on the right), not a bare row with a checkbox. → shared
    `List tile / permission` component.
13. **10 Pair device** — the list tiles have too much empty space. → tile height from 88 to
    72, dot + name on one line, meta on the second, status right.

## Cross-cutting

- Components to define and use, in this order: **Screen header**, **Stepper**,
  **List tile** (device / permission), **Segmented control**, **Menu button**,
  **Device chip**, **Chart**. Definition lives once; instances elsewhere.

## Component library

14. **`stepper` master height** — the master board is 190 × 76, but its `bounds` layer
    starts at y = 68 with height 16, so the master clips the last 8 px of that line;
    placed instances measure 190 × 96 and show it. → set one height for the master (84 to
    fit the bounds line, or 96 to match the instances) and re-place the instances.
