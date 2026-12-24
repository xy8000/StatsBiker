# Design QA checklist

Every rule below was bought with an operator correction. A screen that breaks one of them
is not "a matter of taste" — it is the same defect coming back. Check a frame against this
list before calling it done.

## One fact, one place

- [ ] **No clock in the ride topbar.** Elapsed and remaining live together in the session
      strip, with work, average power and average cadence — five cells, one row.
- [ ] **No duplicate value on a frame.** `37:30` appears once, `12:30` appears once,
      zone figures appear once. A number shown twice is a number that can disagree with
      itself.
- [ ] **One interval counter.** The queue header says `5/7 done`; there is no second chip
      in the topbar.
- [ ] **One primary action per view.**

## Units, columns, alignment

- [ ] **Every value carries its unit** — `218 W`, `142 bpm`, `87 rpm`, `02:41 min`.
- [ ] **Both columns are captioned** `NOW` and `AVG`, 12/600, sitting as the first line of
      the block 22 px above the first row — no rule under them.
- [ ] **A column is one x-range**: numeric header and cells share a right edge; text header
      and cells share a left edge; a duration is right-aligned like any other number.
- [ ] **Rows of a different kind are separated by air** (8 px), never by a 1 px fence.
- [ ] **Clusters share one baseline.** In the topbar everything centres on y=28; in a bar,
      everything centres on the bar's mid-line.
- [ ] **Even spacing is measured from the content**, not from a fixed step — chips are laid
      out by their own width with equal gaps.

## The chart

- [ ] **The whole workout is on screen**, at any length; no window, no zoom.
- [ ] **The power trace is loud, the plan is quiet**: trace 2 px series colour at 100 %; plan
      as a **dashed** 1.5 px line at 45 % over **block tints at ~34 %** in zone colours.
- [ ] **Zone colour marks time, not height** — one filled column per block, never horizontal
      bands by watt range.
- [ ] **The target is stepped**, never one flat line.
- [ ] **The trace shows ERG wobble**: ±8–15 W around the target, crossing the line, rarely
      on it.
- [ ] **Heart rate overlays the power plot** on its own right axis (60–200 bpm); no second
      lane under zero.
- [ ] **Every horizontal gridline carries its number** on the axis it belongs to.
- [ ] **No value pill and no dot in the plot.** A bare 1 px line may mark *now*.
- [ ] **Labels never overlap**; where interval boundaries collide, the next active one is
      labelled.
- [ ] **No NP, no IF, no TSS anywhere** (DATA-14).

## Devices and states

- [ ] **Function first, product second**: `Trainer · Kickr`, `Power · Assioma`,
      `Heart rate · Garmin HRM` — in the rail strip, the ride bar and every table.
- [ ] **Status is a dot plus a word**, never colour alone.
- [ ] **`N.A.` for a missing source**, in the same slot and size the value would have had —
      never `0`, never blank, never a sentence like "power not supplied".
- [ ] **No gap list.** Sensor gaps are recorded, never surfaced.
- [ ] **A free ride keeps the gauge**, greyed only while no watt target exists (no zone colours, no delta line); once a manual target is set the band, dot and delta are drawn (#348).

## Structure

- [ ] **The library opens with `YOUR WORKOUTS`**, then 30 / 60 / 90 / 120 minutes, one
      session per slot.
- [ ] **Ride screens are full screen** (no rail); every other laptop screen keeps it.
- [ ] **The whole row is the target** — no `›` affordance in rows.
- [ ] **Empty groups stay visible** with one line of text; nothing is silently hidden.
- [ ] **Every child sits inside its parent**; content ends at 828 (phone) / 876 (laptop).
