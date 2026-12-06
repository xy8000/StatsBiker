# StatsBiker — Laptop Ride Screen: Design Brief

Scope: `L03 Ride`, `L05 Free ride`, 1440×900. Mobile untouched except §6.

## 1. Market review

| Product | On screen / how the trace is drawn | Measurably good | Measurably bad |
|---|---|---|---|
| **TrainerRoad** | Power, target, target bar, interval-average dot, interval + total time, HR, cadence, interval-summary card. Profile with yellow "now" line, green target, red HR, yellow power.[1] | Number smoothed, trace not: the 1–30 s average applies to the data field only, "does not apply to the actual graph".[2] | Three series on one axis at workout scale; a 5 s surge is sub-pixel. |
| **Zwift** | Workout blocks with completion star, title + remaining, centre display pairing target and output with block progress, chosen metrics, W/kg–RPM graph, minimap.[3] | Blocks are always visible and report *completion*, not just the plan. | Graph is decorative: no axes, no sample detail; game HUD louder than data. |
| **Wahoo SYSTM** | Planned-interval graph colour-coded by 4DP (blue ≤FTP, yellow MAP, orange AC, magenta NM), FTP threshold line, scrubbable bar when paused.[4] | Colour reuses a system the athlete already learned; scrubbing is real navigation. | Shows the plan, not the ride; effort colour and zone colour share one channel. |
| **Rouvy** | Segments top-left; metrics bottom-left; workout profile along the bottom with position; time top-right; skip and resistance bottom-right.[5] | Profile doubles as the interval map — position always answerable. | Numbers small and cornered; a ~40 px strip cannot show a sprint. |
| **intervals.icu** | Analysis only: "as is" or moving average, defaults 3/10/30 s plus custom windows.[6] Data is an interpolated 1 s stream; scripts use 5 s averages "because power data is spikey".[7] | "As is" exists — truth is one click away. | Defaults smooth surges away; nothing live. |
| **Strava (live)** | Replaces the recording screen with a segment notification and avatar comparison.[8] | One decision at a time. | Hides every ride number for the segment; no trace. |
| **Peloton** | Metric tiles along the bottom, each hideable, optional Power Zone bar; classes target *ranges* of cadence/resistance, not watts.[9][10] | Ranges, not points — how a body holds an effort. | No power-over-time trace: a surge is invisible the moment it ends. |
| **ZwiftPower** | Post-race analysis; live figures acknowledged as inaccurate, replaced by the .fit file later.[11] | Provisional data is admitted to be provisional. | The provisional number looks like the final one. |

The credible apps smooth the *number* and keep the *trace* raw.[2] Structure is shown as blocks or a profile strip, not a row list.[3][5] And nobody renders a per-second trace at workout scale — everyone compresses to a profile, which is why sprints vanish everywhere. That gap is worth owning.

## 2. Rules

**R1 — 1 Hz is sub-pixel at workout scale; the window is the bug.** 50 min = 3000 samples. Today's 464 px chart is 6.5 s/px: a 5 s sprint is 0.77 px, before any smoothing. A full-width 904 px plot is 3.3 s/px — still 1.5 px. Only a short window tells the truth: 904 px over 5 min is **3.0 px per sample, 15 px per sprint**. So: 5-minute live window 1:1, plus a whole-workout overview read as shape.

**R2 — Decimation is honest only if it keeps extremes.** One column per pixel, min *and* max; never average, never every nth point. A 12 W spike averaged with a 5 W neighbour reads 8.5 W and disappears across a thousand samples.[12] LTTB only for shape-only overviews.

**R3 — Never smooth the chart.** A 3 s average on a 5 s surge mixes the peak with the seconds either side: 600 W reads ≈450–470 W and the shoulders round off. At 3.3 s/px it smears across two pixels — two lies stacked. Smoothing belongs to the readout (R8).[2]

**R4 — A dropout is a gap, not a value.** No interpolation, no hold-last-value, no zero.

**R5 — Full-screen means the rail goes, not the exits.** Drop the 216 px rail on L03/L05: 15 % of canvas, 0 % of attention. The brand mark and five nav items go; the workout name becomes the only identity, and the topbar keeps exit, menu, and device state. Navigation is **locked** during a ride — Home/Library/History/Settings unreachable, because mid-effort misclicks have no upside and an abandoned interval is unrecoverable. Exits: hold the top-left chevron 700 ms; `Esc` twice (OS fullscreen, then end-ride sheet); `⌘/Ctrl+K` palette after the ride; `⌘/Ctrl+1…4` work everywhere except mid-ride. Rail returns on the summary.

**R6 — One primary action.** Pause is the only filled brand control. End is outline + 800 ms hold; Lap is tertiary.

**R7 — Hierarchy for 2 m.** At two metres: 11 px texture, 15 px label, 24 px readable, 32 px glanceable, 64 px the answer. Tier 1 power 64, target 32, interval left 32. Tier 2 HR, cadence, chart shape, next interval. Tier 3 arm's length only: labels, elapsed, IF/TSS/kJ, device chips.

**R8 — Numbers must not jitter.** Tabular figures; fixed-width slots so "998" and "1002" share a box; unit in its own 32 px slot; no odometer, no per-sample colour flash. Big number shows a 3 s average (setting 0/1/3/5/10 s); the chart stays raw.[2]

**R9 — Zones are context; series are lines.** Zone colour only as a 3 px row edge, the target-band fill, a zone chip. Series keep fixed identity: power `#5B8CFF`, target `#A7B1C0` at 60 %, HR `#F2F5F9` at 55 % in its own lane. Never colour a trace by the zone it crosses.

**R10 — Two lanes, one time axis.** Stacked power/HR lanes beat twin y axes: twin scales imply a correlation the data lacks and make the eye guess gridlines.

**R11 — The interval list is a queue, not an archive.** Current pinned in the top third, next 3–4 below, finished collapsed to "3 done · 42:10". Auto-follow on; scrolling detaches it, a "follow" pill resumes after 10 s.

**R12 — Direct labels beat legends.** Label lanes in place ("POWER", "HR", "210 W target" at the band's end); no legend box. Hover names every series and value at that x.

**R13 — Every state is designed.** Paused, ending, dropout, N.A., free ride each specify number, chart, controls (§5).

## 3. Layout — L03 Ride (1440×900)

Canvas `#0E1116`, no rail. 32 px margin and gutters.

| Region | x | y | w | h | Contents |
|---|---|---|---|---|---|
| Topbar | 0 | 0 | 1440 | 56 | Exit 32,16,24,24 · name 18/24 at 68,16 · "3 / 9" chip · elapsed/remaining 24/32 tabular to 1336 · device dot · "…" 1376,16,32,32 |
| **A** Power | 32 | 88 | 360 | 128 | "POWER" 11/16 · digits 64/72 in 232×72 at 32,112 · "W" 24 at 272,140 · delta 15/24 at 32,192 |
| **B** Target | 32 | 232 | 360 | 68 | "TARGET · Z4" 11/16 · value 32/40 · 4 px zone chip right |
| **C** Trio | 32 | 316 | 360 | 96 | Cells 120 wide at x 32/152/272: label 11/16, value 32/40, sub 12/16 — HR · CADENCE · INTERVAL LEFT |
| **D** Intervals | 32 | 436 | 360 | 376 | Header 28 · current 72 (name, chip, target, 2 px progress) · 4 rows × 48 · footer "4 more · 21:40" |
| **E** Chart | 424 | 88 | 984 | 484 | `#161B22`, r12. Plot 488–1392 (904): power lane 112–400, HR lane 404–516, x labels 520–544 |
| **F** Overview | 424 | 596 | 984 | 64 | Whole workout at 904 px, interval ticks, position cursor, "50:00" 11/16 |
| **G** Session | 424 | 684 | 984 | 104 | ELAPSED · IF · TSS · kJ, values 26/32 tabular, labels 11/16 |
| Bottom bar | 0 | 812 | 1440 | 88 | Pause 32,832,128,48 · Lap 176,832,96,48 · End 288,832,96,48 (hold) · ERG/SIM 1200,832,176,40 · devices 1032 |

Chart gets 984×484 (36 % of canvas); numbers 360 (25 %), interval list sharing that column instead of a third rail.

**L05 Free ride:** B becomes "GRADE +3.2 %", no target; D becomes laps plus a 5 s/1 min/5 min best-power ladder; F becomes elevation; E defaults to 3 min with 1/3/10 selectable; bottom bar swaps ERG/SIM for gradient ± and gearing. Pause stays primary.

## 4. Chart specification

| Item | Spec |
|---|---|
| Ingest | 1 Hz per device, raw samples with source and timestamp; render raw |
| Window | Live: rolling 300 s, right edge = now, 3.0 px/sample. Overview: whole ride, min/max per column |
| Power stroke | 2 px `#5B8CFF`, round joins, no spline, no fill. Never under 1.5 px — hairlines vanish at 2 m on `#161B22` |
| Target | Band, not line: ±2.5 % filled at 10 % `#A7B1C0`, 1 px dashed centreline. ERG holds ±2–3 W; a hairline invites chasing noise |
| HR | Own lane, 1.5 px `#F2F5F9` at 55 %, 8 % fill; absent without a strap |
| Axes | Power: 64 px left gutter, 0 → max(1.25 × interval peak, 400) rounded to 50; no right axis. HR: 60–200 bpm, tick 20 |
| Ticks | 50 W (100 W above 400), labels 11/16 `#A7B1C0`, right-aligned; x every 30 s as `−4:00 … now` |
| Grid | Horizontal only, 1 px `#232A33` at 50 %; vertical only at interval boundaries, 1 px dashed |
| Cursor | 2 px `#F2F5F9` at right edge, 6 px dot, value pill 24×20 offset 8 px left so it never clips |
| Labels | "POWER"/"HR" top-left of each lane, 11/16; target band labelled once at its right end |
| Legend | None; hover readout (row G) lists series and values at x |
| Dropout | Gap > 3 s breaks the polyline: 6 px blank, dotted 1 px `#6E7A8A` floor stub, amber chip "HR 0:12" counting up |
| Overview | 40 px bars, min/max per column, zone tint 14 %, 2 px cursor, 1 px interval ticks |
| Hover | Hover gives a crosshair and the readout at that x, no click. **No zoom and no window:** the whole ride is always on screen (operator decision, 2026-12-06) |

## 5. States

| State | Numbers | Chart | Controls |
|---|---|---|---|
| **Paused** | Hold last value at 60 %; time frozen | 55 % scrim, "PAUSED" 32/40; >5 s leaves a divider "paused 0:42" | Resume primary; End stays hold; no samples appended |
| **Interval ending** (T−10 s) | Interval-left turns `#5B8CFF`; 2 px bar fills under it | Next-band preview fades in at the power lane's right edge | Chip above D "NEXT 4:00 @ 240 W Z5"; one beep at 3‑2‑1 |
| **Device dropout** | `N.A.` in the value slot, same size, `#A7B1C0` — never 0, never blank | Break + dotted stub; HR lane shows "no HR" 11/16 | Amber chip counts up; ERG badge reads "free ride" if the trainer drops |
| **N.A. HR** | `N.A.` 32/40 tabular, no unit, no dash | Lane empty, axis retained so it doesn't collapse | HR toggle in "…" |
| **SIM free ride** | No target; GRADE replaces it; delta hidden | No chart during a ride at all (2026-12-06); numbers only | SIM active; gradient ± replaces intensity ± |
| **Ended** | Duration, NP, IF, TSS, kJ | Full ride, same min/max honesty | Rail returns; Save primary |

## 6. What stays on mobile

Mobile keeps its layout, rail, and stacked metrics — judged good, and 390 px cannot hold two lanes. It inherits only device-independent laws: raw 1 Hz with no spline (R3), min/max on compressed views (R2), gap-not-value dropouts (R4), `N.A.` in the value slot, tabular figures (R8), and the pause / interval-end / dropout states. It does **not** inherit the 5 min window (390 px over 5 min is 1.2 px/sample; 90 s ≈ 3.8 px/sample is the mobile equivalent), the two-lane split, the nav lock, or hover and keyboard.

## Sources

[1] https://support.trainerroad.com/hc/en-us/articles/201974500-Live-Workout-Display-Explained
[2] https://support.trainerroad.com/hc/trainerroad-support/articles/360058653391-how-does-power-smoothing-work
[3] https://support.zwift.com/en_us/using-the-heads-up-display-when-working-out-HkdGPmSJGl
[4] https://support.wahoofitness.com/hc/en-us/articles/4402733509522-Interpreting-the-Workout-Graph
[5] https://support.rouvy.com/hc/en-us/articles/33398875835921-Workouts-in-ROUVY
[6] https://forum.intervals.icu/t/graphic-smoothing/125964
[7] https://forum.intervals.icu/t/plotting-custom-power-frequency-distribution-chart-for-activities/49202
[8] https://support.strava.com/en-us/articles/15402065-how-do-live-segments-work-on-strava
[9] https://www.pelobuddy.com/new-ui-bike-tread
[10] https://support.onepeloton.com/s/article/Peloton-Workouts-Target-Metrics?language=en_US
[11] https://forums.zwift.com/t/difference-in-watt-between-zwift-and-zwiftpower/613941
[12] https://scichart.com/documentation/js/current/learn/big-data/downsampling
