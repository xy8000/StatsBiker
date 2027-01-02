# StatsBiker — requirements analysis

**Status:** draft for review · **Date:** 4 December 2026 · **Supersedes:** nothing
**Companion documents:** [`market-analysis.md`](market-analysis.md) · [`style-guide.md`](style-guide.md) · [`roadmap.md`](roadmap.md)
**Release numbering (2026-12-07):** the product ships as **0.x minors only** — v0.1 Ride, v0.2 History & Export, v0.3 Every trainer, v0.4 Connect, v0.5 Local cluster, v0.6 TV client. There is **no 1.0**: no major release, no horizon marker and no 1.0 milestone. Where this document says "v1" it names the product's first complete scope, not a version number; a later release is written as v0.4, v0.5 or v0.6.
**This revision (2026-01-01):** **the finished-ride power curve shows the ride's own `Ride` line and the all-workouts `Max` line in one graph over a dense 23-duration ladder from 1 s to 6 h.** Operator ask #788: the power curve should compare the ride with the best effort of the device's finished rides. `DATA-15` is amended: the duration ladder is 23 log-spaced durations in the 1-2-3-5 log step — 1, 2, 3, 5, 10, 20, 30, 50, 60 s up to one minute, then whole-minute steps 2, 3, 5, 10, 20, 30, 50, 60, 90, 120, 180, 240, 300, 360 min (1, 2, 3, 5, 10, 20, 30, 50, 60, 120, 180, 300, 600, 1 200, 1 800, 3 000, 3 600, 5 400, 7 200, 10 800, 14 400, 18 000, 21 600 s) — and the ride cap is `min(ride length, 6 h)`; **the ride's own length is the final duration** when it is not on the ladder (capped at 6 h, its best effort the whole-ride mean), so the curve always reaches the ride's end — operator feedback 2027-01-01: a 29:52 ride's curve ended at 20:00 and never showed the ride's own length and average, and the operator clarified the ladder: 1-2-3-5 dense, 60 s explicit, whole-minute steps only after 60 s; the graph carries a `Ride` / `Max` legend and, per ladder duration, **Max** is the pointwise maximum of every counted ride's curve (finalised, no tombstone, not a merged duplicate; origin-independent; the ride being viewed included; a ride without power or shorter than the duration contributes nothing; no point past the longest counted ride or 6 h), recomputed on read and never stored (DATA-06). Max is a fixed all-time best on the finished-ride page — a DATA-15 ride figure, not ANA-01's withdrawn date-range analysis (CAP-05 note). The gate is unchanged: no card without the ride's own curve and Max never alone. The compact power card and the wide ChartPanel carry a caption line stating that the curve is the best average power per duration (mean-max) — copy key `screens.summary.powerCurve.caption` = `Best average power per duration (mean-max).` (operator feedback 2027-01-01: the card must be self-explanatory). No feature row is added or withdrawn: the document still carries **156 feature rows, 145 active** (166 with the ten design features) and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-31):** **the single-ride power curve never rises with duration — the point reported for a standard duration is capped at the point of the next shorter standard duration.** Operator report 2026-12-31 (issue 700): the power curve rises with duration and sits above the 219 W FTP snapshot at every duration. The rise is in the raw definition, not in a defect of the window: a single ride's best mean power is only guaranteed non-increasing between **whole multiples** of one duration (the canonical single-ride counter-example, repeated 5 min at 325 W + 5 min at 162 W, gives 9 min 252 W and 13 min 262 W; Stryd documents the same exception in its own curve), while between the non-multiple standard durations — 20 s→30 s, 2→5 min, 20→30 min, 30→45 min, 45→60 min — the window may average more, from an interval structure or from this document's own 2026-12-30 gap zero-fill (4 s silences every 2 min raise 2→5 min from 195 W to 196 W). Research settled it (TrainingPeaks, Strava, the mean-max definition; Grepiac's monotone-decreasing cap; trainhard #109's objection weighed against it): the mean-max curve stays the definition of a point, and the displayed curve is a **monotone envelope** over the 13-duration ladder, because a capped point is ≤ the raw best of its own duration — a power the ride demonstrably sustained for at least that long, only understated, never overstated. `DATA-15` is amended accordingly; the 13-duration ladder and the 2 s gap-horizon zero-fill are unchanged. The 219 W reading is the ride's own FTP snapshot, not a chart feature: the card draws no threshold line and the Summary screen shows no FTP. The DTO shape, the `sb-ipc` mapping and the UI are unchanged, and no feature row is added or withdrawn: the document still carries **156 feature rows, 145 active** (166 with the ten design features) and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-30):** **the single-ride power curve covers the ride's full length across sample gaps — gap time weighs 0 W instead of ending the curve.** Operator report 2026-12-30 (issue 680), verbatim: *„POWER CURVE feature doesn't seem to work correct. It should provide the full length on the X-Axis. Currently it is just showing the first minute for some unknown reason"*. The curve ended at the ride's longest gap-free stretch because a silence longer than the gap horizon split the series and dropped every longer duration. `DATA-15` (CAP-04) is amended: one power reading stands for at most the gap horizon (twice the 1 Hz sample period — the threshold at which DEV-06 already declares a gap), every other millisecond of `[0, duration_ms)` weighs **0 W** — before the first reading, inside a silence and after the last reading — and a window of each standard duration slides over the whole ride, so a silence dilutes the window as a rest would and the curve carries every standard duration up to `min(ride length, 60 min)` (the hybrid hold-then-zero rule GoldenCheetah, intervals.icu and TrainingPeaks use). A ride without a power source still shows **no curve**; the DTO shape, the `sb-ipc` mapping and the UI are unchanged, and no feature row is added or withdrawn: the document still carries **156 feature rows, 145 active** (166 with the ten design features) and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-29, fifth pass):** **cluster write authority is an on-demand permit, one-shot session actions are events of one shape, every member has the same controls, and scalar updates apply without a replaced-value message.** Operator decisions (2026-12-29, binding): a control pressed on a non-Main is forwarded to the Main and is shown as applied only after the Main's acknowledgement — the control spins while pending, no optimistic apply; after a short timeout (≈ 5 s) the spinner stops, one quiet notice says the action was not applied, and the screen stays as it was (CLU-10, PLT-03); every member shows the same workout screen with every control — pause, `Next`, scaling, stop, ride end (Q18 = c); the cluster elects and heals itself and grants a handover itself with no user action — the user-facing `Take over` action and the `cluster_take_over` command are dropped (Q16 = c, Q65 = a); write authority to a peripheral is an **on-demand permit** requested by its owner when it has something to write, quorum-granted at the next fence, valid briefly, renewed only while values change and released when writing stops; without quorum there is no permit and no write, record-only (CLU-06, CLU-07); everything one-shot — stopping, `Next`, interval end, ride end, pause/resume — is an **event** of one shape (a semantic action name, a unique id and a `requested at` timestamp in the shared state) ordered and applied exactly once by the Main; watts, mode, scale and gear are plain desired values applied by the owning device under a valid permit — the proposal path is removed (CLU-08, CLU-10); when the only owner leaves, authority falls to the best remaining member that owns a peripheral and a returning owner does not preempt (Q22 = b, CLU-11); a non-Main drops values it no longer receives from the Main, the Main drops values received from the secondary device, the overview states `reconnecting cluster`, device info resyncs via the CRDT document and `Skip` stays usable (Q19/Q20); the lossy-link floor is dropped (Q21, Q23 = a); any member may be Main including one without a screen (Q15 = a); pairing allows **ten wrong attempts per code** (CLU-02, Q17 = a). Store replication stays the CLU-21 delta exchange on HLC/LWW — `loro` carries the session state only (Q58 = a); cluster tombstones are pruned under `settings.retention_policy`, which replicates as an LWW setting, with the accepted consequence that a peer offline beyond the window could reintroduce an older deleted ride (`keepForever` is the default and keeps the strict guarantee) (Q60); a newer scalar simply applies — the replaced-value statement is removed from CLU-21 and CLU-23 (`lastReplaced`, `cluster_replication_replaced` and the reconverged replacement line become unneeded; their cleanup is an implementation card); `settings.retention_policy`, `source_priority` and `trainer_gear_watts` replicate as ordinary LWW settings, `remembered_devices`, `last_ridden` and `library_seed` stay device-local; SYNC-15 proposals converge across the cluster. `CLU-02`, `CLU-06`, `CLU-07`, `CLU-08`, `CLU-10`, `CLU-11`, `CLU-20`, `CLU-21`, `CLU-23`, `PLT-03`, §8.7, §13.1 and §11 (Q15–Q23 closed) are amended in place; no feature row is added or withdrawn — the document carries the same **156 feature rows, 145 active** (166 with the ten design features) and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-29, third pass):** **a ride under five minutes asks `Discard` or `Save` when the athlete ends it — the short ride is the athlete's to drop.** Operator decision (2026-12-29), verbatim: *„Brauche in Statsbikers ein feature, dass Workouts unter 5 Minuten nur optional mit der Remote synchronisiert werden. Ein Dialog soll "discard" oder speichern nach dem End workout rendern. Discard verwirft sofort."* (issue #588). The new feature row **`SYNC-18`** (CAP-06, `must`) raises one dialog after the explicit `End workout` of the Paused card (LIVE-12) only — for a ride whose wall-clock duration from the start to the tap, pauses included, is **strictly under 5:00 (300 000 ms)**: a fixed constant in the core, no setting, on every session kind (planned workout, free ride, record-only). **`Discard`** drops the ride at once — never finalised, never stored, no history entry, no upload attempt, nothing queued, no audit row, no tombstone; **`Save`** finalises it once (DATA-02), syncs it like any ride (SYNC-01, SYNC-16) and opens the summary. A ride of 5:00 or more, the natural end of the plan (WKT-22), the guarded leave (PLT-16) and crash recovery raise no dialog and never discard; the core decides whether the dialog is due, and the UI only renders it and sends the action. `LIVE-12`, `WKT-22`, `SYNC-01` and `DATA-02` are amended so no sentence still promises that every ride is finalised. The document now carries **156 feature rows, 145 active** (166 with the ten design features) — counted from the tables by script in this pass, which also corrects the totals carried before (153 / 142) and the two `must` cells of `CAP-01` and `CAP-04` that stood at 12 while their tables carry 13; the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-29, fourth pass):** **one device holds the Intervals.icu key and is the only one that talks to the destination; in a paired cluster the link is one shared link — one owner, one converged configuration, one upload story.** Operator decisions (2026-12-29, binding): a device without the key shows the link read-only as `Connected through cluster · <Device name>` with `Connect on this device` underneath, which asks for the key on this device and takes ownership (dropping the other connection) — the key never travels between devices. Takeover works while the previous owner is offline; a displaced device deletes its key from the OS keystore and its credential record immediately, before any further request, also when it learns of the newer ownership record only on rejoin. The four SYNC-16 switches, the SYNC-15 direction, the field mapping, `source_priority` and `trainer_gear_watts` are ordinary replicated last-writer-wins settings, editable on any paired device and enforced on the key holder; `remembered_devices`, `last_ridden` and `library_seed` stay device-local. Per-ride upload state and remote ID converge, so the history reads one cluster-wide state (Q61 answered: a ride no destination holds reads `local only`); rides recorded on other devices replicate to the key holder and it uploads them, and while it is offline a non-owner's ride waits and shows `pending`. SYNC-15 athlete-value proposals are visible on every paired device and may be accepted or declined on any of them. `SYNC-07`, `SYNC-09`, `SYNC-15`, `SYNC-16`, `PLT-05`, `CLU-20` and `CLU-21` are amended in place; no feature row is added or withdrawn — the document carries the same **156 feature rows, 145 active** (166 with the ten design features) and the NFR set stays **NFR-01…NFR-64**. Plan slice: `docs/planning/cluster-sync-plan.md` §10.
**This revision (2026-12-29, second pass):** **the heart-rate zone block renders like the power-zone block, on its own five-colour HR ramp.** Operator finding 3 of v0.1.25, verbatim: *„Also The HR-Zones are rendered compleatly different than the watt-zones. I would like to render the HR-Zones the same as the watt-zones (including Bar-Chart and table)"* (issue #548). On the finished ride (phone and laptop) the heart-rate block is its own section directly after the power `zones` block with the power block's anatomy — an overline, a static stacked bar over the five band words `h1` … `h5`, the legend key and the 44 px `ZoneRow` band variant (phone) / the four-column `BAND / BPM / TIME / SHARE` table (laptop) — built from the same components (never a copy), with time and share from the DTO only (`durationMs` and the new `sharePermille`), `HR max not set` when a stored ride has no bands, and no block at all on a live summary without bands. The operator answer of the same day fixes the palette: the five ANA-12 bands get their **own** ramp `zone.h1` … `zone.h5` (amber → crimson, light → dark; style guide §13 "Heart-rate zones"), never the power `zone.z*` colours, and the Settings band chips take the same five colours by `data-zone-index`. **ANA-12**'s palette sentence, the **Q35 = b** "neutral chips" design note and the `DSN-05` heart-rate wording are amended accordingly. No feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-29):** **the finished ride page shows the ride's single-ride best-effort (mean-max) power curve (DATA-15, CAP-04).** Operator finding 5 of v0.1.25, verbatim: *„Please add a power Curve"*. The curve is one ride's own power series — best average power over the standard durations 1 s, 5 s, 10 s, 20 s, 30 s, 1 min, 2, 5, 10, 20, 30, 45, 60 min on a logarithmic duration axis, watts linear — computed in the core from the stored raw samples, with a gap rule (to be read with the 2026-12-30 revision: gap time weighs 0 W and never truncates the curve) and no curve without a power source. **This is not a reopening of CAP-05:** the date-range analysis, and with it the mean-max curve across a range of rides (ANA-01), stays withdrawn (2026-12-07); a single ride's best effort is a ride figure and lives under CAP-04.
**This revision (2026-12-28, second pass):** **a failed connect, scan or pair names its reason — never the OS error text.** Operator report F3 (device report 2026-12-28: *„Zudem Fehlt auch hier ein Error Screen, wenn das Pairing night funktioniert hat."* — the BLE device pairing of Add device) asked for a proper failure dialog there. The shared core now carries one nine-word reason vocabulary — `notFound`, `noAdapter`, `permissionDenied`, `busyOtherProgram`, `outOfSlots`, `timeout`, `unsupported`, `deviceRejected`, `unknown` — classified by the BLE adapter from the OS/stack refusal at its edge; the error DTO answers `reason` and that reason's `copyKey` (`screens.pair.reason.<word>`) with the vocabulary's English sentence and its retry rule, while the raw OS text moves into a `device-failure-<epoch>.txt` Error report (PLT-25) and reaches no DTO and no notice. The pair connect runs on the device lane with a bounded wait (35 s) and answers the named `timeout` reason when the lane does not answer, so a pair never spins forever behind the trainer access mutex. `DEV-01`, `PLT-19` and `PLT-25` are amended; no feature row is added or withdrawn, and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-28):** **the diagnostics capability matrix states the local-network permission the cluster needs.** Operator finding after the v0.1.23 build, verbatim: *„Also in the diagnostics not all features are listed (permissions for cluster is not there?)"* (issue #494). `PLT-12`'s capability report and `DSN-09`'s matrix gain the fifth row `localNetwork`: the cluster's LAN discovery needs no runtime permission on the laptop (mDNS) and none exists on Android below API 37, so the row reads `allowed` there; from Android 17 (API 37) `ACCESS_LOCAL_NETWORK` is a runtime permission and the row reads `allowed`, `denied` or `notAsked` from the OS. The setup permission rows of `PLT-21` stay setup-only — the capability matrix is the one capability truth (`UI-46`). The feature and NFR counts are unchanged (an existing `must` row and a design record, no new feature or NFR).

**This revision (2026-12-27):** **a mode switch is a fresh setpoint start, no block boundary, and is remembered across a reconnect.** Operator answers of 2026-12-27: a switch resets the setpoint fault and the retry ladder's backoff — the next target starts at write 1 and its first retry runs 0.5 s again, and the fault of the target that was enforced is closed at the switch, so its standing ERG notice closes with the fault instead of staying on; a switch is **not** a time segment or a block boundary, so the block-boundary rule of the reconnect ladder (the next control attempt due at once — DEV-07) does not apply to it: the ladder keeps its attempt count and its due time; and a switch asked for while the trainer is disconnected and reconnecting is accepted at once, never refused — nothing is written into the void, and the port write follows the reconnect (SIM → ERG's target is written by the reconnect's own re-apply; ERG → SIM replays no release). `WKT-18` and §8.8 (table, rules 3, 7 and 8) are amended; `DEV-08` is unchanged; no feature row is added or withdrawn.
**This revision (2026-12-26):** **an Error reports screen explains a failure without a terminal — on every platform, as a product feature.** Operator (2026-12-26), verbatim: *„Kein PR apk. Baue bitte einen Error Capture screen für die APK (ggf. für alle Plattformen?) Das ist ein Feature und auch als solches zu sehen. Implementieren und Release"* — after the v0.1.19 release APK passed `scripts/apk_launch_test.py` T1–T6 yet died on the operator's phone before the first frame with no visible error. The new feature row **`PLT-25`** (CAP-07, `must`) makes the capture and the screen one product feature: every launch that dies (the Kotlin `SbApplication` launch breadcrumb and default uncaught-exception handler, a `MainActivity.onCreate` death before the first frame), a Rust panic (`std::panic::set_hook` in `sb_shell_core::run`) and a `run()` error leave a small text report in the app data directory's `errors/` folder (at most 10 files and 256 KB, oldest deleted first, nothing uploaded, no secret, credential or ride data inside); the app lists them newest first on its own **Error reports** screen (kind `Launch`, `Android crash`, `Rust panic` or `Start error`, time, one-line message; row → full selectable report text; `Copy`, `Export`, `Export all`, `Delete all` behind the confirmation; honest empty state; compact and wide per NFR-63), reached from Diagnostics (`Error reports · <count>`) and from the startup-failure state — the screen reads the error-report directory without the store, so it opens when `Startup::Failed` — and the existing `Export diagnostics` report carries an `errors` section with the same reports. §8.13 specifies the screen and `DSN-09` (amended, approved 2026-12-26) is its design record. The feature rows move from **152 to 153** (CAP-07 from 24 to 25; `must` 96 → 97) and active features from 141 to 142 (163 with the ten design features); the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-24, fourth pass):** **the SIM gear stepper carries no label line — it is the same 44-px box as the ERG watt stepper.** Operator report after the v0.1.15 build: *„Zudem re-designe bitte die Resistance-Auswahl, sodass sie nicht höher als die Watt-Anzahl ist. Es ist eigentlich klar, dass hier Resistance eingestellt wird."* (issue #349). The shared `−`/`+` gear stepper in the compact band and in the wide footer loses its `RESISTANCE` overline (the label box and its 4 px gap, 18 px in all); the unit `/ 9` stays inline in the value slot beside the figure, the control group `− | value | +` is unchanged and the pop-in of the mode switch is gone — the compact band keeps its 56 px and the stepper its top edge in SIM and ERG alike (wide: the same footer slot, 190 × 44 at the same `y`). The compact `RESISTANCE` stat cell stays (operator decision Q1, with #348) and the wide topbar keeps `Free ride · Manual resistance` (Q6, shipped with #348). The two controls keep their subject in the accessible name through an explicit `name` on the stepper (SIM gear → `RESISTANCE`, ERG manual watt target → `POWER`), so a label-less stepper does not degrade to a bare „decrease" / „increase". `WKT-26` and §8.8 are amended; no feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-24, third pass):** **the free ride renders the workout screen without a plan and without a watt target — it is a workout with no plan.** Operator report after the v0.1.15 build: *„Halte bitte die Free-Ride ansicht analog zur Workout ansicht. Eigentlich ist ein Free Ride nur ein Workout ohne watt-vorgaben."* (issue #348). Both widths keep every workout part; what falls away is plan-dependent (zone bar, overview strip, plan band, window switch, `Next`, `SCALE`) and does not come back. The gauge is the workout instrument: **greyed only while no watt target exists**, otherwise live with the band `±max(10 W, 5 % of target)` (the core reports `live.toleranceW` for a free ride's manual target — enforced in ERG, kept as the SIM reference after the round trip), the dot and the delta; the same target-existence rule shows the wide `StatTarget` cell and gates the wide delta line (measured against an existing target only; a manual target prints the plain `+x W`, no `effective FTP` suffix). The wide stats column keeps the `CurrentBlock` card (ride name and mode line, empty duration and zone, no progress fill) and the topbar names `Free ride · Manual …`; the compact stats keep `ELAPSED` and the SIM `RESISTANCE` row. There is **no progress bar of any kind** on a free ride (the neutral elapsed bar named in the 2026-12-20 revision is withdrawn; the unused `free-ride` variant of `<sb-zone-progress-bar>` is removed). `LIVE-01`, `LIVE-02`, `LIVE-04`, `LIVE-11`, `WKT-26` and §8.8 are amended; no feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-24, second pass):** **a planned workout in SIM is controlled by the SIM gear `0..=9`, not by a `%`-stepper that steers no trainer.** Operator report after the v0.1.15 build: *„Wenn ich ohne Trainer Connection ein Workout starte, fängt er auf ERG an, wenn ich dann auf SIM wechsle, wechselt er die Visualisierung unten nicht in Gears, sondern bleibt in %.“* (issue #346). SIM now carries the gear on **both** ride kinds: the ERG → SIM switch of a planned ride writes the gear selected against the plan's **momentary target** (greatest learned wattage `≤` it, tie → lower gear, all learned above → gear 0, unknown → gear 2), a planned ride started in SIM selects its start gear against the first block's target, the notice `Sim` slot does the same, and the watts-per-gear model learns during **any** SIM phase (planned or free) — flushed when SIM is left and at finish. A `set_gear` press is accepted on any ride in SIM and refused in ERG (`GearUnavailableInErg`); on a record-only ride (DEV-05 no device, DEV-01 read-only trainer) the gear is accepted and shown with no port write, as the free-ride ERG target already is. The bottom stepper of a planned ride is the **gear stepper** in SIM (`RESISTANCE`, `n / 9`, step 1, no bounds line; the target readout stays the plan's reference, `TARGET · NOT ENFORCED`) and the **ScaleStepper** in ERG; a ride resumed in SIM shows the baseline gear 0 with no write. `WKT-18`, `WKT-19`, `WKT-26`, `WKT-29`, `DEV-08`, §8.8 (table, rules 3 and 5) and §13 are amended; no feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-24):** **a planned workout on a record-only ride can switch SIM → ERG, like the free ride.** A planned ride started without a trainer (DEV-05 no device) or with a read-only trainer (DEV-01) opened record-only in ERG and could move to SIM, but SIM → ERG was refused; it now returns as a record-only mode change with the plan's momentary target visible, `enforcing` false, `setpoint` `idle`, `written_target_w` `null` and no write to the trainer, recorded as one `ModeSwitch` intervention — the same shape the ride has when it starts record-only in ERG. With a control channel the write path is unchanged. `WKT-18` and §8.8 (table, rules 3 and 5) are amended; `DEV-01`, `DEV-05` and `DEV-08` are unchanged; no feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-23):** **SIM has ten gear steps `0..=9` (0 = no resistance), and ERG → SIM picks the trainer's learned gear at or below the current ERG watt target.** Operator decision (2026-12-23): a free ride selects the SIM gear with the shared `−`/`+` stepper — step 1, value `0..=9`, no `%`, no bounds line; the `RESISTANCE` stat shows `n / 9`. The gear the athlete (or the switch rule) last chose is remembered across SIM → ERG → SIM and **re-written to the trainer** on the way back — never falling back to the lowest gear; the start baseline 0 is not a choice. Without a remembered gear the core picks the gear whose **learned** wattage is closest to the current ERG target but **never above it** (closest above → a lower gear; all learned values above → gear 0; tie → the lower gear; unknown watt/gear relation → gear 2). The app learns the watts per gear for each trainer in SIM (after a 15 s settling window, from the resolved power source, damped merge `round(0.8·old + 0.2·ride_mean)`) and stores the map per trainer in the settings database (migration 26 `trainer_gear_watts`). FTMS `Target Resistance Level` (`0x04`) is written as a single `UINT8` in 0.1 units over the range reported in `0x2AD6` (spec range `0..=255` without it); the `0x11` simulation parameters named before are not implemented and are no longer promised. `WKT-26`, `WKT-18`, §8.8, §13 and `DEV-08` are amended; no feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-20, eighth pass):** **the resuming card shows the lead-in countdown number `5 … 1` large and keeps the frozen elapsed time in its caption line.** Operator report after the v0.1.8 build: *„Bei Pause und Continue ist mir noch aufgefallen, dass du da wieder einen anderen [Stil] verwendest für die Zeit für den Countdown, der ist aber ok — mir fehlt nur die Zahl 5-4-3-2-1, so wie vorher, das hat mir sehr gut gefallen.“* In the DSN-14 resuming card (the 5 s lead-in after `Continue`) the large 44/600 figure is the remaining seconds `5`, `4`, `3`, `2`, `1`, one number per second from the core's lead-in clock (no UI timer), exactly like the free-ride start countdown, over the five-segment track that lights in step; the frozen `ELAPSED` time moves into the caption line (`ELAPSED 37:30`) and stays visible. The paused card keeps the frozen time as its large figure and hides the track. `LIVE-12` is amended; no feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-20, seventh pass):** **the workout overview sets the repeats and the derived duration in one row and drops the `from the repeat count` caption.** Operator report after the v0.1.8 build: *"Nun sind wir auf der Workout-Section, bei dem Workout-Overview, und dort ist mir aufgefallen, dass Repeats und [Duration] immer noch in zwei Reihen stehen. Bitte [pack] sie in eine Reihe, so dass sie nebeneinander stehen, und bei [Duration] ‚from the repeat count' bitte auch, das ist klarer unnötiger Text — entfernen."* In the `02 Choose workout` detail (compact and laptop `L01 Workouts`) the repeat stepper and the derived duration stand side by side — repeats left, duration right, top edges on one line — and the duration block carries its label and the figure only; the caption is removed from the copy. `WKT-07` and §8.4 are amended; no feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-20, sixth pass):** **the free ride shows the elapsed time in both modes, its graph playhead starts at 0:00, and the free-ride steppers show no bounds line.** Operator report after the v0.1.8 build: *"dann startet der Graf, aber ich vermisse die Zeit. Wie läuft die, steht einfach nirgends, ich vermisse die horizontale Bar, also nein, die vertikale Bar, die beschreibt, wo ich mich gerade befinde, der sollte eigentlich bei Null direkt loslaufen"* and *"Da steht 25 bis 1500 Watt unten unter der Wattzahl, weg damit, das hat da nichts zu suchen, ich weiß nicht, warum Du das wieder rein gebaut hast, bitte, mach sowas nicht erneut."* — the wide free ride's third stat cell is `ELAPSED` (the ride time from the elapsed clock, ticking with each poll) in **SIM and ERG** instead of `RESISTANCE` in SIM; the wide free ride's live graph draws the playhead, which begins at 0:00 at the left edge of the rolling 10-minute window and moves with the ride time (the rolling window itself is unchanged); the free-ride steppers (the manual ERG watt target and the manual SIM resistance) show **no bounds line** — neither `25 – 1500 W` nor `0 – 100 %`. `WKT-26` and `LIVE-02` are amended. No feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-20, fifth pass):** **the free ride has a live watt graph and can switch to ERG with a manual watt target.** Operator decision after the v0.1.7 build: *"es gibt kein geplantes Workout, [aber] zeichne doch einfach die Watt-Zahl, die gefahren wurde, in einem Graphen ... aber eigentlich kann ich [im ERG-]Mode dann eine Wattzahl angeben: der Freeride stand eigentlich immer bei SIM; schalte ich ihn auf ERG, kann ich dann Wattzahl einstellen ... wichtig: auch hier muss der Graph einfach angezeigt werden."* A free ride starts in SIM with manual resistance as before, may switch SIM ↔ ERG at any time, and in ERG holds a manual watt target (25–1500 W in 5 W steps, opened at the ride's effective FTP on the first switch; validated in the core, written through the existing ERG setpoint/retry path). It draws the live graph of the watts actually ridden — no plan band, no zones, no overview — the gauge stays greyed out, and the 20 % pause hold and the `ModeSwitch` intervention apply as for a planned ride. `WKT-26` is amended, and `LIVE-02`, `LIVE-11`, `WKT-29` and §8.8 carry the free-ride case. No feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-20, fourth pass):** **Settings shows the power zones beside the heart-rate zones, and its FTP dialog uses the pre-ride four-button stepper.** Operator report after the v0.1.7 build: *"Bitte lege nach rechts die Herzfrequenzzonen untereinander und nach links die Wattzonen untereinander — gleiche Hoehe, genauso wie vorher, kein Freiraum"* and *"Bei der Edit-Maske FTP in den Settings bitte noch die +-Werte +1 +5 ergaenzen, bitte nutze die gleiche Komponente wie beim Workout"* and *"hoer auf, Komponenten doppelt zu entwickeln."* — the wide Settings zones row pairs `Power zones` (left) with `Heart-rate zones` (right) as two equal-height cards of vertical band rows, the power card listing the seven fixed ANA-11 zones with their `% FTP` and watt ranges at the stored FTP plus the named Sweet Spot band (ANA-11's "always shown and labelled wherever zones appear" now holds in Settings), both served by the core (`AthleteSettingsDto.powerZones` / `sweetSpot`); the FTP dialog replaces its single `−/+ 5 W` buttons with the shared four-button `−5 / −1 / +1 / +5 W` stepper component the wide pre-ride check mounts (style-guide §16's FTP ±5 W step sentence is superseded on both screens, recorded here and in the PR body). No feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-20, third pass):** **the FTP range is 150–400 W internally and it is not displayed, and the pre-ride check's effective-FTP line is dropped.** Operator decision after the v0.1.7 build: *"die obere Grenze sollte nicht 300, sondern 400 sein, intern; bitte zeige sie aber nicht. Hebe die interne Watt-Limitation auf 400 und lasse sie nur bis 150 fallen ... das interessiert mich an der Stelle nicht."* and *"zudem ist die Information zu effektive FTP noch da. Die interessiert mich nicht, die kann auch entfallen."* — `FTP_MAX_W` rises from 300 to 400 W (the lower bound stays 150 W), the wide pre-ride check no longer draws the `150 – 400 W` bounds line or the `effective FTP` line, and the Settings FTP dialog hint names no range figures (the inline validation still names 150 to 400 W on an invalid entry). `WKT-16` is amended; both ride screens still show the live `effective FTP` (WKT-19, §8.9). No feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-20, second pass):** **the full profile's y axis shows watts only.** Operator decision after the v0.1.7 build: *"die Wattzahl nur links. Die Prozentzahlen sind eigentlich egal."* — the `% FTP` tick column is removed, the athlete's current FTP (the 100 % tick, `data-ftp="true"`) is highlighted on the watts axis, the vertical interval boundary rules are restored behind the bars while the short x-axis tick marks at block changes are removed, and the full profile is drawn at the panel's own CSS width at the app type steps (`11 px` caption labels, `12 px` repeat count) instead of scaling a 358 px scene up. §8.3 is amended; no feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.
**This revision (2026-12-20):** **the pre-selected workout is marked, not highlighted.** Operator decision after the v0.1.7 build: *"das erste workout [ist] immer auf der linken Seite leicht gehighlightet ... bitte entferne das ... wenn ich auf [ein] workout klicke soll es highlighten, sonst nicht."* The chooser still pre-selects the planned entry for today (or the last ridden workout, or the first template) and still says `Preselected` beside it, so the three-tap path is unchanged — but the row carries no highlight until the athlete opens it. `PLT-15`, §8.6 and the `02 Choose` / `L01 Workouts` frames are amended in this pass; the row the athlete opens is the only one with a mark.

**This revision (2026-12-18):** **the library folder is fixed to `<data-dir>/workouts/` in v0.1.** The BE-23 follow-up settles the "configured folder" wording of `WKT-01` and Q21: "the configured folder" is the folder **the app configures**, fixed to `<data-dir>/workouts/` for v0.1 — no settings column, no settings UI, and no port method takes a path. An athlete-facing setting to point the library at another folder is **deferred to a later version** (it needs a stored path setting, a missing-folder rule, starter-seed semantics for a second folder and a settings surface, and no v0.1 card defines it). `WKT-01`'s behaviour — every valid template file in that folder appears without an import step, removing a file removes it without touching ride history, no network request — is unchanged; §8.2 and §15 say "library folder" instead of "configured folder". No feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.

**This revision (2026-12-16):** **we do not compute a workout load, and the local store is SQLite.** The operator's answers to the 2026-12-16 planning round (Q18, Q20, Q21). **The load figure is removed** — operator: *"we do not compute workout load"* — from `WKT-09`, which now asks for the estimated duration and the total work in kJ only, and the sentences that restated the figure are brought along in the same pass: `WKT-10` (duration and work figures), `WKT-16` (every estimate recomputed after confirmation), `WKT-20` (estimated work), `ANA-10` (zone and normalised-power figures), §8.4, §8.10 and the `DSN-04` design block. **The local store is decided — SQLite** (operator, 2026-12-16): a real database with a schema and migrations, **not JSON documents** (§15); `DATA-11`'s append-only log, `DATA-12`'s serialisability and `NFR-02`'s one-second durability are unchanged and are met inside the database. **Every native template file carries a format `version`** (`WKT-02`): a file whose version the app does not know fails validation and is counted like any other invalid file (`WKT-13`). No feature row is added or withdrawn: the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set stays **NFR-01…NFR-64**.

**This revision (2026-12-15):** **test automation is part of the product, not optional.** The NFR table gains **`NFR-64`**: every feature ships with automated tests enforced in CI as a merge gate — unit tests for the domain, adapter tests against the simulated device (NFR-26), an end-to-end test of the primary three-tap path (PLT-15), a coverage floor, and a failing test blocking merge and release. The test layers follow the hexagon (PLT-18, NFR-56): domain tests are pure, with no I/O, clock or runtime; use-case tests run behind the ports through doubles only; every adapter passes the identical port-contract suite behind its port; and a test-only dependency reaches a crate only through an entry in the architecture rules table, never by implicitly widening the domain's allowlist. No feature row changes; the document still carries **152 feature rows, 141 active** (162 with the ten design features), and the NFR set now runs **NFR-01…NFR-64**.

**This revision (2026-12-14, third pass):** **an athlete can never split a block, and `LIVE-05` is withdrawn.** The only block action during a ride is **`Next`** — skip the current block (WKT-12, unchanged); the athlete may also set more repeats before Start (WKT-06), and nothing else changes the plan mid-ride. A scaling change is not a block split (WKT-29). The manual-interval-boundary row `LIVE-05` is marked `withdrawn` and carries no design and no requirement; there is no manual split and no separate `lap` concept in the app, the data or the export. The ID is kept and not reused. The document now carries **152 feature rows, 141 active** (162 with the ten design features).

**This revision (2026-12-14, second pass):** **the scale is adjustable at any time, including during a ride.** The scale stepper sets the scale for **every future target value**: it can be changed while the ride runs — mid-block and at a block boundary — and **every `% FTP` target, the block currently running included, is always `FTP × current scale`** (`percentage × effectiveFTP`, WKT-19, NFR-59, §8.9). The **in-ride control** gets its own requirement row **`WKT-29`** — CAP-03, `must`, v1: a bounded `−` / value / `+` stepper on both ride screens, the label `SCALE` with the value as an integer percentage (`100 %` = base FTP) and the recomputed target beside it; on the phone in the band above the bottom bar (`16, 690`) with the ERG↔SIM switch moved into the screen header, on the laptop in the screen header via `ride-topbar` (`1226, 4`); normal, at max (`200 %`, `+` dimmed), at min (`50 %`, `−` dimmed), paused (reachable but inert under the DSN-14 sheet), after a block boundary (target follows the new scale and the new block), hidden on free rides. **The gauge and the graph are unchanged** — same form and geometry, only the target values they draw follow the scale. The stored start scale `n₀` and the per-ride steps `d` are unchanged from the first pass: the in-ride stepper changes `d` only and never writes `n₀` back. The document now carries **152 feature rows, 142 active** (162 with the ten design features); CAP-03 carries 28 rows.

**This revision (2026-12-14):** **the pre-ride scale is the scale the ride starts from.** The stored scale that the pre-ride check shows and the laptop `L02` steppers write is the ride's **start scale `n₀`** — default **100 %** (`n₀ = 0`), bounded 50–200 %, kept in the local store (PLT-15, PLT-17, WKT-19). **Every workout starts at `n = n₀`**, with `n = n₀ + d`: `n₀` is the stored start scale and `d` the steps the ride itself takes, which are per-ride and **never written back** to the stored scale. WKT-19, §8.9 and NFR-59 carry the rule; PLT-15, §8.6 and §14.2 are amended in the same pass, and "the 100 % scale" is no longer stated as a fixed value.

**This revision (2026-12-13):** **the structured-workout import has its own live row.** `SYNC-14` was withdrawn on 2026-12-12 for its **push** direction only, and the import it had described since 2026-12-07 was left with no row to live on — the CAP-03 library note, Q2's `could` list and Q3's decision all kept citing the dead ID. **`SYNC-17`** takes the import over under CAP-06: the same `could` priority and the same text the withdrawn row earned on 2026-12-07 — import-only, converted once into the native model, matched by source workout id, `source removed` at the source — now stated as running behind **SYNC-16's `template/library download` switch**, off by default. The three citations name it and `SYNC-14` is not reused. The counts follow: CAP-06 carries 17 rows (11 `must`, 4 `should`, 1 `could`, 1 withdrawn), the document carries **151 feature rows, 141 active**, and 161 with the ten design features. **The prose on the 2026-12-12 backlog decision caught up in the same pass:** DEV-03 no longer lands in `v0.3` in any of the six places that still said so — its own row, PLT-02, §7.2, §7.3, Q9 and DSN-01's version paragraph now read `could` in `Backlog`, and the ANT+ adapter behind the device port (PLT-18) is unchanged.

**This revision (2026-12-12):** three capability changes taken from the laptop review, applied to the requirements, the frames and the work packages together. **The ride runs forward only** — `Next` advances to the next block, a step back does not exist (WKT-12), so the ride bars carry one block action. **The planned duration is not adjustable** — the five-minute stepper and its scaling order are withdrawn (WKT-28) and the duration block shows the figure derived from the repeat count (WKT-07, §8.4, §8.5), because time is changed only by changing whole-block repeats (WKT-06). **Export lives in the ride detail only** — the summary carries no export action and the history list carries no per-row export (DATA-04, DATA-05, DATA-09, DSN-05, DSN-06).

**This revision (2026-12-12, second pass):** two operator decisions of the same day, applied to the requirements and to the copy on every screen. **There is no "offline".** The product is peer-to-peer and has no server to be online to, so the vocabulary is one word and one icon: a ride is **`local only`** while it exists on this device alone and **`pending`** while its changes have not reached the peers; a peer that has not reported is **`silent`** or **`lost`**. No requirement, screen or work package says offline, online, "no connection" or "reconnect to the server" any more — a ride never needs a connection, and nothing is stated as a mode the athlete enters or leaves. **PLT-04 is withdrawn:** there is one layout, the workout layout; a second analysis view does not exist and will not be built.
**This revision (2026-12-12, third pass):** the operator's scope cut. **Four rows are withdrawn** — `SYNC-14` (Garmin workout push), `CLU-14` (a session across networks, never a topic), `LIVE-07` (the metric picker) and `PLT-24` (editable pre-ride fields). **The pre-ride reading recorded in this pass is superseded by the fourth pass below** — that pass keeps the phone `03` read-only and makes the laptop `L02` adjustable by three steppers, with no Settings link on either screen (PLT-15, PLT-24). **Three rows move to the backlog** — `DEV-03` (ANT+) and `DEV-12` (vendor services), with no v1 commitment and no design owed, and `TV-10`, the store-installable Google TV build, which leaves `v0.6 — TV client` for OpenProject's `Backlog` version and drops from `should` to `could` because `could` is this document's word for backlog (§1.1); its design (`TV-11`) is kept and the nine client behaviours (TV-01…TV-09) stay in v0.6, so the TV client is planned and only the store build waits. `SYNC-11` (Strava) and `SYNC-12` (field mapping) stay.
**This revision (2026-12-12, fourth pass):** **editing a ride is out of scope** — `DATA-08` is withdrawn and trim, rename and annotation are removed from the product; the three edit surfaces are deleted from the file. **The two pre-ride screens differ on purpose:** on `03 Pre-ride check` (phone) FTP, max HR and scale stay **read-only**; on `L02 Ready to ride` (laptop) the same three values are **adjustable** by steppers and write to the stored settings. Neither screen carries a link into Settings or a hint about the values, and there is one stored value behind both.
**This revision (2026-12-04):** four operator corrections — **Aim removed**, so the control modes are ERG and SIM only; the mid-workout **ERG↔SIM switch** and **FTP scaling in 1 % steps** specified as v1 must-haves (§8.8, §8.9); **established implementations made mandatory** for consensus and state replication (§13); and the fixed 15 s retry cadence replaced with an **exponential backoff** (§9.4). **Two further operator decisions of the same date:** the scaling range is **settled at 50–200 % of the start FTP** (`n` −50…+100), a deliberate departure from the field's ±25 % that the operator chose knowingly (Q24 closed, §8.9, §14.2); and **scheduling is cut to a planned workouts list starting today — no calendar** — carried by WKT-20 and §8.10. The field conventions the scaling and switch rules rest on are recorded in §14. **One stack decision was taken on the same date: the cluster core is Rust** — btleplug covers all five build targets and openraft, loro and automerge are native Rust, so consensus and replication cross no language boundary (§13.1, §15); **and the UI is a web view over that core — no native toolkit**, decided on measured build effort (a native Slint screen needed 141 lines but 1030 crates and system development libraries, with charts built by hand). Slint is recorded as considered and rejected, not overlooked. **The shell is Tauri v2** (same date) — Dioxus was checked and not chosen (0.7, 0.8 in alpha, open blank-WebView defects), a local server plus browser was rejected because it cannot become a mobile client; the Tauri plugin gap does not bite because BLE lives in the core. The server language and the local store remain open, and §15 states what each decision settles and what it leaves open. Build order is **desktop first, mobile after** — a note, not a requirement. **Later the same day the operator removed the server altogether:** every device holds a complete replica and paired devices converge directly — pairing by QR code or a rolling six-digit code, last-writer-wins per value on a hybrid logical clock, rides append-only and never merged, deletions as tombstones (PLT-06…PLT-08, CLU-20…CLU-23). That closed **Q1** (no server), **Q2** (Intervals.icu as the only sync target), **Q3** (no ZWO/ERG/MRC import in v1) and **Q4** (templates travel by replication, not by a server folder), and moved replication from `should` to `must` in CAP-08 while the live session roles stay `should` and land in v0.5. **Per-metric source priority** is now explicit in DEV-04: the Assioma pedals can be the power source ahead of the Kickr, two trainers may be connected at once, and the screen states which power the ERG loop regulates on. **Four further answers of the same day:** no **Power Match** — the trainer regulates on its own power and a meter is a display and recording source (DEV-04); the **number of devices is not capped** (CAP-08 and NFR-40 now say two or more, with 2–5 as representative cases); a peripheral reachable over **two transports** is one entry the operator assigns rather than two devices (DEV-13); and two workouts started with no peer in range are **two rides**, never merged. The operator **declined an export archive** — the replicas on their own devices are the backup — and DATA-10 records the consequence instead of implying safety: a deletion and a corruption both replicate. **Five further answers of the same day:** the immutable ride carries its **own FTP snapshot** instead of any athlete-value history — there is no progress view, and analysis reads the ride's stored values (DATA-13, ANA-10); a **setup screen explains the permissions before any OS dialog** and lists them as checkbox rows with purpose lines (§8.11, PLT-21); **recording continues with the screen off** and a ride never ends because the app was backgrounded (PLT-22, NFR-62); the three taps are **`Start workout` → `Choose` → `GO`**, with the pre-ride check as the third step (§8.6, PLT-15); and replication stays correct across clock skew up to 60 s because the hybrid logical clock never moves backwards (NFR-61). **Six more answers, closing the last of the old questions:** platforms are ordered **Linux → Android → Windows → Google TV → iOS** (NFR-18) — iOS is **deferred** because building it needs a Mac the operator does not have, Google TV is `could` at priority 4 (PLT-23, now TV-10); **FTP is entered by hand** and defaults to **200 W** when unset, with no test protocol and no estimation (WKT-16); **calibration is removed from the product entirely**, so DEV-09 is withdrawn and ERG has no calibration step (Q10); **Q6, Q8 and Q11 are closed** — one athlete, no login because there is nothing to log in to, and the lease belongs to the client that started the ride; and **interval signals** are their own feature (WKT-21): categories switchable in settings, five beeps before the end with a distinct final tone, two beeps under 15 s, and **no deviation alarm** (LIVE-08 withdrawn). **Three more answers:** the interval countdown is `beep beep beep beep beeeep`, and `bip beeeep` under 15 s (WKT-21); the post-ride summary **lists every statistic one under another**, includes the **seven-zone distribution with Sweet Spot** and the **sync state per destination** (WKT-23), with **Z1–Z7 plus an 88–94 % SS band** and one fixed colour per zone in the style guide (§13, ANA-11); Intervals.icu gets **four independent switches** — metadata, planned-workout download, library download, ride upload — all off by default, and no feature depends on the service existing (SYNC-16); and the **last interval keeps its resistance while recording stops** (WKT-22). **Three more:** power zones are **fixed** and FTP-based; **heart-rate zones come always from max HR** (five bands, 50–100 %), with max HR maintained and synced like FTP and captured on the setup screen (ANA-12, PLT-21, SYNC-16); and the app **ships a starter library of ordinary templates** — the five sessions of §8.12 (WKT-24) — so the first run and the three-tap path work without any configuration. **Three more:** the live graph carries **two axes** — left watts for actual *and* plan, so the gap between the traces is the delta, right bpm for heart rate, and **no third axis** (LIVE-02, LIVE-03, style guide §10); the starter descriptions are **functional and at most seven words**, with no evaluation; **max HR has no default** — typed in, or estimated from age behind an explicit action and labelled as an estimate with its deviation (ANA-12); and the starter workouts are **restorable** without touching edits or creating duplicates (WKT-25). **Three more:** the plan power is drawn as a **filled area tinted in the plan's own zone colour** — muted palette, 18–22 % opacity, broken exactly at zone boundaries (LIVE-03, style guide §10/§13); **cadence is a number in the stats strip above the graph, never a chart** (LIVE-10); and the **phone renders a gauge instead of a graph** — needle against the target, "too little" left, "too much" right, dead band `±max(10 W, 5 % of target)` shared with the ERG fault rule so gauge and notice cannot disagree (LIVE-01, style guide §13). Operator hardware for v1: **Wahoo Kickr**, **Garmin heart-rate straps**, **Favero Assioma SPD-SL pedals**, all over BLE, **no ANT+ stick** (DEV-03 drops to `could`). Mobile distribution is sideload only. The earlier decisions — Q5, Q7, Q9, Q12, Q13, Q14 (§11) — stand.

This is a requirements analysis, not a design. It states what the product must
do and how we will know it does it. Architecture and storage engine stay open
apart from the boundaries a requirement forces — the device port (PLT-18,
NFR-56), English as the product language (PLT-19, NFR-57) and the native ride log
as the canonical record (DATA-11); the constraints that force the rest are in
§6–§8.

---

## 1. Purpose and scope

StatsBiker is a home-trainer application for one athlete, running entirely on the
athlete's own devices. Its
subject is the **ride as a time series**: what the trainer and sensors produced,
second by second, and what that data means over weeks and seasons. Its second
subject is the **connection** that produces that series — the part every
competitor hides and every athlete eventually curses.

The product is delivered as two clients over one data set:

- an **app** for iOS and Android, used next to the bike in **workout mode**;
- a **laptop client** for Windows, macOS and Linux, where the **graph and
  analysis** surfaces live, and which can also control a trainer.

Each client keeps a complete **local store**, and paired clients converge directly
with each other over the local network — there is no server (PLT-06…PLT-08,
CLU-20…CLU-23). A ride started on the app
appears on the laptop with the same identity and the same samples; a workout
inspected on the laptop can be ridden from the app.

When both are switched on in the same WLAN they may also join a **local cluster**
(CAP-08): one device is negotiated as the **session authority** (Main), each
peripheral is published by the device that physically holds its radio link, and
exactly one device controls each peripheral. The others **mirror** the same
session read-only. The cluster is a local transport with its own election,
quorum and per-peripheral write lease; it does not carry the store's
replication — every device already holds a complete replica (CLU-20), and
paired devices converge directly whenever they are switched on together
(CLU-21).

**Local-first, and the cluster is a power feature (settled 2026-12-04).** The
product must be complete and useful on **one device alone**: capture,
workout execution, storage, history and export are local (PLT-17, NFR-32),
and each device keeps a complete replica of the store, converging with paired
devices directly whenever they are reachable (PLT-06, CLU-20…CLU-23); nothing
else needs to exist. The
local cluster is an **advanced capability, not the core path**: it lands in
v0.5, and the live-session CLU features are therefore `should` (§4, CAP-08),
while replication is `must` (CLU-20…CLU-23), so v1 ships whole without a second
device.

**In scope for v1:** device capture and control, live graphs, a folder-based
workout library with generated previews, pre-start adjustment and a planned
list starting today, durable ride storage, export, sync to Intervals.icu
(rides and, opt-in, athlete values;
and read-only Garmin import where access allows). The
local multi-device cluster is the last 0.x capability (§1, CAP-08), designed
here and not part of the v1 gate.

**Out of scope, permanently:** maps, routes, virtual worlds, social features.
See §10.

### 1.1 How to read this document

| Layer | Meaning | Lives in |
|---|---|---|
| Capability | A lasting area of product responsibility; 8 in v1 | §3 |
| Feature | A discrete, testable behaviour with a stable ID, a priority and its own measurable rule | §4 |
| NFR | A measurable quality target | §6 |

Priorities: **must** = v1 cannot ship without it; **should** = designed for now,
may land in a later minor; **could** = backlog, no commitment.

Feature IDs are permanent. A feature is never renumbered; if it is dropped it is
marked withdrawn and its ID is not reused.

### 1.2 Roles

| Role | Description |
|---|---|
| **Athlete** | The single operator, on the bike or reviewing a ride. |
| **Operator** | The same person wearing the admin hat: deploys, backs up, configures sync. |
| **Tester** | Executes the feature-level acceptance checks and the NFR verification methods, including fault injection. |

The product is single-user by design; multi-athlete support is an open question
(§11, Q6), not an assumption.

---

## 2. What the research changed

The market analysis (§6 of the companion document) found four things that shape
this requirements set:

1. **Device robustness is an opening, not a checkbox.** No competitor publishes
   reconnect behaviour or gap provenance. It therefore gets its own capability
   (CAP-01) with twelve must-have features, and an NFR set with numbers a
   tester can measure.
2. **Live and post-ride graphs are usually different products.** Keeping one
   time-series model behind both is a core bet (CAP-02, PLT-03).
3. **Sync is where trust dies.** Intervals.icu already de-duplicates by file
   hash and accepts an `external_id`; the client-side queue, conflict policy and
   audit trail are therefore requirements, not polish (CAP-06).
4. **Workout execution is table stakes but preview and pre-start editing are
   not.** The operator's decision to make templates folder-based, pre-rendered
   and adjustable before Start is a differentiator worth specifying precisely
   (CAP-03, §8).

---

## 3. Capability map

These eight active capabilities and their 156 feature rows — 166 feature rows with the ten design
features of §4 — are exported as work packages for
OpenProject — see [`openproject/migration.md`](openproject/migration.md) for the field
mapping and `openproject/work-packages.csv` for the data, regenerated by
`scripts/export-openproject.py` (the CSV is derived, never hand-edited). CAP-05 is closed
(2026-12-07): analysis runs in Intervals.icu, its nine analysis rows were deleted, and the
three rows that survived moved to CAP-02, CAP-04 and CAP-07.

| ID | Capability | Definition | Why it exists |
|---|---|---|---|
| CAP-01 | Ride capture and device connectivity | Acquire a complete, correctly timestamped record from trainers and sensors and keep it alive through disconnects, dropouts and protocol differences. | Every graph and every sync is only as good as the capture; device failure is the dominant real-world failure mode. |
| CAP-02 | Live view and graphs | Show the ride while it happens at the density the context allows: glanceable on the app, graphical on the laptop. | The graph is the product; the live and post-ride views must share one model or they will disagree. |
| CAP-03 | Workout library and execution | Turn a folder of templates — plus a planned list that starts with today — into previewable, adjustable, executable sessions, organised by **how much time the athlete has** and adjustable by whole-block repeats before Start. | Trainer control is only useful if there is a workout to execute, a preview prevents riding the wrong one, a list starting today answers what to ride next without a calendar, and nobody picks a session by name when the real question is "how long have I got". |
| CAP-04 | Ride persistence and history | Store every ride losslessly, make it addressable forever, and expose it in history and export. | Data ownership is the reason to self-host; a ride that cannot be exported is not owned. |
| CAP-05 | Analysis (closed) | Closed 2026-12-07: analysis runs in Intervals.icu; no features remain. | Kept as the record of the analysis capability; its three surviving rules moved to CAP-02, CAP-04 and CAP-07. |
| CAP-06 | Interoperability and sync | Move rides, workout structure and — opt-in — athlete values to and from external services without duplication, silent overwrite or lost work. | The athlete already lives in Intervals.icu and Garmin; sync failures erode trust faster than missing features. |
| CAP-07 | Platform and operations | Run the app and laptop client over one operator-owned data set, with mode-appropriate layouts and no cloud dependency. | Workout mode and ride-detail mode are different physical contexts; no cloud dependency is non-negotiable. |
| CAP-08 | Local multi-device cluster | Run one session across two or more devices on the same WLAN, with a negotiated session authority, a published inventory of the reachable peripherals, exactly one controller per peripheral, and the same session on every screen. | The athlete wants the phone on the bars and the laptop on the desk at the same time; two open clients with no rule for who drives is two writers and a corrupt ride. |
| CAP-09 | TV client | Show the session on a TV as a read-only member of a local session: it connects with one action, renders the workout at ten feet, and is managed from another device, with no protocol logic and no local state of its own. | The TV is across the room with a remote and no keyboard; a screen that can write is a second writer and a second place for the ride to drift. |

Feature counts and v1 commitment:

| Capability | Features | must | should | could | withdrawn |
|---|---|---|---|---|---|
| CAP-01 | 18 | 13 | 2 | 2 | 1 |
| CAP-02 | 17 | 13 | 0 | 0 | 4 |
| CAP-03 | 28 | 25 | 2 | 0 | 1 |
| CAP-04 | 16 | 13 | 2 | 0 | 1 |
| CAP-05 | 0 | 0 | 0 | 0 | 0 |
| CAP-06 | 18 | 12 | 4 | 1 | 1 |
| CAP-07 | 25 | 21 | 2 | 0 | 2 |
| CAP-08 | 23 | 3 | 19 | 0 | 1 |
| CAP-09 | 11 | 0 | 10 | 1 | 0 |
| **Total** | **156** | **100** | **41** | **4** | **11** |

Counts exclude the **eleven withdrawn rows** — DEV-09 (calibration), LIVE-08 (deviation alarm),
LIVE-09 (standalone viewer, superseded by CLU-10), WKT-28 (duration control), PLT-04 (the second
layout, withdrawn 2026-12-12), DATA-08 (editing a ride, withdrawn 2026-12-12), and the four of the
same day's third pass: SYNC-14 (Garmin workout push), CLU-14 (session across networks), LIVE-07
(metric picker) and PLT-24 (editable pre-ride fields) — and LIVE-05 (manual split, withdrawn
2026-12-14: an athlete can never split a block). So **156 rows carry 145 active features**; the
rows stay in the tables because a feature ID is never reused. The earlier total read 151 (147 active)
because it still counted the two WKT rows deleted on 2026-12-07 and did not carry WKT-28's
withdrawal. CAP-05 is closed and carries no rows.
The ten design features (`DSN-01…DSN-10`) are counted in none of these columns — they carry no MoSCoW
marker, their priority follows the version rule in §4, and they are feature rows of the export
nonetheless: 156 + 10 = the 166 the generator emits.
The three backlog rows (DEV-03, DEV-12, TV-10) keep their `could` priority and remain inside the
145; all three sit in OpenProject's `Backlog` version rather than a release. `SYNC-17` is the
fourth `could` row and the only one outside that version: Q2 lands the import in v0.4 with the rest
of the sync work.

CAP-08's three `must` rows are CLU-20…CLU-22, the replication contract on which the
single-device product's data safety rests; the rest of the cluster is `should`/`could`
and none of it blocks v1. NFR-34…NFR-55 are the targets it must meet when it lands.
CAP-09 is v0.6, after v1, and carries no `must`: nothing in v1 depends on the TV being
present, so ten of its rows are `should`; TV-10, the store-installable Google TV build, is
`could` and sits in `Backlog` (2026-12-12), with no v1 commitment.

Every behaviour is carried by a feature line in §4 and measured by §5: there is
no separate criteria layer and no count of it.

---

## 4. Capabilities and features

### CAP-01: Ride capture and device connectivity

**Definition:** acquire a complete, correctly timestamped record of a ride from
smart trainers and sensors, and keep that record alive through disconnects,
dropouts and protocol differences.

**Why it exists:** the time series is the product, and the connection is where
it is lost. The protocol reality (§7) makes this harder than it looks: FTMS
carries no absolute timestamp, and its specification forbids the GATT server —
the trainer — from buffering data across a link loss [S24], so the client is
the only place a gap can be recorded honestly.

| ID | Pri | Behaviour |
|---|---|---|
| DEV-01 | must | Discover and pair BLE trainers exposing FTMS (service `0x1826`), read Feature (`0x2ACC`), Indoor Bike Data (`0x2AD2`) and Control Point (`0x2AD9`), and report missing characteristics before the ride starts; a device that advertises the service without Control Point is labelled read-only, ERG and resistance controls are disabled with the reason, and recording is still allowed. **A failed connect, scan or pair answers one word of the shared reason vocabulary** (`notFound`, `noAdapter`, `permissionDenied`, `busyOtherProgram`, `outOfSlots`, `timeout`, `unsupported`, `deviceRejected`, `unknown` — amending 2026-12-28): the adapter classifies the OS/stack refusal at its edge, the reason word carries its copy key (`screens.pair.reason.<word>`) and its retry rule (ERG-01), and the raw OS error text is never quoted in an error message or a notice. |
| DEV-02 | must | Discover and pair BLE sensors for heart rate (`0x180D`), cycling power (`0x1818`), cadence and speed, independently of the trainer. |
| DEV-03 | could | Discover and control ANT+ FE-C trainers through an ANT+ USB stick on the laptop client, including target power and resistance pages. `could` since 2026-12-04: the operator has no ANT+ stick, so it is an adapter behind the device port (PLT-18) that no requirement and no UI code depends on (Q9). **Backlog (2026-12-12):** it left `v0.3 — Every trainer` for OpenProject's `Backlog` version and commits to no release, with no design owed; the coverage matrix counts it as backlog, neither shown nor a design gap. |
| DEV-04 | must | Assign every connected device a role (control, power, cadence, heart rate, speed), resolve each metric from an explicit **per-metric priority** the operator sets in the app — for example power from the Assioma pedals first and the Kickr second, heart rate from strap A before strap B — and show the resolved source. **Two trainers may be connected at once**: one holds the control role, the other only measures, and the rider never has to disconnect one to use the other. Changing the source priority mid-ride switches displayed and recorded power within 2 s without reconnecting, keeps the trainer in the control role, keeps both sources labelled, and is written to the ride. Where the control source and the measurement source differ, the screen states which power the ERG loop is regulating on. **Power Match is explicitly out of scope (2026-12-04):** the trainer regulates on its own power measurement, and an external meter is a display and recording source, never the control input — no setpoint is adjusted to make the pedals agree with the trainer. **Role assignment rule (2026-12-29, #554).** The `Change role` sheet offers every role the device can hold, in the fixed order control, power, cadence, heart rate, speed: `Control` for a control-capable trainer while no other device holds the control role, every metric role the device's capabilities report, and its current role. `assign_role` promotes a control-capable device to `control` when no other device holds it and the port's control link follows the role; a device that already holds `control` keeps it while it is connected — no hand-over between two connected trainers — a second device cannot take `control` while it is held, and a metric role needs the capability it names. A role the rule refuses stays visible and disabled in the sheet with one reason line (naming the holder when another device holds `control`). A refused save answers one word of the role-refusal vocabulary (`controlHeld`, `controlKept`, `metricMissing`, `notControllable`) with its copy key (`screens.devices.roleSheet.refused.<word>`); the sheet prints the catalogue sentence, never the wire reason. The frozen `sheet / Change role — laptop` record draws a `ROLE` segmented; the sheet uses a radio list because one to five roles are offered per device shape. |
| DEV-05 | must | Drive every device through one explicit state machine (idle, scanning, connecting, ready, degraded, reconnecting, lost, closed) and expose the current state per device. A ride starts with no device at all if that is all that is available, and a device that appears later is added mid-ride without ending the ride. |
| DEV-06 | must | Detect a sample gap (no data within twice the expected period), keep recording everything else, mark the gap with start, end and cause, and never block the UI. After a locked screen or a backgrounded app the gap list names exactly which samples were missed, an OS-suspended BLE stack is stated explicitly instead of showing stale values as live, and a gap is never filled by interpolation. |
| DEV-07 | must | Reconnect automatically with backoff (1, 2, 4, 8 s, capped at 15 s), re-request FTMS control permission, re-apply the last target, record every attempt, and never create a second ride or segment. The same backoff ladder retries a remembered device whose start reconnect failed while the app is at rest (1, 2, 4, 8 s, then the 15 s cap) until it answers or is forgotten; the retries end on the first successful connect or on forget. |
| DEV-08 | must | Switch control mode during a ride between **ERG and SIM**, in both directions and at any point, without interrupting the recording, and log the change with a timestamp as an intervention. The workout-level rules at the switch — what happens to the setpoint, what the rider sees, the clock and the stored start mode — are WKT-18 and §8.8. A trainer that does not expose the simulation control refuses the switch with the reason and stays in ERG; on **any ride** — planned or free (WKT-26, WKT-18, amending 2026-12-24) — the ERG → SIM switch also writes the selected SIM gear (`0x04`, amending 2026-12-23), which additionally needs the trainer's resistance target capability (DEV-01 stays valid) — without it the gear is still determined and displayed and nothing is written. |
| DEV-09 | withdrawn | **Withdrawn 2026-12-04: calibration is not part of the product.** No spin-down procedure, no offset storage, no automatic application — the operator maintains the trainer's calibration outside the app, and this will not change. ERG therefore has no calibration precondition, and the app never blocks a ride on a calibration step. |
| DEV-10 | must | Keep a per-ride connection log (connect, disconnect, error codes, control timeouts) exportable as JSON and plain text. The plain-text export is readable without tooling, and neither export can omit an entry the other contains. |
| DEV-11 | should | Remember paired devices and reconnect to them at ride start, preferring the last successful role assignment. Remembered devices are reconnected at start **in the background**: they are listed as `connecting` before the first tap, become `ready` when they answer and move to `reconnecting` (retried on the DEV-07 ladder until they answer or are forgotten) when they do not — never a terminal `lost` after one attempt. A remembered connect only opens the link to a device that is advertising in a short start scan (a device the adapter merely has cached is refused `NotFound` instead of holding the radio in its connect timeout), and a failed connect of one device never resets the radio or drops another device's live link. One connect owner runs pair, add, remembered and ride reconnects on the device lane. The three-tap start does not wait for the radio — until the control trainer is ready a ride starts record-only, exactly as with a `lost` trainer (PLT-15, §8.6; #281). **Remembered identity survives a changed platform address (device report F5, 2026-12-28).** The remembered device is looked up by its remembered identity — the stored platform address, or the advertised name **and** the peripheral kind when the address changed — and the id it answers under is adopted by the registry entry, the stored remembered row and the stored per-metric source priority, so the next start reconnects the new address without forgetting the device first (DEV-13). A remembered device that drops while no ride runs — a sensor taken off, a trainer gone — is not left `ready` until the next read: the at-rest reconciliation moves it to `lost` and retries it on the same DEV-07 ladder; a device the adapter refused for its connection limit (DEV-14) is not armed. |
| DEV-12 | could | Support vendor-specific trainer services (Wahoo CPS, Tacx FE-C over BLE, Elite) behind the same device interface where FTMS is incomplete. **Backlog (2026-12-12):** no v1 commitment and no design owed; the matrix counts it as backlog, neither shown nor a design gap. |
| DEV-13 | must | Treat a peripheral that is reachable over **more than one transport** — the same Kickr over BLE on one device and over ANT+ on another — as one entry the operator assigns, not as two unrelated devices: the app shows the transports it can see and lets the operator choose which one to use, and the choice is per device because reachability differs per device. Identity across transports cannot be proven automatically, so the merge is an explicit operator action or a match on a strong identifier where the protocol supplies one; the app never silently assumes two entries are the same peripheral. **The platform transport address is not the identity (device report F5, 2026-12-28).** A BLE peripheral's platform address can change between sessions (a random or rotating address): a remembered device is matched on the identity that stays — its advertised name **and** its peripheral kind (service) — never on the old address alone and never on a name that is only an old platform address, and the stored id is updated to the address it answered under after a successful reconnect. This is the same peripheral on the same transport coming back under a new address (DEV-11), not a cross-transport merge: a peripheral of another kind, or one without the matching identity, is never silently merged. |
| DEV-14 | must | **Name the Bluetooth adapter's connection limit (2026-12-28, device report F4).** The number of simultaneous BLE links this app holds is bounded by the Bluetooth adapter and its operating system, never by the app: the Bluetooth Core Specification defines the controller error *Connection Limit Exceeded* (0x09, Part F §2.9) for "an attempt to create another connection ... because the Controller is already at its limit of the number of connections it can support" and states that the number is implementation dependent. When the adapter refuses another link the app answers the named reason `outOfSlots` (DEV-01), leaves the links already up in place and their devices `ready`, and carries a limit sentence on the refused device's line: the links observed at that moment plus the maximum the stack reports where it names one, otherwise that this Bluetooth adapter cannot hold another connection — never that another program may be using the device. A limit refusal is permanent and is not retried (ERG-01). |
| ERG-01 | must | Drive every ERG target through one setpoint state machine (requested, applied, drift, retrying, warned, diverted, resolved); re-write the same target on the exponential backoff of §9.4 (0.5, 1, 2, 4 and 8 s, then a 15 s cap; six writes per target), never retry a permanent error, and record every attempt with time, target, acknowledgement and outcome (§9.2, §9.4), and raise no notice when a retry repairs the target, leaving the value row and the target trace unchanged. |
| ERG-02 | must | Decide that a target was not taken over by either detection rule in §9.3 — sustained deviation beyond `max(10 W, 5% of target)` over a 5 s window after settling, or an acknowledged write that leaves measured power within 5 W of its pre-write value for 10 s — and classify the fault as transient or permanent. |
| ERG-03 | must | Acknowledge and resolve an open setpoint notice automatically within 2 s of the connection being restored and control re-acquired, once the target has been re-applied and measured power has stayed inside the band for 5 s, without a user click, recording the acknowledgement as automatic (§9.8), never resuming a paused workout and never switching a diverted workout back to ERG. |
| ERG-04 | should | Write every setpoint write, retry, fault decision and notice transition to the per-ride connection log (DEV-10) with timestamps and error codes. |

**Robustness stance:** a lost control link must never stop the recording. The
system degrades from "control + record" to "record", says so on screen, and
keeps trying. A lost sensor must never invalidate the ride. Nothing is
interpolated and presented as measured.

### CAP-02: Live view and graphs

**Definition:** show the ride as it happens, at the density the context allows —
a glanceable workout screen on the app, a graph workspace on the laptop.

**Why it exists:** mid-interval, the athlete can read six numbers and nothing
else; after the ride, the same data must support exploration. Both views read
the same series so they cannot disagree.

| ID | Pri | Behaviour |
|---|---|---|
| LIVE-01 | must | Provide a workout-mode screen built around a **zoned gauge — not a graph, and no needle**: a 240° arc whose **outer thirds are the warning colour** ("too little" left, "too much" right) and whose **middle third is the success colour**, that middle *being* the tolerance band `±max(10 W, 5 % of target)` — the same tolerance the ERG fault rule uses (ERG-02), so gauge and fault rule cannot disagree. The arc spans **±15 % deviation**, which is what makes the band a third rather than a seam; the current value is a **dot on the arc**. The **target in watts stands in the screen header**, never repeated in the list. The body carries **ten numbers in four rows**: power, heart rate (showing `N.A.` when no strap is connected) and cadence each as **current left / interval average right**, plus one `remaining` row with **interval remaining left and workout remaining right** — one two-column pattern in every row, legible at arm's length without scrolling. Notices are **not a region of this screen**: an **icon in the gauge's free upper-right space** opens the detail on tap (NTC-02). The app never renders the live graph (that is LIVE-02). A missing heart rate shows **`N.A.`** in its row rather than collapsing it, so the four-row pattern is identical on every ride (2026-12-05), and the dot **jumps** at an interval boundary instead of gliding — computed against the **momentary** target, so it travels through a ramp rather than standing still. **On a free ride** the same screen carries no plan: the two remaining-time rows give way to the ride clock `ELAPSED` (and, in SIM, the `RESISTANCE` row), and the gauge is greyed while no watt target exists and otherwise draws the band, dot and delta of the manual target (WKT-26). **Current values average the 1 s update window** (operator decision 2026-12-30, issue #678): when a sensor delivers faster than the 1 s workout update, each of power, heart rate and cadence reads the half-up mean of every measurement of that metric from the resolved source inside the 1 s ride-time window aligned to whole ride-time seconds instead of the last reading, while source, age and stale flag stay those of the newest sample. |
| LIVE-02 | must | Provide a live graph during the workout with **exactly two y-axes**: the **left axis is watts** and carries both **actual power (solid)** and **plan/target power (dashed)**, the **right axis is heart rate in bpm**, also plotted on the same canvas. Rolling window of at least 10 minutes, axis titles `Power (W)` and `Heart rate (bpm)`, gridlines following the left axis; no third axis is introduced — cadence is not drawn on this plot (§10 of the style guide). The window switches to the whole ride on demand without disturbing the recording, and the newest sample is on screen within 200 ms of arrival (NFR-09). **On a free ride** (operator decision 2026-12-20; amended 2026-12-20, sixth pass) the same live graph shows the watts actually ridden as the solid trace only — no dashed plan/target trace and no zone fill, because there is no plan (WKT-26) — and its **playhead** (the 2 px vertical line at the current ride time) is drawn: it starts at 0:00 at the left edge of the rolling 10-minute window and moves with the ride time as the window slides, with no window switch; the compact app shows the same gauge as a planned ride — greyed while no watt target exists, live (band, dot, delta) once the manual target is set (LIVE-01, WKT-26). **One graph point per 1 s update window** (operator decision 2026-12-30, issue #678): when a sensor delivers faster than the 1 s graph update, each window's point averages (half-up) its power and heart-rate samples over the samples of the window that carried that channel, stamped with the newest sample's ride time (and the plan time derived from it), so a 1 Hz source keeps its exact samples. |
| LIVE-03 | must | Show target versus actual power **on the watt axis of the same plot** — actual solid, plan dashed (never reversed, so the pair survives greyscale) — plus a numeric delta, updated with every sample; the plan trace is the workout's target curve for the whole visible window, not a single point. **The plan is drawn as a filled area**: the region below the plan line is tinted in the **zone colour of the plan at that moment** (style guide §13), muted rather than saturated, so the block structure and its intensity zones are readable at a glance without competing with the two traces. Fill changes at a zone boundary and nowhere else. |
| LIVE-04 | must | Show interval progress **without a text block**: the multi-colour progress bar (LIVE-11) says where the athlete is and what is still coming, the `remaining` row (LIVE-01) carries the exact interval and workout times (a free ride shows its `ELAPSED` ride clock and the header carries `Free ride` with its mode line instead, WKT-26), and the screen header carries the current block's name and the repeat index. |
| LIVE-05 | withdrawn | **Withdrawn 2026-12-14: an athlete can never split a block.** The only block action on a ride screen is **`Next`** — skip the current block (WKT-12); the athlete may also set more repeats before Start (WKT-06), and a scaling change is not a block split (WKT-29). There is no manual split and no separate "lap" concept in the app, the data or the export. The ID is kept and not reused. |
| LIVE-06 | must | Show data freshness per source and a visible stale indicator within 2 s of a dropout, with no dialog and automatic clearing when samples resume. Each source also shows the age of its last sample, and a stale source never stops the other streams. |
| LIVE-07 | withdrawn | **Withdrawn 2026-12-12: the metric picker.** There is one ride layout with fixed metrics; the athlete does not choose which numbers it shows and nothing is owed. The ID is kept and not reused. |
| LIVE-08 | withdrawn | **Withdrawn 2026-12-04.** No audible or visual alarm when power leaves the target band: the athlete sees the deviation on screen and does not want to be told. Interval countdown signals are WKT-21. |
| LIVE-09 | withdrawn | Withdrawn — superseded by CLU-10, which makes a second device on the same network a paired, mirrored cluster member (a `should`: the cluster is v0.5, §1) instead of a standalone read-only viewer. The ID is kept and not reused (§12). |
| LIVE-10 | must | Show **cadence as a number, never as a chart**: the current value renders in the **live stats strip above the graph** (and in the app's metric row), with the same freshness and stale rule as the other sources (LIVE-06). No cadence plot, no shared axis, no second chart below the power plot (2026-12-04). |
| LIVE-11 | must | Show a **multi-colour progress bar** of the workout directly under the gauge (2026-12-05): **time-proportional** across the whole plan, so a 20-minute block is four times as wide as a 5-minute one, coloured in the **zone colours** of the segments it spans, with the completed part **whitened** so that "how far am I and what is still coming" is one glance — the athlete sees the next zones before arriving in them. No scrolling, no labels, no animation beyond a linear advance. **A free ride shows no progress bar at all**: with no plan there is no timeline to divide into zones or blocks, so the bar is absent in both SIM and ERG (operator decision 2026-12-24, WKT-26; the neutral elapsed bar named in the 2026-12-20 revision is withdrawn). |
| LIVE-12 | must | Hold a paused ride as its own state: **pause freezes the workout clock** and every remaining time, **steps the target down to 20 % of the current watts** — hard 20 % with no floor, so a 60 W target becomes 12 W, and no warm-up exception — and suppresses prompts while it lasts; **resuming restores the full current target immediately**, with no ramp and no intermediate setpoint, and a **5 s lead-in** gives the athlete time to settle into it, the countdown running through and **no tap cancelling it**. **The 5 s lead-in is not workout time** (2026-12-13): `Continue` writes the full target and starts the countdown, but the clock and every remaining time stay frozen until it clears at 5 000 ms, so the resumed interval keeps the time the pause froze, its samples start at the clear rather than at the tap, and no block boundary moves on the workout clock. **The resuming card shows the countdown** (operator report 2026-12-20, amended 2026-12-20, eighth pass): while the lead-in runs, the card's large figure is the remaining seconds — `5`, `4`, `3`, `2`, `1`, one number per second, read from the core's lead-in clock with no UI timer — over the five-segment track whose segments light in step with it, and the frozen `ELAPSED` time stays visible in the caption line above the figure (`ELAPSED 37:30`); the paused card (no lead-in) keeps the frozen time as its large figure. **`End workout` ends the ride immediately**, one action, and lands on the summary — no confirmation, except on a ride under 5:00, where SYNC-18 raises the short-ride dialog first: `Save` finalises and opens the summary, `Discard` drops the ride. The phone carries no back control — back is the platform gesture — and the laptop keeps its existing exits; neither pauses through a second mechanism. |
| NTC-01 | must | Model every Race Mode notice as **an announcement with an 8 s cooldown and a standing state** — three parts that must not be confused (2026-12-08): the **announcement**, its **8 s cooldown**, and the **standing state** of a condition that outlasts it. **The announcement** is the notice itself, over the live screen — the gauge icon on the app, the reserved rail on the laptop — carrying severity, cause, phase (warm-up or after the first interval), tone flag, **actionability** (`recoverable — no action` or `not recoverable — the action slots the control mode offers`), its actions in the slots the control mode offers (NTC-04), and lifecycle (raised, escalated, acknowledged, resolved), shared unchanged by app and laptop under the parity contract (§9.5). **The cooldown** ends every announcement **8 s after it was raised, without any tap**, on both clients. **8 s is uniform for every severity** — no severity keeps a notice longer — and the deadline is fixed when the notice is raised: no tap, no dialog and no setting pauses, restarts or extends it. A notice that ends this way leaves **`cleared automatically`** in the ride log, so the review shows it was announced and never dismissed by hand; the notice record itself is not dismissed with it and still resolves when the condition clears. **The standing state** carries a condition that outlasts its announcement — trainer gone, sensor stale, a fault the rider has not fixed — in the **laptop's reserved notice rail** and the **phone's status row on the live screen**, never as a notice that refuses to go away. It reads the same record, has no cooldown of its own and carries no action slots, and it is removed only when the condition clears or the ride ends. Tapping it reopens the announcement as a new occurrence with its own 8 s — the only way Pause and Sim come back once the announcement has cleared (2026-12-08). A **standing-only** condition — a sensor source that stopped sending (no data within twice its expected period, LIVE-06) — raises its record without any announcement at all: no cooldown at raise (`clears_at == raised_at`), no tone, no action slots, never escalated, and it is removed when the source's first fresh sample arrives; tapping it reopens an ordinary 8 s occurrence (2026-12-23). |
| NTC-02 | must | **An app notice opens a dialog that takes over the 8 s announcement without pausing it.** The notice is an icon in the gauge's free upper-right space, and tapping it opens a dialog (2026-12-05) that shows the notice's short description and its action choices — Pause and Sim in ERG, Pause alone in SIM (a notice offers only actions that do something in the control mode, NTC-04) — when the fault is not recoverable, nothing but the description and a dismiss while it is recoverable. The dialog is the only surface allowed to cover the screen, and closing it returns to a screen **pixel-identical** to the one behind it: the numbers, the gauge and the progress bar never move, because nothing was reserved and nothing was reflowed. On the **laptop the reserved rail stays** and no dialog is used. This replaces the earlier "no overlay, reserved rail on both clients" rule. **The dialog takes over the announcement and never pauses the cooldown** (2026-12-08). The 8 s deadline is fixed when the notice is raised: opening the dialog, closing it or dismissing it neither restarts, extends nor freezes it. When the cooldown ends the dialog closes itself and returns the pixel-identical screen, and the record carries `cleared automatically` even if the rider had it open. The dialog is therefore never where a notice stands: a fault still present lives in the phone's **status row**, which opens a fresh announcement with its own 8 s when Pause or Sim is needed (NTC-01). An action tapped inside the dialog still takes effect immediately. |
| NTC-03 | must | Sound a tone for a warm-up notice when audio is enabled, always paired with the visual notice and never as the only signal, and sound no tone once the workout has entered the first interval (§9.5). |
| NTC-04 | must | **A notice offers only actions that do something in the current control mode** (2026-12-29): in **ERG** an actionable notice renders **two fixed slots — Pause then Sim**, at equal size; in **SIM** it renders **one fixed slot — Pause** (no Sim, it would be the no-op) and the body says `Choose Pause.` instead of `Choose Pause or Sim.`; in both modes **no action group at all** while the fault is recoverable. The slots are the list the core sends (`actions`: `["pause", "sim"]` in ERG, `["pause"]` in SIM) and the UI renders exactly that list — it never derives a slot from the mode itself. Never reorder, insert or resize a slot when actionability, control mode or emphasis changes, and keep the rail's height as the slots appear or disappear; resolve emphasis only through the theme's primary and secondary action tokens, so no screen hard-codes primary styling; a screen that applies primary emphasis outside the theme token fails review and the UI token assertion (§9.7). |
| ANA-11 | must | **Moved from CAP-05 to CAP-02 (2026-12-07).** Use a **seven-zone model** based on `% FTP` in every zone view — **Z1** active recovery, **Z2** endurance, **Z3** tempo, **Z4** threshold, **Z5** VO₂max, **Z6** anaerobic, **Z7** neuromuscular — and mark **Sweet Spot (SS)** explicitly as a named band of **88–94 % FTP** that straddles the Z3/Z4 boundary: SS is not an eighth zone, but it is always shown and labelled wherever zones appear, because it is the band the athlete trains in. Each zone has one fixed colour from the style guide (§13) used consistently in workout overviews and zone distributions, and colour is **never the only cue** — a zone is always legible by its number and name too (NFR-23). Zone boundaries are **fixed** (2026-12-04) — not a setting, not editable — and every stored zone figure names the model and its boundaries (DATA-13). |

### CAP-03: Workout library and execution

**Definition:** turn a folder of workout templates — plus a **planned list that
starts with today** — into previewable, adjustable, executable sessions.

**Why it exists:** a smart trainer is only useful when something tells it what
to do. The library must be inspectable at a glance, editable before the first
pedal stroke, honest about what will be ridden, and able to answer what is
planned for today without a calendar.

| ID | Pri | Behaviour |
|---|---|---|
| WKT-01 | must | Treat the folder the app configures as the library — `<data-dir>/workouts/`, fixed in v0.1 (2026-12-18); an athlete-facing setting to point the library at another folder is deferred to a later version. Every valid template file in that folder appears without an import step, and removing a file removes it from the library without touching ride history; the library opens and renders in full with no network request. |
| WKT-02 | must | Define a native template format expressing ordered segments, repeat groups, target power (absolute or % FTP), target cadence and labels. **Every template file carries a format `version`** (2026-12-16, Q21): a file with no `version` and a file whose `version` the app does not know both fail validation and are counted with the rest of the failed files (`WKT-13`) — a template from a newer format is never guessed at. |
| WKT-03 | must | Render a thumbnail profile for every template in the library list, generated at load time from the template data. |
| WKT-04 | must | Render a full-size profile in the template detail view with segment boundaries, targets and repeat-group brackets. |
| WKT-05 | must | Generate every preview from the parsed template model at runtime; store no per-template images and permit no template to reference a hand-made profile image. |
| WKT-06 | must | Allow the repeat count of a repeat group to be changed before Start in whole blocks only, through an integer control; only the repeat count changes, and work, recovery, warm-up and cool-down durations are untouched. |
| WKT-07 | must | **Derive the total workout duration from the template and its repeat count, and show it as a value** (2026-12-12, replacing the request-based control; caption removed 2026-12-20): the duration block carries the figure the plan actually has, beside the repeat control in one row (repeats left, duration right), with **no caption** — the `from the repeat count` wording was removed as unnecessary text (operator decision 2026-12-20); there is **no duration control** — no `−`/`+` steps, no wall-clock request, no bounds hint — because time is changed only by changing whole-block repeats (WKT-06), which is what the plan is built from (WKT-10). The floor of the withdrawn control survives as a validation rule: a plan below warm-up plus cool-down plus one block is never built (WKT-08). |
| WKT-08 | must | **The repeat count is bounded, and the bound is a disabled control, not a message** (2026-12-12, replacing the rejection wording): the count is an integer in `1..99`; with a stepper there is no free input, so no fractional or out-of-range value can be entered and there is no error text — at `99` the `+` is disabled, at `1` the `−`, and the duration follows the count (WKT-07). The plan builder still refuses a fractional or out-of-range count, so no code path can start a workout with one, but that refusal is internal and never reaches the screen. |
| WKT-09 | must | Recompute and display estimated duration and total work (kJ) after every pre-start adjustment, labelled as estimates; the duration shown is the derived value, not an input. **There is no load figure** (2026-12-16, operator: *"we do not compute workout load"*): the app computes no training load, and the estimate block carries the two figures above only. |
| WKT-10 | must | Update the full profile and the duration and work figures within 100 ms of any pre-start adjustment, so what is shown before Start is exactly what executes, and the executed plan's checksum equals the previewed plan's checksum. |
| WKT-11 | must | Execute the adjusted workout in ERG mode with a defined target ramp and smoothing policy, a configurable cadence window, and target changes applied once per segment, within 1 s of the boundary; when the trainer rejects a target the error is shown, the previous target is retained and recording continues. |
| WKT-12 | must | Support pause and resume and **advance to the next block, forward only**, during execution, recording each intervention in the ride; pause freezes the workout clock and steps the ERG target down to 20 % of the current watts (LIVE-12), and resume restores the full target immediately. **The 5 s lead-in sits outside the workout clock** (2026-12-13, LIVE-12): the resume is recorded at `Continue` with the lead-in written as part of the paused span, while the clock, the block's remaining time and the plan's timeline restart when the countdown clears — so no block loses time to a pause and no boundary moves. **There is no step back** (2026-12-12): the ride screen offers one block action, `Next`, and no `Previous` — a block that has been left cannot be re-entered by stepping backwards, and the execution requirements, the phone bar and the laptop bar all say so. |
| WKT-13 | should | Validate templates on load and, when an import fails, report it in a dialog that carries the count only — `Could not load 4 files` over `4 of 8 templates` — without any per-file reason and without hiding the rest of the library. **The per-file reason requirement was dropped on 2026-12-12** (operator: *"Der Grund muss nicht pro Datei erfolgen. Wichtig. Das gilt nur für den Import."*): the athlete gets one count, one action, and fixes the files blind; validation still detects the five §8.2 failures, but the screen names none of them. |
| WKT-16 | must | Persist an FTP change the moment it is confirmed, and apply it to every `% FTP` target from the next segment boundary: the interval already running keeps the target it started with, no already-written setpoint is recomputed, and every estimate recomputed after confirmation uses the new value. A pending edit is discarded only by an explicit cancel before confirmation, which leaves the stored value untouched; confirming writes through and survives restart (PLT-17). **FTP is entered by hand** (2026-12-04): there is no test protocol, no estimation and no automatic derivation from a ride; when no FTP has ever been set the app uses **200 W** and labels it as the default wherever a `% FTP` target is shown. **The FTP the athlete may enter runs from 150 to 400 W** (operator decision 2026-12-20: the upper limit is raised from 300 to 400 W, the lower bound stays 150 W) and **the bounds are never displayed** — no bounds line under the pre-ride check's FTP control, no range figures in the Settings dialog hint; an entry outside the range is refused with an inline message naming the range, and the step buttons stop at the bounds. The pre-ride check draws **no `effective FTP` line** (operator decision 2026-12-20) — the base FTP is the one pre-start figure. |
| WKT-17 | must | Remember the control mode a workout **started** in — exactly one of **ERG or SIM** — and start the next workout in that mode, carrying it visibly on the pre-start screen with a one-tap override and recording the carried mode and its source in the ride. The value is written when the workout starts, not when it ends: a later failure, a fallback to Sim, a mid-workout switch to SIM (WKT-18) or a change of the ride's FTP scale (WKT-19) does not change what is remembered, and Start offers only those two modes. The switch is a per-ride event, not a mode-memory write (§9.1, Q13). |
| WKT-18 | must | Switch the control mode during the workout, in both directions and at any point, without ending the ride: **ERG → SIM** releases the ERG setpoint in one release command and stops enforcing a target, so the rider controls resistance or gears; the core then writes the SIM gear selected by WKT-26 (`0x04`, amending 2026-12-23) when the trainer accepts gear writes — on **both** ride kinds (amending 2026-12-24, #346): a planned ride in SIM has the same gear control, selected against the plan's momentary target at the switch (the free ride against its manual watt target / effective FTP), and re-written on the way back from ERG when the athlete chose one. **SIM → ERG** takes the target the plan calls for at that moment — recomputed against the effective FTP in force (WKT-19) — and holds it from the next setpoint write, through the ordinary retry policy (§9.4) when the write is not taken. On a **record-only ride** — DEV-05 no device or DEV-01 read-only trainer, for a planned ride or a free ride — the switch is a mode change only: the plan target (or the manual free-ride target, WKT-26) stays visible, `enforcing` stays false, the setpoint machine stays `idle`, nothing is written to the trainer and the `ModeSwitch` intervention is recorded like any other switch (amending 2026-12-24); the SIM gear is still determined and shown there, and a `set_gear` press is accepted and shown with no port write. The switch interrupts neither the recording nor the interval clock: no sample is dropped and the clock neither pauses nor jumps. It is recorded as an intervention with timestamp and block index, and it does **not** rewrite the stored start mode, which stays what the workout began in (WKT-17). The screen shows the mode in effect and labels the target as enforced in ERG or as a reference in SIM (§8.8, NFR-58). |
| WKT-19 | must | Scale the FTP the workout is ridden at, not the plan: every workout starts at **`n = n₀`** — the **stored start scale** the pre-ride check shows, 105 % on `L02` meaning `n₀ = 5`, `n₀ = 0` at the default 100 % (PLT-15) — so `effectiveFTP = baseFTP × (1 + n₀/100)` at Start, and each **+1 %** step adds **1 % of the start value** to the effective FTP — `effectiveFTP = baseFTP × (1 + n/100)` with `n = n₀ + d`, `d` the steps this ride takes, additive and never compounding — within **50–200 % of the start FTP** (`n` from −50 to +100, settled 2026-12-04, Q24 closed; the stored start scale is bounded by the same range, 2026-12-14). **The scale is adjustable at any time, including during a ride** (WKT-29): the scale stepper sets the scale for **every future target value**, and every `% FTP` target — **the block currently running included** — is always `percentage × effectiveFTP` for the current scale. The ride's own steps `d` are per-ride and are **never written back** to the stored start scale, so the next workout starts from the stored value again. The interval percentages, the plan, the preview and the checksum do **not** change; every `% FTP` target and ramp endpoint becomes `percentage × effectiveFTP` (absolute-watt targets are untouched); both ride screens show the live `effective FTP`; in ERG the setpoint follows at the next setpoint write and never jumps to the end of a ramp, in SIM only the display changes — on a planned ride the ScaleStepper therefore steps aside for the gear stepper in SIM (WKT-29, amending 2026-12-24): the scale stays in force, shows as the effective FTP in the target and delta lines and is stepped in ERG; **the gauge and the graph keep their existing form** — only the target values they draw follow the scale; the ride stores the base FTP, the stored start scale `n₀`, the step count and the watts actually ridden, and a completed interval keeps the watts it was ridden at (§8.9, NFR-59). **Refused write (2026-12-21, review #280):** the step is the driver's intent and takes effect and is recorded at once; `writtenTargetW` stays the last acknowledged target until the ack, and a transient refusal runs the §9.4 retry ladder with the identical target — it never rolls the step back (§8.9). |
| WKT-20 | must | Provide exactly one scheduling surface: a **planned workouts list that starts with today**. It shows every planned workout dated today or later, ordered by date, each as a preview thumbnail generated from the workout's plan model (WKT-03, WKT-05) with its duration and estimated work; one tap on an entry opens that preview with Start ready and no intermediate screen, and Start begins the workout. There is **no week view, no month view, no drag-and-drop and no periodisation** — the list is the whole of scheduling. It is filled from planned entries held in the local store — each naming a template in the folder library (WKT-01) and a date — and, when the operator enables the setting, additionally from Intervals.icu's documented planned-workout events endpoint, read-only and off by default (PLT-11, §8.10); a remote planned workout appears without an import step and is previewed from its structured `workout_doc`, and an unreachable service never hides or empties the cached list. **This list supplies the workout PLT-15 pre-selects**: the first entry dated today, or, when none is dated today, the last workout ridden (§8.6, §8.10). |
| WKT-21 | must | Sound **interval signals, grouped into categories the athlete switches on or off in settings** (interval countdown, workout end, notice tones — each independent, so a quiet ride is possible). A countdown before an interval ends is **five beeps — `beep, beep, beep, beep, beeeep`**: four short beeps on one tone, then one **long** beep exactly on the boundary in its own tone that is always the same; an interval shorter than **15 s** gets **two beeps — `bip, beeeep`**, the second being that same long boundary tone. Every signal is paired with a visual change and never carries information alone (NTC-03), a switched-off category is silent, and **no tone is played for a power deviation** — that alarm was withdrawn (LIVE-08). |
| WKT-22 | must | End a workout **without a cooldown ritual**: on the last beep the trainer **keeps the resistance the workout ended in** (no release, no freewheel command, no reset), the recording stops, the ride is finalised exactly once (DATA-02) and the summary opens. Nothing keeps collecting samples after the end, and no later trainer command changes the resistance it was left in. **The natural end of the plan keeps the one-way finalise** (2026-12-29): it raises no dialog; the explicit `End workout` on a ride under 5:00 raises the SYNC-18 dialog before finalising and finalises only on `Save`. |
| WKT-23 | must | Show a **post-ride summary that lists every statistic one under another** — duration, average and max power, work in kJ, cadence, heart rate, the **zone distribution as one stacked bar** — computed over the **whole ride including warm-up and cool-down**, not just the intervals (2026-12-04: this is a stats-first trainer, so the full session is what gets described) — followed by a **table of time and share per zone** — with Sweet Spot reported as an "of which" line rather than an eighth segment (ANA-11) — the **interval table** with the columns Block, duration, target W, average W, average cadence and average HR — **no deviation column** (2026-12-04: the deviation is a live signal for the gauge, not a summary statistic) and the last block of the phone page since 2026-12-29 (operator finding 6, v0.1.25 — see DSN-05), the **power and heart-rate graph of the ride** at min/max compression with axis values, the devices used, and the **sync state per destination** (SYNC-07) — **no gap list** (2026-12-06: sensor gaps interest the athlete, not the operator) — with an explicit **`Done`** as the one primary action and **`Quit`** as a screen header text action (PLT-16): quitting closes the summary and never discards a ride that is already saved or synced. The summary is complete from the local record; a destination that was never configured shows as *not configured*, never as an error. |
| WKT-24 | must | **Ship a starter library** so the first run is not empty and the three-tap path works on day one: the five workouts of §8.12 — every time slot covered (30, 60, 90, 120 minutes), the 60-minute slot with two (Norwegian 4 × 4 and Over-Under 3 × 12) — as ordinary templates in the native format — not special-cased built-ins — so they can be previewed, adjusted, copied and deleted like any other. Every one is written in `% FTP` with no absolute watts, so a 200 W default still produces a sane ride, and the library is present **before** any external service is configured (SYNC-16). **Starter-seed ledger (amended 2026-12-24, #335):** the "written" is once per starter identity — the store records each starter identity it has already seeded (`library_seed_starters`, migration 27), so a starter added in a later release is written once on the first start after an upgrade in a store that never seeded it, while a starter the athlete deleted stays deleted. |
| WKT-25 | should | Offer **`Restore starter workouts`** in the library settings: it re-adds any of the five that are missing, leaves edited copies and the athlete's own templates untouched, and creates no duplicate of an entry that already exists (matched by starter identity, not by name). Restoring never deletes anything and never overwrites an edit (2026-12-04). |
| WKT-26 | must | Support a **free ride** (2026-12-05; operator decision 2026-12-20; SIM model amended 2026-12-23): a session with no plan, started from the home screen, running in **SIM mode** with ten gear steps **`0..=9`** (`0` = no resistance) and no target at start — recording works exactly as in a workout (DATA-01, DATA-02), there are no zones and therefore no zone bar (LIVE-11), there are **no laps** (the lap control disappears rather than doing nothing), there is **no progress bar of any kind** — the workout's plan bar has nothing to divide (LIVE-11), and switching into a workout later starts a **new ride** rather than appending to the free ride. **The free ride draws the live graph of the watts actually ridden** (operator decision 2026-12-20, overriding the 2026-12-06 "no graph" correction): the normal live-graph composition without any plan — the actual power trace (and heart rate when present), no plan/target trace, no zone fill, no overview strip, no plan target — **with the playhead**: the 2 px vertical line at the current ride time starts at 0:00 at the left edge of the rolling 10-minute window and moves with the ride time (amended 2026-12-20, sixth pass); the compact app is the workout screen without a plan: the gauge is **greyed only while no watt target exists** and otherwise draws the zoned gauge — band, dot and delta — against the manual target (enforced in ERG, a reference in SIM) (LIVE-01, LIVE-02). **The free ride switches between SIM and ERG at any time** (WKT-18, §8.8): in SIM the **gear** (`set_gear`, 0–9, shared `−`/`+` stepper with step 1, no `%`, no label line, no bounds line; the `RESISTANCE` stat shows `n / 9`) is the control — the same gear control governs a **planned ride in SIM** (WKT-18, amending 2026-12-24), whose band/footer stepper shows the gear (`n / 9`, no label line — the same 44-px box as the ERG watt stepper) in SIM and gives way to the ScaleStepper in ERG (WKT-29); the core validates `0..=9` and the adapter writes FTMS Target Resistance Level (`0x04`, UINT8 0.1 over the `0x2AD6` range); in ERG the athlete sets a **manual watt target**, validated by the core to **25–1,500 W** in 5 W steps (the first SIM → ERG switch opens at the ride's effective FTP; the stepper shows the value and step, **no bounds line** — amended 2026-12-20, sixth pass) and written through the existing ERG setpoint path (setpoint machine, §9.4 retry ladder and §9.7 diagnosis; a record-only ride — DEV-05 no device or DEV-01 read-only trainer — shows the target and writes nothing). **Gear rules (operator decision 2026-12-23):** (1) **SIM → ERG → SIM** restores the SIM gear the athlete last chose — or the rule chose — and writes it to the trainer again; the start baseline 0 is not a choice, so the first return never falls back to the lowest gear; (2) without a remembered gear the core picks the gear whose **learned** wattage for that trainer lies closest to the current ERG target in force **but never above it** (a nearest gear above the target is skipped for a lower one; all learned values above → gear 0; a tie → the lower gear; the switch never raises the wattage); (3) an unknown watt/gear relation (no learned values) picks **gear 2**; (4) the app learns the watts per gear **per trainer** during rides in SIM — a planned ride and a free ride alike (amending 2026-12-24) — (after a 15 s settling window, from the resolved power source; damped merge per ride; flushed when SIM is left and at finish) and stores the map in the settings database (migration 26); **in both modes the third stat cell is `ELAPSED`**, the ride time from the elapsed clock, ticking with every poll (operator report 2026-12-20, sixth pass: the ride time was nowhere on the wide screen in SIM); the gauge renders **greyed out while no watt target exists** — the arc loses its zone colours and the target-relative delta line stays empty — and draws the band (`erg_tolerance` of the manual target, the same rule ERG-02 reads), the dot and the delta as soon as a manual target is set; the instrument never changes shape (`Gauge.css:61-65` greys the arcs only). The target and the SIM gear are kept across ERG → SIM → ERG, the 20 % pause hold applies as in a planned workout, and each switch records one `ModeSwitch` intervention. |
| WKT-27 | must | **Organise the library by the time the athlete has** (2026-12-06): the library view opens with **`YOUR WORKOUTS`** — the athlete's own templates, which are **not bound to any time slot** and always sit above the groups (2026-12-06) — and then groups the starter sessions under four duration slots **on both platforms** (laptop library and phone library show the same four groups, same order, 2026-12-06) — **30, 60, 90 and 120 minutes** — in that order, each slot a heading with its own list, and **the starter library holds one session per slot, except the 60-minute slot, which holds two** (WKT-24), so the first screen answers the only question that decides a session at 19:00 on a Tuesday. A template whose own duration is not one of the four appears under the slot it is closest to, with its real duration on the row (WKT-20 keeps the row honest); nothing is hidden and no template is ever silently re-timed to fit a heading. A starter's declared slot is the slot it is listed under even when its own duration is shorter: the Norwegian 4 × 4 is 38 minutes and sits in the 60-minute group with 38 min on its row (WKT-20 keeps the row honest). Slots with nothing in them still appear, with a single line saying so, because a missing group reads as a bug and an empty group reads as "you have nothing for 90 minutes". |
| WKT-28 | withdrawn | **Withdrawn 2026-12-12: the planned duration is not adjustable.** The five-minute scaling control, its `0.5×…1.5×` / `0.5×…2×` scaling order and its `45:00–90:00` bounds are removed from the product and from every screen: the duration block shows the figure derived from the repeat count (WKT-07), and time is changed only by changing whole-block repeats (WKT-06). No surface offers a duration step, and no requirement promises one. |
| WKT-29 | must | Offer the **scale stepper on both ride screens**, adjustable **at any time during a workout** — a bounded `−` / value / `+` control labelled `SCALE`, the value an integer percentage (`100 %` = base FTP), with the **recomputed target** in watts beside it and the live `effective FTP` in the target cell. It is changeable mid-block, at a block boundary and whenever the ride is running; every `% FTP` target, **the block currently running included**, is always `percentage × effectiveFTP` for the current scale (WKT-19), and a step changes `d` only — it **never writes the stored start scale `n₀`** (WKT-19). On the phone the control sits in the band above the bottom bar (`16, 690`, 190 × 56) with the target beside it (`218, 690`), the ERG↔SIM switch moving into the screen header (`182, 4` header-local; frame `198, 20`); on the laptop it sits in the screen header via the `ride-topbar` master (`1226, 4`, 190 × 56) and the target cell stays the single readout. **States:** normal (`SCALE − 100 % +`); at max (`200 %`, `+` dimmed `0.35`, no click target); at min (`50 %`, `−` dimmed `0.35`); paused (reachable but inert under the DSN-14 pause sheet); after a block boundary (the target follows the new scale and the new block). The `+` is disabled at 200 % and the `−` at 50 % with no error text (the WKT-08 shape); on a **planned ride in SIM** the stepper slot holds the gear stepper instead (WKT-18, WKT-26, amending 2026-12-24) — the ScaleStepper is shown and steps the scale in ERG, steps aside in SIM (the scale stays in force and shows in the `effective FTP`), and the target readout stays the plan's reference (`TARGET · NOT ENFORCED`); the control is **hidden on free rides** (no plan, no scale; the free ride's manual ERG watt target and its SIM gear have their own stepper, WKT-26); and **the gauge and the graph are unchanged** — `04` gauge 358 × 280 at `16, 80` (19 shapes), `L03` graph 984 × 484 at `424, 88` (59 shapes) (§8.9, NFR-59). **Refused write (2026-12-21, review #280):** a refused setpoint write never rolls the step back — the scale is the driver's intent, `writtenTargetW` is the last acknowledged target and the §9.4 ladder retries the identical target; every tap is sent in order and never dropped (§8.9). |
| ACT-02 | must | Define the **two** actions without ending the ride: Pause freezes the workout clock and steps the ERG target down to 20 % of the current watts (LIVE-12), keeping the notice until resume; Sim releases ERG into free/simulation (WKT-18, DEV-08), so the target stays displayed as a reference and no setpoint is written. Each action is recorded as an intervention and recording continues. |

The template model, render rules and adjustment algorithm are specified in §8.

**WKT-14 and WKT-15 were removed on 2026-12-07, with their stories.** There is no in-app workout
editor and no ZWO/ERG/MRC import; the library is never written from inside the app. It holds the
shipped starter sessions (WKT-24) and the athlete's own native files, and it grows from
structured-workout **import** out of Garmin and Intervals.icu (SYNC-17).

### CAP-04: Ride persistence and history

**Definition:** store every ride losslessly, make it addressable forever, and
expose it in history and export.

**Why it exists:** self-hosting is only meaningful if the data survives the
process that wrote it. A crash, a power cut or a bad migration must not cost a
ride.

| ID | Pri | Behaviour |
|---|---|---|
| DATA-01 | must | Append **every sample the device sends, at the device's own rate** — no averaging, no decimation, no fixed output rate — to a durable log as it arrives, committing at least once per second, so a power cut loses at most the last uncommitted second; after a restart the ride is recovered to the last committed sample with the gap recorded, the summary is recomputed from the raw log, and no second ride is created. |
| DATA-02 | must | Finalise a ride exactly once into an immutable summary (start, end, duration, work, averages, zones, intervals, devices, gaps) with a stable ride ID. A ride discarded through SYNC-18 is never finalised and never stored. |
| DATA-03 | must | List history with date, duration, work and sync state, filterable by date range and template without a full reload that loses the current filter. Two hundred stored rides stay responsive to filter and sort. **The phone lists history too, in v1** (2026-12-06): without it a phone-only athlete can record rides and never see one again, and the only way back into a finished ride is the summary of the ride that just ended. Tapping a row opens that ride's summary; there is no separate phone detail screen. **Multi-select and batch actions (2026-12-29, issue 419, §6):** both compositions lead every row with a checkbox (44 × 44 hit; wide cell 48 px on the column plan 48 · 152 · 356 · 152 · 132 · 116 · 18 · 140 · 38 over 1152; compact 44 px beside the 314 px text column), the wide header checkbox and the compact `Select all` action carry the indeterminate state on a partial selection; the selection is a checked-id set with an anchor for the Shift range, Ctrl/Cmd toggles a row without opening it, Space toggles the focused row, Shift+↑/↓ extends, Ctrl/Cmd+A marks every filtered row and Escape clears the selection first. **The filter applies first:** the selection is pruned to the ids of the current read on every render, select-all only ever takes the filtered rides, a filter change drops the hidden ids, a sort change keeps the set, `Clear filters` never resurrects a hidden id and opening a ride drops the selection with the screen. A count line (`3 selected` + `Clear selection`) sits beside `Clear filters` (wide) or under the filters (compact); the selected row is `data-checked="true"` on `color.bg.subtle` while focus keeps its 1 px brand rim; the batch actions `Delete N…` (destructive) and `Sync N` (the one primary, disabled when no checked ride can be queued or repaired) sit in the shared wide shell footer (`Delete N…` leading, `Sync N` primary) and in the compact `BottomBarTwoAction` in the tab bar's place. |
| DATA-04 | must | Show a ride detail view that is **a graph, not a report** (2026-12-06): the whole ride's power and heart-rate streams drawn with min/max decimation, axis values in watts and bpm, and a hover cursor — plus one line naming the devices and the sync state. **Sensor gaps are recorded but not surfaced** (operator decision, 2026-12-06): the athlete does not want to audit dropouts, so the summary says nothing about them; the data stays in the record (DATA-01) because an export must still be able to explain a deviation (DATA-05). **This screen carries the single export entry** (2026-12-12, DATA-05). |
| DATA-05 | must | Export any ride as FIT (the primary export), TCX and CSV, reproducing **every stored sample without resampling**, carrying the ride's FTP as FIT `threshold_power` and its gaps as recorded events, so an external service scores the ride against the right FTP and can explain a deviation instead of hiding it. **One resolved series per metric leaves the app** (2026-12-04): the log keeps every source — both straps, both power meters — but the export carries only the source that was resolved at each moment, because two power channels in one file invite exactly the wrong comparison. **When a failover changed the source mid-ride, the export says so** — an event marker plus a developer field naming old and new source and the time — instead of presenting a spliced series as if it came from one device. **Interval targets travel with the ride** where the format carries them: FIT laps with target power per block, so target against actual is visible in the receiving tool without re-deriving the plan. A round trip through a FIT validator matches sample count, start time, duration and average power within 0.1%, and TCX and CSV carry the same timestamps and values. FIT is an export only — the canonical record is the native log (DATA-11). **Export is reached from the ride detail, only** (2026-12-12): that screen carries the single export entry; the post-ride summary carries no export action and the history list carries no per-row export. |
| DATA-06 | must | Keep raw samples separate from derived metrics so analysis can be recomputed after a formula change without touching the raw record. |
| DATA-07 | should | Detect and merge duplicate rides (same start and device set, or same content hash) without discarding either raw log. |
| DATA-08 | withdrawn | **Withdrawn 2026-12-12: editing rides is out of scope.** Trim, rename and annotation are not part of the application; a finished ride is immutable. |
| DATA-09 | should | Apply a retention policy (default: keep raw forever) with export-before-delete and explicit confirmation. **The export lives in the ride detail** (DATA-05, 2026-12-12), so the delete path offers no export, zip or file of its own and the confirmation states the consequence instead (issue 418). **Q48 = c (2026-12-22, issue 417): deleting a ride asks per synced destination** — the dialog offers the opt-in choice `Also delete in Intervals.icu` only when the ride is synced at Intervals.icu with a remote id, off by default, and the answer applies to that ride; the default delete makes no remote delete call (SYNC-13). **Batch delete (2026-12-29, issue 419, §6):** `delete_rides { rideIds, confirmed, remote? }` deletes the whole selection in the core through the same per-ride path — requested remote deletes (only Intervals.icu, only a `synced` ride with a remote id) first, then the local tombstone, one audit row per ride and requested destination with actor `manual`; one failing ride is a `failed` entry with its error text and never aborts the other rides, and `confirmed: false` refuses the whole batch. `HistoryRideDto.remoteTargets` names the outbound destinations that hold a remote copy (`synced` with a non-blank remote id). The retention policy itself deletes nothing automatically (NFR-15). |
| DATA-10 | must | Back up the ride store and restore it into a fresh instance with identical ride IDs and summaries and spot-checked identical samples, refusing a backup whose schema is newer than the target. **Replication is not a backup** (2026-12-04): the operator declined an export archive for v1 and treats the replicas on their own devices as the safety net, so the document records the consequence plainly — a deletion replicates, a corrupt segment replicates, and there is no history to restore from. The restore path stays required, so the archive can be added later without a redesign. |
| DATA-11 | must | Make the **native append-only log the canonical ride record** and every other format an export: what is stored, re-computed and compared is the native log, and FIT is an export only. No stored ride is ever read from an export, an export is never the authority in a comparison, and an import (Garmin, SYNC-10) converts once into the native log so that provenance, gaps, device identity and per-sample timestamps survive. A round trip through FIT therefore never becomes the source of a stored ride, and no schema, query or backup step depends on FIT (Q5). |
| DATA-12 | must | Keep every stored record **serialisable into a documented, self-describing format**, so a full export — rides, settings, athlete values, templates, planned workouts — can be added later without changing the store or its schema. Building the exporter is **not v1 work** (2026-12-04): the requirement is that the store never holds anything that could not be dumped, which constrains the store choice (DATA-10 stays the restore path). |
| DATA-13 | must | Store the athlete values a ride actually used **inside that ride's own record** — the FTP at start, the scaling step count and the resulting effective FTP, and the zone model applied (WKT-16, WKT-19) — so the ride is self-contained and immutable once finalised. Analysis reads those stored values, never the athlete's current ones. An FTP **history or progress view is out of scope** (2026-12-04): there is no versioned athlete-value timeline to browse, only the snapshot each ride carries. |
| DATA-14 | must | **Keep the ride complete enough for someone else to compute what we deliberately do not.** Every ride stores the full-resolution stream (1 Hz power, cadence, heart rate per source, with timestamps and gap marks) plus the FTP and max HR in force, so an external service — Intervals.icu in practice — can recompute normalised power, IF and TSS exactly from the export (DATA-05). The app itself **does not compute NP, IF or TSS** (2026-12-04): they are not on the summary, not on the live screen and not stored as derived values, and the summary stays a short list rather than a fitness dashboard. What must never happen is the reverse — a downsampled or gap-swallowed ride that no service can score correctly. |
| DATA-15 | must | Show the **single-ride best-effort (mean-max) power curve** and the **all-workouts Max curve** on the finished ride (2026-12-29, operator finding 5 of v0.1.25; Max and the dense 6 h ladder added 2026-01-01, operator ask #788): the best average power the ride held over the 23 log-spaced durations in the 1-2-3-5 log step — 1 s, 2, 3, 5, 10, 20, 30, 50 s, 1 min, 2, 3, 5, 10, 20, 30, 50, 60, 90, 120, 180, 240, 300, 360 min (1, 2, 3, 5, 10, 20, 30, 50, 60, 120, 180, 300, 600, 1 200, 1 800, 3 000, 3 600, 5 400, 7 200, 10 800, 14 400, 18 000, 21 600 s): the 1-2-3-5 second step up to 60 s (60 s explicit) and then whole-minute steps only, no fractional-minute points (operator clarification 2027-01-01) — on a logarithmic duration axis, watts linear — computed in the core from the ride's stored raw power samples (DATA-01), never from the decimated graph, which is too coarse for the short efforts. A power reading stands for the ride time up to the next power sample, never longer than twice the 1 Hz sample period (the same gap horizon the ride graph uses, DEV-06); every other millisecond of the ride `[0, duration_ms)` — before the first reading, inside a silence and after the last reading — weighs **0 W**, and a window of a standard duration slides over the whole ride, so a silence dilutes it as a rest would. Every ladder duration up to the ride's length is shown (the curve covers `min(ride length, 6 h)`); a gap never truncates it (2026-12-30, issue 680). **The ride's own length is the final duration** when it is not on the ladder (capped at 6 h; its best effort is the whole-ride mean, subject to the monotone envelope), so the curve always reaches the ride's end — a 29:52 ride ends at 29:52, not at 20:00, with the whole-ride average as its last point (2027-01-01, operator feedback #788); a ride shorter than 1 s has no curve point. A ride without a power source shows **no curve** (never zeros). **The curve never rises with duration**: the point reported for a standard duration is the lower of its raw best mean and the point reported for the next shorter standard duration (a monotone envelope over the ladder), so a raw rise between two non-multiple durations — e.g. 20 s→30 s, 2→5 min, 45→60 min — is never displayed and every reported value is a power the ride actually sustained for at least that duration (2026-12-31, issue 700). **The two-line graph with the `Ride` / `Max` legend**: the card draws the ride's own `Ride` line and the all-workouts `Max` line in one graph; per ladder duration **Max** is the maximum `bestPowerW` over the curves of every **counted ride** — finalised, no `ride_deletions` tombstone, not a `ride_merges` duplicate — origin-independent (recorded, imported, replicated or restored alike), the ride being viewed included; a ride without power or shorter than the duration contributes nothing and no point lies past the longest counted ride or 6 h; Max is recomputed on read and never stored (DATA-06). The card never appears without the ride's own curve, and Max is drawn only beside it, never alone. **The chart carries a caption line** under the compact power card and under the wide ChartPanel stating that the curve is the best average power per duration — mean-max (copy key `screens.summary.powerCurve.caption` = `Best average power per duration (mean-max).`; 2027-01-01, operator feedback #788). **The date-range analysis stays withdrawn**: the mean-max curve over a range of rides is ANA-01 (CAP-05, closed 2026-12-07) and is not built. |
| ANA-10 | must | **Moved from CAP-05 to CAP-04 (2026-12-07).** Compute every zone and normalised-power figure from the values stored **in the ride** (DATA-13) — its own FTP snapshot and scaling — so a later FTP change cannot rewrite history. Changing the athlete's FTP today affects the next ride and nothing already finalised; a recomputation that would alter a stored ride's zones is a defect, and an import that carries no FTP snapshot must say which value it was interpreted against. |

### CAP-05: Analysis

**Definition:** answer training questions across rides with reproducible computations
over stored streams.

**Closed 2026-12-07.** Analysis runs in Intervals.icu and is not built here. ANA-01…ANA-09
were deleted with their stories; ANA-10 moved to CAP-04 (data integrity), ANA-11 to CAP-02
(the seven-zone model every view reads) and ANA-12 to CAP-07 (athlete configuration on the
settings surface). The capability is kept as a closed record with no feature rows.

**2026-12-29 — one ride's own curve is DATA-15, not a reopened CAP-05.** The finished ride
page shows the single-ride best-effort (mean-max) power curve; because it reads one ride's own
stored series it is a ride figure under CAP-04 (DATA-15). The date-range power curve — mean-max
over a range of rides, ANA-01 — stays withdrawn, and analysis across rides stays in
Intervals.icu.

**2026-01-01 — the all-workouts Max is a DATA-15 ride figure, not a reopened CAP-05.** The
finished-ride power curve shows a fixed all-time best per duration over the finished rides of
the device's store (`Max`), recomputed on read from the counted rides; it is a ride-detail
figure under DATA-15, not ANA-01's date-range mean-max analysis, which stays withdrawn, and
analysis across rides stays in Intervals.icu.

### CAP-06: Interoperability and sync

**Definition:** move rides and workout structure to and from external services —
and, when the operator switches it on, athlete values — without duplication,
silent overwrite or lost work.

**Why it exists:** the athlete already uses Intervals.icu and Garmin. Sync that
retries badly, duplicates a ride or overwrites an edit is worse than no sync,
because it destroys trust in the record.

| ID | Pri | Behaviour |
|---|---|---|
| SYNC-01 | must | Upload finished rides to Intervals.icu through its documented API using the activity file endpoint and the ride's stable `external_id`, within 60 s of the finish whenever the destination is reachable (NFR-14). The per-ride view shows the destination, the time and the remote ID. **Only finalised rides upload** (2026-12-29): a ride discarded through SYNC-18 is never finalised and never queued. |
| SYNC-02 | must | Persist a sync queue locally so a ride that has not reached its destination stays queued across restarts and uploads with its original timestamp as soon as the destination is reachable again, after any number of restarts and with no manual action (a manual retry stays available). |
| SYNC-03 | must | Make every upload idempotent: retries and duplicate triggers must not create a second remote activity, and local state records the remote ID. A retry after a timed-out-but-accepted upload reports "already synced", not a new upload. |
| SYNC-04 | must | Detect duplicates before upload (already synced, same content hash) and suppress them with a visible already-synced state. |
| SYNC-05 | must | Apply an explicit conflict policy when the remote copy differs (edited remotely, deleted remotely, remote ID missing): never overwrite silently, and default to keeping local and flagging for review. A conflict lists the differing fields and offers keep local, keep remote metadata or detach; a remotely deleted ride stays local, is marked remote-missing and is re-uploaded only after an explicit repair that records a new remote ID. |
| SYNC-06 | must | Retry failed syncs with backoff (1 m, 5 m, 30 m, 2 h, 6 h), honour HTTP 429 and `Retry-After`, stop retrying on permanent authentication errors, and show the remaining wait. |
| SYNC-07 | must | Show per-ride and per-destination sync state (queued, uploading, synced, conflict, failed) plus an audit log listing every attempt with timestamp, destination, outcome, HTTP status and error text, with a manual repair shown as a distinct actor. **Cluster-wide upload state (2026-12-29, Q61):** the per-ride sync state is one cluster-wide state — the upload state and the remote ID converge across the paired devices, so every paired device shows the same state and remote ID for a ride; only the device that holds the destination's key talks to the destination and uploads (SYNC-16). |
| SYNC-08 | must | Provide a manual re-sync and repair action per ride and destination that is safe to run repeatedly. **Batch sync (2026-12-29, issue 419, §6):** `sync_rides { rideIds }` queues the `localOnly` rides of the selection and resets the backoff of the `failed` ones at every outbound destination whose `ride upload` is on (one audit row `queue` / `repair` → `queued` with actor `manual` per ride and destination), leaves pending rows alone without a duplicate, skips `synced` / `conflict` / `merged` / `notFound` with their reason word, stops with `switchOff` (no outbound `ride upload` on) or `authRejected` (no usable credential) when nothing may be queued, and uploads nothing in the call — the runner loads the due rows. |
| SYNC-09 | must | Store service credentials encrypted at rest, never in logs, and support rotation without losing the queue; a rejected credential is reported without printing the key, and replacing it resumes the queue without duplication. **Never replicated across the cluster (2026-12-29):** the key stays in the OS keystore of the device that holds the destination link and travels to no other device; that device is the only one that talks to the destination (SYNC-16). A device displaced by a takeover deletes its key from the OS keystore and its credential record immediately, before any further request — also when the takeover happened while it was offline and it only learns of the newer ownership record on rejoin (CLU-21). |
| SYNC-10 | should | Import activities from Garmin Connect through the free Personal API (pull-only, JSON and FIT) and de-duplicate them against local rides. |
| SYNC-11 | should | Upload rides to Strava within its application rate limits and record the upload ID. |
| SYNC-12 | should | Map fields explicitly per destination (name, description, privacy, sport type) with per-destination defaults and an opt-out per field. |
| SYNC-13 | should | Propagate deletions as tombstones so a ride deleted locally is not re-uploaded by a later replay. **Q48 = c (2026-12-22, issue 417): the athlete can also delete the uploaded copy at the destination** — only where the destination's API offers an activity delete (Intervals.icu `DELETE /api/v1/activity/{id}`; Strava has no delete-activity operation in its public API and Garmin is pull-only, so neither is ever a remote-delete target). One synchronous, confirmed request per destination, never queued: the remote delete runs first and the local tombstone delete only after every requested remote delete succeeded (2xx or 404 "already gone" counting as gone). A failed remote delete is a named, retryable error and leaves the ride, its `synced` state and its remote id untouched. One append-only audit row per requested destination records category `rideUpload`, event `delete`, outcome `remoteDeleted` or `remoteDeleteFailed`, actor `manual`, the HTTP status and the credential-redacted error text. A local store failure after a succeeded remote delete leaves the ride local and the next remote check records `remoteMissing` (SYNC-05); a local store failure after a succeeded remote delete never re-creates the remote copy. |
| SYNC-14 | withdrawn | **Withdrawn 2026-12-12: Garmin workout push.** The push direction was already reversed to import on 2026-12-07 and no push was ever drawn; the operator withdrew the row so the sync story keeps the destinations and mapping that exist (SYNC-11, SYNC-12). The ID is kept and not reused. |
| SYNC-15 | must | Synchronise athlete values through Intervals.icu when the operator enables it in settings: FTP first, then zone boundaries where the service exposes them. The setting is per destination, **off by default** and stored locally (PLT-17); the direction is `off`, `intervals → local` (the default when enabled) or `two-way`. A remote value arrives as a **proposal** with its value, source and timestamp, and never overwrites the local record — which stays authoritative under PLT-17 and WKT-16, so accepting a proposal is an ordinary confirmed FTP write that applies from the next segment boundary, and declining it leaves the stored value untouched. A conflict shows both values with their timestamps and which one would win, and a locally confirmed FTP is pushed only in `two-way`. Turning the setting off stops both directions, keeps what was already imported and deletes nothing; the athlete record names the source and time of the value it holds. **Cluster (2026-12-29):** the direction is an ordinary replicated last-writer-wins setting, editable on any paired device and enforced on the device that holds the destination's key (SYNC-16). An athlete-value proposal is visible on every paired device and can be accepted or declined on any of them: accepting writes the replicated FTP scalar, and the proposal and its declined state converge, so a declined proposal does not reappear on another device. |
| SYNC-16 | must | Offer **four independent on/off switches** per destination, so the athlete decides what crosses instead of one all-or-nothing link: **metadata sync** (FTP and max HR, with the other athlete values), **planned-workout download** (WKT-20), **template/library download**, **ride upload**. Each switch is enforced in the code path it names — upload off means zero upload attempts and nothing queued, download off means the list shows local entries only. **The app is fully functional with Intervals.icu never configured** (2026-12-04): no feature, screen or statistic degrades to empty because the service is absent, and every switch starts **off** (PLT-11). **`Disconnect`** (2026-12-22, Q42 = a): deletes the stored credential and returns all four switches to off; the queue and every ride stay, each ride falls back to `local only`, nothing is deleted locally or remotely; reconnecting needs the key again, and rides that were pending upload upload when `ride upload` is back on. **Cluster link (2026-12-29, Q61):** the four switches are ordinary replicated last-writer-wins settings — editable on any paired device, enforced on the device that holds the destination's key, and the key never travels between devices. A device that does not hold the key shows the link read-only as `Connected through cluster · <Device name>` with `Connect on this device` underneath, which asks for the key on this device and takes ownership, dropping the other connection. A takeover works while the previous owner is offline; the displaced device drops its key (OS keystore and credential record) before its next request once it receives the newer ownership record (SYNC-09). Only the key holder talks to the destination: rides recorded on other devices replicate to it and it uploads them, and while it is offline a non-owner's ride waits and shows `pending`. |
| SYNC-17 | could | **Import** structured workouts from Garmin and Intervals.icu into the library — the direction was reversed on 2026-12-07, so this row is import-only and the withdrawn push keeps its own record (SYNC-14). A pulled workout is converted once into the native template model (WKT-02) — ordered segments, repeat groups, absolute or `% FTP` targets, target cadence and labels — and a construct the native model cannot express is refused for that workout, never flattened or truncated, while the rest of the batch still imports; the refusal is reported the way WKT-13 reports a failed import, as a count with no per-workout reason (2026-12-12). An imported template records its source and the source's workout id and is matched on that id, so a re-import updates it in place and never duplicates it; a template edited locally is never overwritten (the incoming structure is a proposal, PLT-17). A re-import replaces the segments of an unedited imported template and bumps its revision, so a planned entry pointing at it uses the new structure from its next start, while a recorded ride keeps the plan and FTP snapshot it was ridden with (DATA-13); a workout deleted at the source stays in the library, marked `source removed`. Read-only toward both services, and it runs **behind SYNC-16's `template/library download` switch**, off by default: with the switch off no request is made and no imported template is added or shown. |
| SYNC-18 | must | **A ride under five minutes asks `Discard` or `Save` when the athlete ends it.** The dialog is raised by the explicit `End workout` of the Paused card (LIVE-12) only, on every session kind — planned workout, free ride, record-only — when the ride's wall-clock duration from the start to the tap, pauses included, is **strictly under 5:00 (300 000 ms)**; the threshold is one fixed constant in the core, with no setting. **`Discard`** drops the ride at once: it is not finalised, not stored, leaves no history entry, makes no upload attempt, queues nothing, writes no audit row and leaves no tombstone. **`Save`** finalises the ride exactly once (DATA-02), syncs it like any other ride (SYNC-01, SYNC-16) and opens the summary. A ride of 5:00 or more, the natural end of the plan (WKT-22), the guarded leave (PLT-16) and crash recovery raise no dialog and never discard; the **core** decides whether the dialog is required, and the UI only renders it and sends the chosen action. |

**Direction of travel:** local is authoritative for rides the athlete recorded
here. A remote edit is information, not an instruction. A remote deletion is a
conflict, not a delete. This is the opposite of most "sync" buttons.

Athlete values are the one exception this capability offers, and only when
switched on (SYNC-15): even then the remote copy is a proposal for the athlete to
confirm, never a write, and the local-first rule of PLT-17 and the next-boundary
application of WKT-16 decide what happens after confirmation.

### CAP-07: Platform and operations

**Definition:** run the app and the laptop client over one operator-owned data
set, with mode-appropriate layouts and no cloud dependency.

**Why it exists:** the two clients exist for different physical situations. The
app is mounted on the bars; the laptop is on a desk. They must not diverge on
facts, only on presentation.

| ID | Pri | Behaviour |
|---|---|---|
| PLT-01 | must | Ship the **Android** app first (priority 2, NFR-18) that can capture a ride, control a trainer over BLE and run the workout-mode layout. **iOS is deferred** (priority 5): building and signing it needs macOS and Xcode, the operator has no Mac, and nothing in v1 may depend on it — the same UI and core are kept portable so it stays an additive step rather than a rewrite. |
| PLT-02 | must | Ship the laptop client **for Linux first** (priority 1, NFR-18: the operator's Linux Mint machine is the development and first test target), then **Windows** (priority 3); it provides the graph layout and can control a trainer over BLE. macOS is not a target while no Mac exists. ANT+ is `could` in `Backlog` (DEV-03) and lands as an adapter behind the same device port (PLT-18) if that row is built, so no UI code changes when it arrives. |
| PLT-03 | must | Enforce a data-parity contract: same ride ID, timestamps, sample values, interval boundaries, summary metrics and sync state on both clients, within the tolerances in §6. Exactly one client holds the trainer lease: the other shows read-only live data and names the holder, and an explicit handover makes the previous holder read-only within 2 s (NFR-21). With more than two clients this is the Main/Mirrored membership (CLU-03), the election (CLU-04) and the single-writer permit (CLU-07). **Action acknowledgement (2026-12-29):** an action pressed on a non-Main is forwarded to the Main and is shown as applied only after the Main acknowledges it — the control shows a spinning animation while pending (no optimistic apply); if it is still unacknowledged after a short timeout (≈ 5 s) the spinner stops, one quiet notice says the action was not applied, and the screen stays as it was. **Handover (2026-12-29, Q65 = a):** the handover is automatic — the cluster grants it itself and the user does not notice; there is no user-facing `Take over` action. |
| PLT-04 | withdrawn | **Withdrawn 2026-12-12: one layout; no second analysis view.** The two-layout requirement — workout mode plus an analysis mode over the same data, selected by context, overridable per client — is dropped by the operator's decision. The workout layout is the only layout the product has and none will be built; the ID is kept and not reused. The per-client override and its picker go with it, and analysis happens on the ride detail (DATA-04), never in a second layout of the ride screen. |
| PLT-05 | must | **A ride never needs a connection.** It is captured and saved **`local only`** on the device that records it — from the first sample through pause, finish and quit — and reaches the paired devices and the sync destination as **`pending`** changes that converge whenever a peer or the destination is reachable. No feature other than convergence waits for one: pairing, templates, history, analysis and export all run on the local store (PLT-06, PLT-17), and a ride held `local only` is a complete ride, not a degraded one. The history states `local only` for a ride no peer holds, the cluster screens state `pending` for changes that have not converged, and a peer that has stopped reporting is `silent` or `lost`; none of these is an error, and no screen offers a mode to enter or leave. **Cluster-wide history word (2026-12-29, Q61):** the history word is one cluster-wide state — the converged upload state of the ride (SYNC-07), read the same on every paired device; a ride no destination holds reads `local only`, and where a destination link exists with `ride upload` on and the upload has not happened yet, the ride reads `pending` — also on a device that does not hold the destination's key (SYNC-16). |
| PLT-06 | must | Hold a **complete replica** of the athlete's store on every device — rides, settings, athlete values, templates, planned workouts — so any one device is fully usable with the others absent and no central service exists anywhere in the product. |
| PLT-07 | must | Pair two of the operator's own devices directly, with no account and no server: a **QR code** when a camera is available, otherwise a **six-digit code that rolls** on the pairing device, entered on the other. Pairing grants trust; unpairing revokes it and stops replication. |
| PLT-08 | must | Trust a device only after pairing: the sync channel and the local store are closed to unpaired devices, and there is no login, password or remote account to protect because there is nothing central to log in to. |
| PLT-09 | must | Version the stored schema and migrate forward automatically, with a documented rollback and a backup taken before migration. |
| PLT-10 | should | Expose local diagnostics — version, storage health, replication state and structured logs — readable and exportable from the app, so a failure can be investigated without a terminal. |
| PLT-11 | must | Send no telemetry and make no third-party network call by default; every outbound destination is operator-configured. |
| PLT-12 | must | Detect and state client capabilities (**BLE available, ANT+ available on this device**, background recording allowed, notifications allowed, local-network access allowed for the cluster's LAN discovery) rather than failing at the first device call. Availability is a property of the client in hand — some phones carry an ANT+ radio and some laptops need a stick — so the capability row states this device, never the fleet. |
| PLT-13 | should | Refuse a peer with an incompatible data or protocol version with a clear message instead of risking data corruption, and keep the local store usable when it does. |
| PLT-14 | must | Implement both clients against the single published style guide [`style-guide.md`](style-guide.md), which fixes the design tokens (colour roles, type scale, spacing, radii, elevation, the two densities), makes action emphasis a theme concern, reserves the notice region with severity levels and the tone-paired-with-visual rule, fixes chart and metric presentation, and permits values to animate while layout may not; primary and secondary actions never change position, and a primary style hard-coded outside the theme is a review failure. |
| PLT-15 | must | Get from a cold app start with the remembered devices present to the workout controlling the trainer in at most **three taps** on the primary path — **`Start workout` → `Choose workout` → `GO`** — where a tap is one discrete press on a control and a scroll, swipe, long-press, text entry or menu visit is not a tap. The chooser opens with the planned entry for today (WKT-20) already marked `Preselected` — the word only, never a highlight; only the row the athlete opens is highlighted (operator decision 2026-12-20) — and the last ridden workout as fallback, so choosing is one confirm; the third tap is `GO` on the pre-ride check, which shows the FTP, the control mode, the scale, the sensor check with one line per device and the cluster state as its own CLUSTER section below the devices (the state word, role and quorum chip from the Cluster screen head's shared wording with its status mark, or `no session` with its caption), and starts the workout when pressed. On the phone check (`03`) FTP, max HR and scale are **read-only**; on the laptop check (`L02`) the same three values are **adjustable** by steppers and write to the stored settings — one stored value behind both, the scale being the stored start scale the ride begins at (`n = n₀`, WKT-19) — and neither screen links into Settings or explains it. Only `GO`, the mode control and, on the laptop, the three steppers are pressable (PLT-24 withdrawn 2026-12-12; the `L02` steppers restored the same day). A missing device does not add a tap to the path — the check screen names the missing metric and `GO` still starts — but fixing it on the way costs the 3 + 1 of §8.6. The definitions and the by-hand test are §8.6, the number is NFR-31. |
| PLT-16 | must | After a workout ends and is saved, show an explicit **Quit** action on the summary screen — a labelled control reachable without a menu and without a swipe-only gesture — in the saved-summary state, appearing only once the ride has been finalised (DATA-02). Quit is absent during the workout: leaving mid-workout is the separate guarded path, which warns, names what will happen to the ride, and keeps recording until the athlete confirms. |
| PLT-17 | must | Keep athlete values — FTP and zones, the start scale, settings, modes, templates and rides — in a local store that is readable and writable **with no other device present**, surviving restart, app update, schema migration and 30 days without another device, with no connection required to open, edit or ride and no configured value held only in memory for the session. The local copy is authoritative for the values the client last wrote; the disagreement rule is in the paragraph below and the durability target is NFR-32. |
| PLT-18 | must | Reach every device through **one port** and nothing else: the port declares discovery, the per-device state machine (DEV-05), read streams, control commands and calibration as its own types; all BLE and ANT+ code lives in **adapters** behind it. No module in the UI, chart, notice, workout-execution or analysis layer may import a radio stack, a platform BLE API (`CoreBluetooth`, Android Bluetooth, BlueZ/WinRT) or an ANT+ library — a boundary violation is a build failure, not a review note (NFR-56). The laptop's BLE path is a **bridge adapter** behind the same port (a local bridge service the UI talks to), which is what lets a browser UI be a full mesh member (CLU-13): swapping the bridge for a native adapter, or adding the ANT+ adapter, changes no code above the port. |
| PLT-19 | must | Ship the product in **English**: every user-visible string, notice, error message, exported log and document is English in v1, and no screen depends on a locale-specific format for a number, date or duration. Localisation is not a v1 requirement and no string table, language switch or runtime translation layer is built; the copy is nevertheless kept in one place per client so a second language is additive (NFR-57). **A failed connect, scan or pair words its reason from the shared vocabulary's English sentence and its copy key** (amending 2026-12-28); the adapter's OS error text is technical detail for the Error report, never a message the athlete reads. |
| PLT-20 | must | Reuse an established implementation for every protocol that has one: quorum, election and fencing come from a maintained **Raft** library, replicated session state from a maintained **CRDT/state-synchronisation** library, and LAN discovery from mDNS/DNS-SD through the platform's implementation or a maintained library. No hand-written consensus, lease, log-replication, CRDT or mDNS protocol may ship: every row of §13 is either a pinned dependency with a stated licence and release, or a row that says plainly that no maintained option exists. A subsystem §13 names, implemented from scratch, is a defect and not a shortcut (NFR-60). |
| PLT-21 | must | Run a **setup screen before any operating-system permission dialog**: it states what the app is about to ask for and why it matters for a ride, then lists each permission as one row with a short purpose line and a **checkbox** — Bluetooth scan/connect, location where the platform requires it for scanning, notifications, background activity, battery-optimisation exemption — so granting them all is an explicit, motivated act rather than a chain of surprise popups. Tapping a row raises that one system dialog, a granted row ticks, a denied row says what stops working and offers the route into system settings and a retry; the athlete may continue with fewer permissions, and the app states then exactly which feature is disabled instead of failing later at the first device call (§8.11, PLT-12). The same screen collects the two athlete values a ride needs — **FTP** and **maximum heart rate** (ANA-12) — with their defaults visible and editable, so the first ride is never computed against an unknown. |
| PLT-22 | must | **Record without a screen**: an active ride keeps recording with the screen locked, the app backgrounded, the device in a pocket or the display off, and the ride never ends because the app left the foreground. Keep the screen awake while the workout screen is visible, run the platform's background execution mode for an active ride (Android foreground service with the correct type, iOS background mode with state restoration), survive a system-initiated process kill by reopening into the same ride and marking the gap (DATA-01, DEV-06), and state plainly when the OS has suspended the radio instead of showing stale values as live. A ride that stops because the phone was locked is a defect, not a limitation (NFR-62). **The same background lifetime keeps the cluster alive (2026-12-31, issue #694):** while the phone has at least one paired cluster peer, an open pairing-code window or a running cluster session, it holds its foreground service and low-importance notification, so a paired peer's change still replicates into the phone's store and a running session stays up with the app minimised or in the background; with no paired peer, no pairing window and no session there is no service and no notification; the service is `START_NOT_STICKY`, so a system kill leaves no phantom service. **The live ride notification (issue 699):** the recording foreground notification also carries the ride's live values (power, cadence, heart rate, target and remaining time) and one Pause/Continue action for the ride on this phone or a cluster ride mirrored on it; tapping it returns to the Ride screen (2026-12-31, issue #699). |
| PLT-24 | withdrawn | **Withdrawn 2026-12-12: the phone pre-ride fields are not adjustable.** FTP, max HR and scale stay read-only on `03`; the laptop check `L02` is adjustable again by three steppers that write the stored settings (PLT-15). Neither screen carries a Settings link or a hint, and no `−`/`+` control remains on `03`. Devices stay listed by category with their state and name, which the check keeps. |
| PLT-25 | must | Explain a failure without a terminal: every launch that dies, panics or returns an error leaves a report on the device, the app lists and shows those reports on its own screen and exports them — on every platform. The capture sits at the earliest user code (Android `Application` subclass: a launch breadcrumb and the default uncaught-exception handler; `MainActivity.onCreate` wrapped for a death before the first frame; a Rust panic hook and the `run()` error path in the shared shell) and writes at most ten small text reports capped at 256 KB in the app data directory's `errors/` folder — nothing uploaded, no secret, credential or ride data. The **Error reports** screen lists them newest first (kind `Launch`, `Android crash`, `Rust panic`, `Start error`, time, one-line message), shows the full report text readable and selectable, offers `Copy`, `Export`, `Export all` and a confirmed `Delete all`, states an honest empty state, and is reachable from Diagnostics (`Error reports · <count>`) and from the startup-failure state without the store; the diagnostics export carries an `errors` section with the same reports (§8.13, DSN-09). **A failed connect, scan or pair also leaves a `device-failure-<epoch>.txt` report (kind `report`) holding the device, the vocabulary reason word and the adapter's own OS text** (amending 2026-12-28) — the one place that text is kept. |
| ANA-12 | must | **Moved from CAP-05 to CAP-07 (2026-12-07).** Derive **heart-rate zones always from the athlete's maximum heart rate**, never from FTP and never from a ride: **five zones** at **50–60 / 60–70 / 70–80 / 80–90 / 90–100 % of max HR**. Max HR is an athlete value maintained exactly like FTP — entered by hand, shown with its source, edited in settings, captured on the setup screen (PLT-21), and carried by the metadata sync switch (SYNC-16). There is **no default** (2026-12-04): the value is typed in, or derived from the age with a dedicated `estimate from age` action (`220 − age`), whose result is labelled an **estimate** with its typical deviation (about ±10–12 bpm) and a hint that a measured value differs — it is stored as an estimate, not as a measurement, and a ride records which one was in force. Power zones and HR zones never share a palette meaning: a chart states which model it is showing, and a ride stores the max HR its HR zones were computed with (DATA-13). **Amended 2026-12-29 (operator finding 3, v0.1.25, issue #548):** the five bands have their **own** five-colour ramp `zone.h1` … `zone.h5` (amber → crimson, light → dark — style guide §13 "Heart-rate zones"), never the power `zone.z*` tokens; the finished ride page draws the heart-rate block with the power block's anatomy (static bar, legend, table) in that ramp. |

**Local-first values, and who wins when devices disagree.** Athlete values — FTP
and zones, settings, mode memory, templates and rides — live on every device's
complete replica and stay readable and writable with no other device present
(PLT-17, CLU-20, NFR-32). Rides are immutable once finalised (DATA-02) and are
never merged: the recording client's copy is authoritative, two copies of one
ride ID are compared by content hash, and a mismatch is a conflict for review.
Scalar values converge last-writer-wins per value on a hybrid logical clock
with a deterministic device-ID tie-break (CLU-21) — no conflict dialogue and no
replaced-value message: a newer scalar simply applies, and the screen shows
only the per-device replication state (CLU-23, 2026-12-29). Inside
a live cluster session the Main sequences the writes, and its sequence orders an
exact tie (CLU-08).

**One port, and no radio in the UI (Q7, settled 2026-12-04).** Device access is
the only place where a radio exists, and it sits behind a port (PLT-18, NFR-56):
the UI, the charts, the notice rail and the workout executor see discovery,
device state, sample streams and control commands as port types and have no
import path to BLE or ANT+ at all. Adapters are replaceable and plural — direct
BLE, a **bridge** (the laptop's path, and the reason a browser UI can be a full
mesh member), ANT+ behind DEV-03 (`could` in `Backlog`) if that row is built,
and the fault simulator behind NFR-26 — and they are
all held to the same contract, so a device stack swap is invisible above the
port. This is also why the "native shell or browser" half of Q7 no longer
decides anything in the requirements: either shell hosts the same UI over the
same port.

The visual and interaction contract — colour roles, type scale, spacing, radii,
elevation, the two densities, action emphasis, the notice region, chart series
and motion — is [`style-guide.md`](style-guide.md), made binding by PLT-14.

The layout and parity contract is specified in §8.1.

### CAP-08: Local multi-device cluster

**Release:** the cluster is **v0.5 — Local cluster**, gated by M4; the **TV client (CAP-09) is
v0.6 — TV client**, built after it, because a display-only member has nothing to render until the
cluster runs. The Google TV build alone (TV-10) is not in v0.6: it sits in `Backlog` (2026-12-12).
The cluster's 23 features travel with six prerequisites from CAP-07: PLT-03 (data
parity and trainer lease), PLT-06 (complete replica on every device), PLT-07 (pairing), PLT-08
(trust), PLT-13 (incompatible peer) and PLT-20 (Raft/CRDT/mDNS foundations).

**Definition:** run one training session across two or more devices on the same
WLAN, with a negotiated **session authority**, a shared inventory of the
peripherals the cluster can physically reach, and exactly one controller per
peripheral.

**Why it exists:** the athlete's setup is neither one screen nor one radio. The
phone is on the bars, the laptop is on the desk, the trainer is plugged into
whichever device has the dongle, and the heart-rate strap is paired to the phone.
Two open clients with no rule for who decides the workout, who holds which radio
and who may write is two writers to one trainer — which FTMS makes easy (§7.2).
The cluster therefore separates three things that are easy to conflate.

| Role | Cardinality | What it decides | Needs a radio? |
|---|---|---|---|
| **Session authority (Main)** | exactly one per session | The plan, the interval, start / pause / `Next`, the session clock | **No** — a TV on Ethernet or a wired mini-PC can lead |
| **Peripheral owner** | one per peripheral | Nothing. It holds the physical link and publishes that peripheral to the mesh | Yes, by definition |
| **Peripheral controller** | exactly one per peripheral | Writes to that peripheral: setpoints, resistance | No — it reaches the owner over the mesh (CLU-16) |

A device may hold all three (the laptop connected to the trainer, which also
leads), two, one, or none. **Mirrored** is not a fourth role: it is the absence
of session authority. Ownership and control are per peripheral, so a phone can
own the heart-rate strap and control it while the laptop leads the session and
owns the trainer.

**Priority: replication is core, the live session roles are not (revised
2026-12-04).** The operator's answer to Q1 removed the server: each device holds a
**complete replica** and paired devices converge directly (PLT-06…PLT-08). That
makes **data replication `must`** — CLU-20…CLU-23 — because without it a ride
recorded on the phone is invisible on the laptop, which is the thing the operator
asked for. The **live session roles** — Main, Mirrored, election, lease, mesh
peripheral sharing — stay **`should`** and land in v0.5: a single-device workout
with correct replication is a complete v1, and a live cluster without working
replication is not. Nothing in CAP-01…CAP-07 may depend on a peer being present at
the same moment, and none of them may depend on a server, because there is none.

| ID | Pri | Behaviour |
|---|---|---|
| CLU-01 | should | Discover other StatsBiker devices on the local WLAN through mDNS/DNS-SD and list each with its name, platform, session role, connection state (the three-bar link indicator on the cluster screen, issue 633), cluster state and pairing state, the peripherals it publishes with their link scores and who controls each, within 3 s of it advertising; the device ID is shown only when two devices share a display name (issue 638) and the link class (wired or Wi-Fi) is not shown on the cluster screen (issue 637); discovery needs neither the self-hosted server nor the internet (PLT-05, PLT-06), and a device that stops advertising leaves the list within 3 s. |
| CLU-02 | should | Admit a device only through an explicit trust step: the admitting device shows a six-digit code valid for 120 s, the joining device presents it, both sides pin each other's public key, and **ten wrong attempts per code** (2026-12-29, Q17 = a) invalidate the code; connections for that code are then blocked until a new code is shown (blocking the cluster as a whole meanwhile is fine; the block is per code). Every pairing attempt ends in a defined outcome, never in a silent failure: `wrong code` with the remaining attempts, `expired`, `cancelled`, `refused` with one of the refusal words (`not in the trust list`, `protocol version`, `data version`, `code expired`, `code cancelled`), or `failed` with one defined failure reason (`host not found`, `invalid code`, `unreachable`, `no answer`, `bad reply`, `refused`, `link dropped`) — a cause that fits none of them answers `unknown` and the error dialog states that explicitly; the raw diagnostic detail never enters the contract. One code entry on either device pairs both devices from the same verified exchange: both sides write the trust row from that one outcome, the admitting device keeps its row only after the joining device acknowledged the confirmation and rolls it back when the acknowledgement never arrives, and the joining device keeps its row only after the admitting device accepted it — a failure between the two writes leaves neither device paired. The list of paired devices is symmetric and survives an app restart. Paired devices rejoin without a code; an unpaired device is refused with the reason, is never admitted into a running session, and a device removed from the trust list cannot rejoin without a new code, the removal taking effect on every member within 2 s. A refusal never removes an existing pairing: the paired row keeps its state and its certificate pin, and the refusal is carried beside it as its own entry; a failed dial to an unreachable device is no refusal. Every device in the cluster list — paired, refused-only or nearby — can be unpaired (forgotten) and a forgotten peer is gone from the list. The mechanism is the same shape as the server pairing in PLT-07, applied device-to-device. |
| CLU-03 | should | Maintain one replicated membership table that states, for every member, its session role (`Main`, `Mirrored`, `joining`, `lost`) and whether it has reported inside the heartbeat window (`current`, `silent`, `lost`), and, for every peripheral in the inventory, its owner and (while one is held) its active write permit, converging it on every member within 1 s of a change. Session role, ownership and the active permit are separate columns and are never inferred from one another; the table is the sole authority on who may write (CLU-07); and a device may be Main while owning nothing (CLU-04). |
| CLU-04 | should | Score every **peripheral's link**, not the device: a 1–3 value computed by its owner every 2 s from that link's transport (cable where the peripheral supports it), RSSI, control round-trip p50/p95 over 10 s, packet loss and reconnects in the last 5 min — 3 = cable, or wireless at RSSI ≥ −60 dBm, RTT p95 ≤ 30 ms, loss ≤ 0.5% and no reconnect; 2 = RSSI ≥ −75 dBm, RTT p95 ≤ 80 ms, loss ≤ 2% and at most one reconnect; 1 = anything worse (§8.7.1). Rank Main by an **internal election weight** built from that device's own reach (wired 6, good wireless 4, usable 2, marginal 1) plus the highest peripheral link score it owns (0–3): highest weight wins, ties go to the most peripherals published, then the lower peripheral round-trip, then the smaller device ID. The weight is never shown to the athlete. **Reach measurement (amended 2026-12-31, issue 698):** a device's own reach is measured by a link-level echo probe — one `LinkProbe` frame per linked peer every 250 ms on the link loop (answered by the peer's link loop, never through the session lane or its outbox), 10 s window, nearest-rank p95 of the answered round trips, loss = unanswered/total, recomputed every 2 s; the reach rows of §8.7.1 stay unchanged. |
| CLU-05 | should | Treat a device whose own link to the mesh is marginal — reach 1, or not yet measured — as **ineligible for Main but not excluded from the mesh**: it stays Mirrored, may own and publish peripherals, keeps recording and contributing samples, and is skipped by the election while its reach is marginal. A peripheral whose link scores 1 is still owned and controlled normally, because a marginal link is still a link (Q23). With no eligible candidate the session continues locally on every device, the last authority keeps the clock and the recording but makes no peripheral write, and a warning notice states `no eligible Main` until a member's reach returns to 2, at which point the election runs without waiting for the cooldown. **Held reach (amended 2026-12-31, issue 698):** eligibility reads the **held** reach — a band below the held reach lands only after two consecutive 2 s recomputes below it, a band at or above it on the first recompute, and the first measurement of an unmeasured device always lands. |
| CLU-06 | should | Require a quorum before any peripheral write, any write permit, any election result and any role change, with exactly one active permit per peripheral at a time (§8.7.2). **Write authority is an on-demand permit (2026-12-29):** nobody holds write authority while nothing is written; the device that owns a peripheral requests a short **permit** for that peripheral from the cluster when it has something to write, the quorum grants it at the next fence, the owner writes while it is valid and releases it when it stops; validity is short and renewed only while values change; without quorum there is no permit and no write — the session records only. From **N = 3** the quorum is a majority, `floor(N/2)+1` (3 → 2, 4 → 3). At **N = 2** the quorum is the pair **Main + Mirror**, and only the Main participates in it: the Main writes while it is alive, and a Mirror that sleeps, backgrounds, loses Wi-Fi or leaves never takes quorum away from it, so a two-device session keeps trainer control when one device naps. A Mirror is never a permit holder at N = 2 and cannot be granted a permit without a quorum that includes the Main, so the pair cannot produce a second writer; if the Main itself is lost at N = 2 nothing can be granted until it returns or a third device joins, and the session records without control meanwhile. Elections and permit grants take a monotonic **fencing token** from the same quorum, so two candidate Mains cannot both be granted: only the higher fence may act. On quorum loss every permit lapses and every owner stops writing within 200 ms, the session and its recording continue locally on each device, the Main keeps the session identity but is marked `no quorum`, and a warning notice states that the trainer is no longer controlled; when quorum returns, the next requested permit is granted and the notice resolves without a click. Quorum, election and fencing are provided by the maintained Raft implementation named in §13 (PLT-20), not by a protocol written for this product; the behaviour above is what that implementation must deliver. |
| CLU-07 | should | Grant writes **per peripheral** as an **on-demand permit** carrying the peripheral ID, the owning device's ID and a monotonically increasing fence token, valid for a short TTL **3 s** and renewed only while values change; the owner requests it when it has something to write and releases it when it stops — nobody holds write authority while nothing is written. The owner is the default and only writer; when a command comes from another member, it is routed to the owner, written by the owner and acknowledged back (§8.7.3), and on the sending device the control waits for that acknowledgement before it is shown as applied (PLT-03). A failed renewal or an expired permit stops writes; a second claimant is refused unless it presents a higher fence; two devices that both believe they hold the permit for one peripheral stop writing within 200 ms, the quorum-issued higher fence wins, and the loser becomes a reader. |
| CLU-08 | should | Replicate settings, athlete values, the adjusted workout plan, interval boundaries, live metrics, session state and the **peripheral inventory with its owner and (while held) its active permit per peripheral**, with live metrics at 1 Hz. **Two shapes of change (2026-12-29):** everything one-shot — stopping, `Next`, interval end, ride end, pause/resume — is an **event** of one shape: a semantic action name (`skip interval`, `Next`, `stop`, `end ride`, `pause`, `resume` — never a UI button id), a unique id and a `requested at` timestamp in the shared state; the Main orders it, applies it, advances the state and marks it applied so a re-sync never applies twice, and the resulting state lands in the shared state. Each request is its own event and is applied exactly once; two devices requesting the same action are two requests. Watts, mode, scale and gear are plain **desired values**, applied by the device that owns the peripheral under a valid permit — no proposal path and no Main-as-post-office for values. A value conflict keeps the PLT-17 rule of last writer wins per key on `updated_at` with the Main's sequence ordering an exact tie, and one cluster session keeps one ride ID on every member. **Drop rule (Q19/Q20, 2026-12-29):** a non-Main drops values it no longer receives from the Main, and the Main drops values it received from the secondary device; the overview states `reconnecting cluster`; device info including Watt and gear changes resyncs via the CRDT document; `Skip` is not disabled while the cluster is reconnecting. The replicated state is carried by the maintained CRDT/state-synchronisation implementation named in §13 (PLT-20), not by a hand-written operation log or snapshot protocol. **Ride mirroring (issue 695):** the member that starts a ride is its host and publishes the ride id, the adjusted plan (the `PlanDto` JSON), the desired values, the 1 Hz host-resolved position words (`phase`, `host`, elapsed/remaining, interval/repeat index, target, mode, FTP/scale, gear, free ride) and the 1 Hz metric samples into the document; the Main's applied marks carry `phase`, `last_action` and `applied_events`; the host executes every applied event and every changed desired value exactly once. Every member reads the document as `ClusterSessionDto.ride`. |
| CLU-09 | should | Hand a late joiner one atomic snapshot before it renders anything live — session identity and state, the adjusted plan, the current interval and repeat index, elapsed and remaining, the membership table, the peripheral inventory with owner and controller, and the last 120 s of metrics at 1 Hz — showing `joining` until the snapshot is applied, then consuming increments from the snapshot's sequence number, and never rendering a partially applied session (§8.7.4). The snapshot's ride read is `session.ride` (null until applied, then the plan, position, desired values and the 120 s of 1 Hz metrics with `seq`). |
| CLU-10 | should | Mirror every session action on every member within 1 s: start, pause, resume, `Next`, target change and finish begun on any device appear on all others with the same numbers, including the same displayed values when the source is proxied through another device. **Every member shows the same workout screen with every control (Q18 = c, 2026-12-29):** pause, `Next`, scaling, stop, ride end; a control pressed on a non-Main is forwarded to the Main and is shown as applied only after the Main's acknowledgement — the control shows a spinning animation while pending (no optimistic apply); if it is still unacknowledged after a short timeout (≈ 5 s) the spinner stops, one quiet notice says the action was not applied, and the screen stays as it was. **No read-only mirror and no `Take over` (Q16 = c, Q65 = a, 2026-12-29):** the cluster elects, heals and grants a handover itself and the user does not notice. Each member keeps a local shadow log of the replicated stream so a failover loses nothing it saw, a cluster ride finalises once under one ride ID from the Main's log, and a shadow log that disagrees is a conflict for review, not a merge (PLT-17, DATA-02). **Ride mirroring (issue 695):** a ride starts on any member (the starting shell is its host); every member switches to the workout screen automatically and renders the same workout from `session.ride`; the host executes pressed controls; a mirrored member forwards its existing ride commands as session events/desired values without writing its own trainer; finish returns mirrored members to Home. **Mirrored notification (issue 699):** on a phone member the mirrored session is also carried by an ongoing notification with the same displayed values and the same Pause/Continue action under the same Main-acknowledgement rule (pending, then a quiet `Not applied` after 5 s), posted without a foreground service (2026-12-31, issue #699). |
| CLU-11 | should | Treat leadership as continuous, not a one-time decision: heartbeat the Main every 500 ms, declare it lost after three missed beats (≈1.5 s), and re-elect also when its reach degrades, a peripheral it owns loses a link-score step, a controller's link breaks, or a challenger's weight beats it by the margin after the cooldown (§8.7.1). Any member may call the election; the quorum grants one new session fence; the new Main continues the **same plan at the same elapsed position and under the same ride ID** — a mid-interval handover never restarts the workout — and the demoted device becomes Mirrored within 200 ms and may not call another election for 30 s. **Owner-loss fallback and no preemption (Q22 = b, Q16 = c, 2026-12-29):** when the only owner of a peripheral leaves, authority falls to the best remaining member that owns a peripheral (a second election with ownership as criterion 1); authority gained that way is kept while that member is healthy, the weight election decides at session start and on failure, and a returning owner does not preempt. The cluster elects and heals itself with no user action. The election and its heartbeat are the maintained Raft implementation's (§13, PLT-20), not a custom leader-election protocol. |
| CLU-12 | should | Announce role change, a peripheral link-score step change, quorum loss and restoration, controller change, a peripheral lost, a peripheral conflict, `no eligible Main` and a pending pairing request in the existing reserved notice rail (§9.6, style guide §9) at `info` or `warning` severity, with no action slots, and never as a dialog, toast, sheet or layout change: the value row and chart plot area keep their bounding boxes (NFR-27), the status strip (style guide §9) and the role badge update immediately, and a cluster notice queues behind an open ERG setpoint notice instead of replacing it; and the band is never empty while a session runs: with no notice open it shows a one-line resting status from `clusterStatus` (issue 697). An `error` status outranks an open notice in the band; the notice stays queued and returns when the status leaves `error` (issue 763). |
| CLU-13 | should | Join as a display-only member with no BLE and no trainer connection (a Google TV, a wall tablet): it renders the workout layout at 10-foot density, counts toward quorum, owns nothing and holds no permit, and is elected Main like any other member when its weight wins (CLU-04). A display-only member renders `session.ride` like any member. |
| CLU-14 | withdrawn | **Withdrawn 2026-12-12: session across networks — never a topic.** There is no relay and no server (Q1), so the case does not exist in this product; the ID is kept and not reused. |
| CLU-15 | should | Publish every peripheral a device currently holds a live link to — trainer, heart-rate strap, power meter, cadence — into the mesh inventory with the peripheral ID, protocol, owner device ID, capabilities (control or read-only) and its **peripheral link score 1–3** with the measurements behind it, refreshed at least every 1 s. A peripheral exists in the inventory only while some member physically holds it, and a disconnected peripheral leaves the inventory rather than lingering as a stale row (CLU-18). With no trainer in the inventory at Start the session is record-only — clock and recording run, no setpoint is written, the notice names the missing trainer — and a trainer that appears later is published and controlled mid-ride without restarting the ride (DEV-05). |
| CLU-16 | should | Let any member use a peripheral it does not own: readings stream from the owner to every consumer with the owner's receipt timestamp and a `via <device>` label, and commands from the controller are routed to the owner, written by the owner and acknowledged back to the controller. A consumer that loses the owner marks that stream stale within 2 s (LIVE-06) instead of showing the last value as live, and the ride records which device each stream was proxied through. |
| CLU-17 | should | Handle two devices claiming the same physical peripheral — both connected to the trainer, or a strap paired twice — by treating control permission as the arbiter (§7.2): on a competing connection or a control-permission loss, both claimants stop writing within 200 ms, the lease's higher fence wins, the loser disconnects its control link and becomes a reader, the inventory settles on one owner and one controller, and the conflict is written to the ride's connection log (DEV-10). The permit is requested on demand (CLU-06, CLU-07); the higher permit fence wins. |
| CLU-18 | should | When an owner leaves — cleanly, by crash or by losing the link — its peripherals leave the inventory with it; any other member that can reach the same physical peripheral may claim ownership and re-publish it within 10 s, a write permit is granted on demand and the session continues. A peripheral no member can reach is shown as `lost`, the metrics it carried go stale (LIVE-06), recording continues, and the notice names the peripheral. |
| CLU-19 | should | Show mesh presence and per-peripheral state before the workout starts — which devices are in the mesh and which one is Main, and for each peripheral its **link score 1–3 as three bars**, who owns it and who controls it — in the reserved status region (§9.6, style guide §9), and keep it visible during the workout as a status strip that yields to a notice without moving anything. The peripheral scores and the trainer's controller are visible before Start, not discovered mid-interval, and no device-level rating word, score or ranking is shown anywhere; the cluster screen may show each device's own link as three bars on the same 1–3 scale, without a word and without a number — also on a cluster member row (amended 2026-12-30, operator finding 2; member-row bars added by issue 668). |
| CLU-20 | must | Keep a **complete replica on every device** — rides, settings, athlete values, templates and planned workouts — so any device can be used alone with the others switched off, and no device is the master of the store. There is no server anywhere in the product (PLT-06). **Replicated set extended (2026-12-29):** the complete replica also carries the destination link state (which paired device holds the destination's key, with its name), the sync configuration (the four SYNC-16 switches, the SYNC-15 direction, the field mapping and the athlete-value proposal), the per-ride upload state with its remote ID (SYNC-07), and `source_priority`, `trainer_gear_watts` and `settings.retention_policy` as ordinary last-writer-wins settings; `remembered_devices`, `last_ridden` and `library_seed` describe this device and stay local. The credential itself is never part of the replica (SYNC-09). |
| CLU-21 | must | **Converge when peers return, pending changes included**: rides are append-only and never merged, a scalar value (FTP, zones, a setting) resolves **last-writer-wins** on a hybrid logical clock with a deterministic device-ID tie-break, and a deletion propagates as a tombstone so a deleted ride cannot return. Two devices that changed the same value while apart therefore produce **no conflict dialogue** — the newer change wins and **simply applies**: the replaced-value statement (`FTP 292 W replaced 285 W from Pixel 8`) is dropped by operator decision of 2026-12-29 — a scalar update is applied without a message to the athlete. **Store replication is this delta exchange on an HLC/LWW clock; no CRDT library carries the store (Q58 = a, 2026-12-29)** — `loro` carries the session state only (CLU-08). **Tombstones and retention (Q60, 2026-12-29):** a tombstone is pruned under `settings.retention_policy` — `keepForever` never prunes, `months12` / `months6` prune tombstones older than the window; a peer offline beyond the window could therefore reintroduce an older deleted ride, and `keepForever` (the default) keeps the strict guarantee that a deleted ride never returns. **Link ownership and converged upload state (2026-12-29):** the replicated set includes the destination link record — an HLC-stamped last-writer-wins record naming the owning device — the sync-configuration scalars and the per-ride upload state with its remote ID (SYNC-07). A newer ownership record replaces the older one even when it was written while the previous owner was offline; the displaced device deletes its key before its next request (SYNC-09). **Replication while the phone is minimised (2026-12-31, issue #694):** on the Android phone the store replication and the session keep running while the app is minimised or in the background (not force-stopped) while a paired peer exists, a pairing window is open or a session runs: a change made on a paired laptop is in the phone's store within 10 s of the laptop writing it and a running session stays up, with the same replication semantics as in the foreground. |
| CLU-22 | must | Replicate **only between paired devices** (PLT-07): a peer that did not complete pairing is refused before a single record moves, unpairing stops replication immediately, and an unpaired device keeps the copy it already has — removing trust is not a remote wipe. |
| CLU-23 | should | Show replication state without blocking a ride: one big cluster status at the top of the Cluster screen — a single settled word (`No session yet`, `Joining`, `Reconnecting cluster`, `No quorum`, `Synced`, `Syncing`, `Degraded`, `Error`) read from the core's `clusterStatus` and held by its settle latch (NFR-53), never a raw 1 Hz sample (the lowercase contract words remain in `data-status` and the Diagnostics cluster log; `error` states its meaning in the reserved band also while a notice is open, issue 763) — and no per-device state word on the Cluster screen (the three link bars carry connected or not); the last successful convergence per paired device, the number of changes still to send and the per-peer replication state stay available in the Diagnostics cluster log (issue 639). (The replaced-value notice was dropped on 2026-12-29: a scalar update simply applies, CLU-21. Amended 2026-12-30, issue 668: one cluster status at the top, per-device sync state only in the Diagnostics cluster log.) |

**What the cluster is not.** It is not a second system of record: every device
keeps its own complete local store (PLT-17, CLU-20) and convergence happens
directly between paired devices (CLU-21) — **there is no server to converge
anything**, which is the 2026-12-04 answer to Q1. On top of that replication the
cluster adds a local session transport with one authority and one controller per
peripheral.
The operator's requirement is met literally — both devices open at once over the
local WLAN, settings synchronised, a workout mirrored, peripherals shared rather
than duplicated, one controller per peripheral, the session authority negotiated
among all local devices with the best connection deciding, three devices
including a TV, and quorum negotiated rather than assumed.

The peripheral link score, the election weight, the quorum table, the
per-peripheral lease and the late-join
snapshot are specified in §8.7.

### CAP-09: TV client

**Release:** **v0.6 — TV client**, built after the cluster (v0.5); nothing in v1 depends on the TV.
One row is not in the release: TV-10, the store-installable Google TV build, is `could` and sits in
`Backlog` since 2026-12-12 — the nine client behaviours (TV-01…TV-09) and the two TV frames (TV-11) keep
v0.6, ten of the eleven rows.
PLT-23 moved here from CAP-07 on 2026-12-07 and became **TV-10**, because the build belongs to the
TV client; CLU-13 keeps the generic display-only membership rule that the TV instantiates.

**Definition:** a read-only member of a local session: it connects to the session another device is
running, renders it, and is managed from that device. It owns no protocol logic of its own and no
local state.

**Why it exists:** the operator wants the workout on the TV across the room with no computer on the
sofa. Open the app, press `Connect`, and the TV shows `Start workout`; once the session starts, the
laptop's ride screen — power number, ride graph, metric strip and progress band — appears at TV
scale **without buttons**. The TV has no keyboard, no trainer and no reason to write: removing it is
done from a laptop or phone, never on the TV itself.

| ID | Pri | Behaviour |
|---|---|---|
| TV-01 | should | Open the app on the TV and tap one `Connect`; the app finds the session advertised on the local network and joins it with no account and no keyboard beyond an optional six-digit code. Acceptance: from a cold start the TV reaches the session in one action, the code is asked for only when the session requires admission, and no other field is requested. |
| TV-02 | should | Before a session is joined the TV carries `Start workout` as its only prompt, the name of the session found on the network, and one line stating what will be shown. Acceptance: the idle screen names the session and the layout it will render, offers no other action, and updates the session name when the advertised session changes. |
| TV-03 | should | Render the live workout as the laptop ride screen at TV scale — the dominant power number with its target and zone, the two-axis ride graph (watts left, heart rate right, target line, plan fill in the zone colour of each block, power and heart-rate traces, legend naming power, target and heart rate), a four-cell metric strip carrying heart rate, cadence, time left in the interval and elapsed time, a seven-segment progress band filled in order and tinted with the zone colour of the block each segment covers, and a source line naming the power source and heart-rate strap — driven entirely by the mirrored session (`L03` enlarged for the room). Acceptance: every element is on screen and readable from 3 m without scrolling, the values match the session within 1 s, the graph carries exactly two y-axes with labelled ticks and a legend, and the screen contains no control of any kind — no buttons, no gestures, no hover states, no settings. |
| TV-04 | should | The TV never writes: no settings, no permission prompts, no local preferences, no destructive actions on the TV surface. Acceptance: every settings and destructive control that exists on phone or laptop is absent on the TV, and a complete workout leaves nothing user-changeable on the device. |
| TV-05 | should | Join the session as a display-only member without BLE and without a trainer, consuming the mirrored session state — the TV-side face of CLU-13. Acceptance: the TV appears in the membership table as display-only, owns no peripheral and holds no lease, and renders a session action within 1 s of it happening elsewhere. |
| TV-06 | should | Show the connection state — connected, session paused, main device gone — in the TV's status area without dialogs. Acceptance: each of the three states is visible within 1 s of the change, the workout stays on screen while the state changes, and the state clears when the session recovers. |
| TV-07 | should | When the TV is removed from the mesh device list on a laptop or phone, the TV ends the session immediately, shows `Session ended` and returns to idle; the TV never offers a way to remove itself. Acceptance: removal on another device clears the TV within 2 s, no self-removal control exists anywhere in the TV UI, and the idle screen returns without a restart. |
| TV-08 | should | After the Main goes `silent` or restarts the TV rejoins the same session without anyone touching it. Acceptance: a 30 s silence and a Main restart both end with the same session rendering again, with no input on the TV and no second session created. |
| TV-09 | should | The TV stores nothing about rides — only the last session identifier, and only to rejoin a session. Acceptance: after a completed ride the TV's storage holds the last session identifier and no ride data, metrics or settings, and clearing that identifier makes the next start behave like a first run. |
| TV-10 | could | Ship the **Google TV** build (priority 4, NFR-18) that runs the workout layout at 10-foot density with remote-control navigation, owns no peripherals and joins as a display-only member (CLU-13) — **moved from CAP-07 (PLT-23) on 2026-12-07: the build belongs to the TV client.** **Backlog (2026-12-12):** the TV client is not needed in v1 — the build left `v0.6 — TV client` for OpenProject's `Backlog` version and dropped from `should` to `could`; the design (TV-11) is kept and there is no v1 commitment. The six-target cost — store rules, navigation, focus handling — is real, and nothing in v1 depends on the TV being present. Acceptance: a store-installable Google TV build renders the workout layout at ten feet, the remote reaches the single `Connect` and nothing else, and the TV owns no peripheral. |
| TV-11 | should | Produce two 1920×1080 frames in the Penpot file before any TV screen is built: an idle/connect screen with exactly one focusable action and a live workout screen with no controls at all, designed for a 1920×1080 screen viewed from three metres. The live frame includes the ride graph — two y-axes, watts left and heart rate right, labelled ticks, a target line, a zone-tinted plan fill, both traces and a legend — beside the dominant power number, the four-cell metric strip, the seven-segment progress band and the source line. Both frames use the existing tokens — canvas `#0E1116`, text `#F2F5F9`/`#A7B1C0`, brand `#5B8CFF` only as the single focus indicator, zone colours Z1–Z7 for the graph fill and the progress band — and the existing type scale. Acceptance: both frames exist at 1920×1080 and are drawn for three metres, the live screen contains zero interactive elements, the idle screen contains exactly one, the graph carries two axes with labelled ticks, a target line, zone fill and a legend, the progress band uses zone colours with no white overlay, and every text element stays inside its frame. |

**Read-only by construction.** The TV is the concrete client of CLU-13: it consumes the mirrored
session state, owns nothing and holds no lease. Its only writes are the join and the reconnect, and
both are driven by the session, not by the viewer. TV-11 is the gate on TV-10: the idle screen is
designed with exactly one focusable action and the live screen with none, so the build has nothing
to add and nothing to remove.

### Design features (2026-12-07)

Design work is tracked as work in its own right, not left implicit in a frame file. A surface whose
design is missing or partial in [`penpot/coverage-matrix.md`](penpot/coverage-matrix.md) has a
**design feature** (`DSN-xx`) under the capability that owns the surface — not under the capability
slice that happens to need one screen. The feature carries the design scope, the open questions the
design must settle and an observable acceptance test, in the same shape as any other feature.

**Rule.** A design feature is type Feature, status `New`, priority High when its surface sits on the
v0.1 or v0.2 critical path and Normal otherwise. Its version is the version of the implementation
features it unblocks; where the surface spans releases the design is versioned in the earlier one
and says so in its description. A `blocks` relation from the design feature to every implementation
feature it unblocks makes the gate explicit in the work-package graph: implementation cannot be
scheduled ahead of the design it depends on.

**Approval gate.** The operator approves every design before implementation starts. A design feature
moves from `New` to `Specified` only on his sign-off; until then no implementation story on that
surface starts. The rule is repeated in the feature description and in
[`roadmap.md`](roadmap.md#design-gates).

| Design | Capability | Version | Gates |
|---|---|---|---|
| DSN-01 | CAP-01 | v0.1 — Ride | 7 features: DEV-01, DEV-02, DEV-03, DEV-04, DEV-05, DEV-11, DEV-13 |
| DSN-02 | CAP-02 | v0.1 — Ride | 4 features: DEV-06, DEV-07, LIVE-06, PLT-22 |
| DSN-03 | CAP-02 | v0.1 — Ride | 6 features: NTC-01, NTC-02, NTC-03, NTC-04, ERG-01, ERG-02 |
| DSN-04 | CAP-03 | v0.1 — Ride | 6 features: WKT-04, WKT-06, WKT-07, WKT-09, WKT-10, WKT-20 |
| DSN-05 | CAP-03 | v0.1 — Ride | 5 features: WKT-23, PLT-16, DATA-13, DATA-14, ANA-10 |
| DSN-06 | CAP-04 | v0.2 — History & Export | 3 features: DATA-03, DATA-05, DATA-07 |
| DSN-07 | CAP-06 | v0.4 — Connect | 7 features: SYNC-02, SYNC-04, SYNC-05, SYNC-06, SYNC-07, SYNC-08, SYNC-09 |
| DSN-08 | CAP-07 | v0.1 — Ride | 6 features: PLT-17, ANA-12, PLT-09, PLT-11, WKT-16, DATA-09 |
| DSN-09 | CAP-07 | v0.1 — Ride | 5 features: PLT-10, DEV-10, ERG-04, PLT-12, PLT-25 |
| DSN-10 | CAP-08 | v0.5 — Local cluster | 8 features: CLU-03, CLU-06, CLU-07, CLU-10, CLU-11, CLU-12, CLU-18, CLU-23 |

Ten design features, one story each and 58 `blocks` relations were added on 2026-12-07. No TV design
feature is created here: TV-11 owns that surface.

The surface each design feature covers, the questions the design must settle and the test that
accepts it follow as one block per feature.

#### DSN-01 · Design: device pairing and roles

**What must be designed.** The device surfaces that decide what a peripheral is and which one controls the ride: the phone Pair device screen (`10`) with its scanning, empty, in-progress and failed states; the laptop Devices table (`L08`) with CATEGORY / DEVICE / CONNECTION / SIGNAL / PRIORITY; and the same pairing-and-assignment step on both clients. States to draw: discovery over BLE and over ANT+; one peripheral reachable over two transports shown as one entry with its transport choice; a trainer that advertises FTMS without Control Point, labelled read-only with ERG and resistance disabled and the reason shown; missing characteristics reported before the ride; role assignment for control, power, cadence, heart rate and speed; second power and the designated fallback trainer and fallback power rows; a vendor-specific trainer (Wahoo CPS, Tacx, Elite) behind the same port; remembered devices and last successful roles at ride start; and the pre-ride readiness strip that names which power source the ERG loop regulates on.

**What the design must decide.** Whether roles are assigned on the pairing list tile or in the devices table, and how a peripheral reachable over two transports is shown once without hiding the transport choice; whether a read-only trainer is a warning on the list tile or a state of the row; whether fallback devices are configured in advance or only appear after a failure; and the visible difference between 'not selected', 'degraded' and 'lost' before Start.

**Acceptance.** A tester can pair a trainer and three sensors on both clients, see each device's transport and control capability, change the control role and the fallback without starting a ride, and explain from the screen alone why ERG is disabled on a trainer without Control Point.

**Version.** This surface spans v0.1 — Ride and v0.3 — Every trainer (DEV-13 is v0.3; DEV-03 is `could` in `Backlog` and commits to no release); it is versioned in the earlier release, v0.1 — Ride.

Approval: operator sign-off required before implementation. Status moves New to Specified only after approval.

#### DSN-02 · Design: live ride states (stale, gap, reconnect)

**What must be designed.** The ride screens' non-happy states on phone `04` and `07` and laptop `L03` and `L05`: per-source freshness on every stat and device chip; a stale value that is visibly old within 2 s of a dropout, with no dialog; a sample-gap marker in the live graph and in the stats, drawn without any text (decision 2026-12-13); a reconnecting state with attempt count and backoff; a 'target re-applied' confirmation after reconnect; a lost or degraded device that keeps the ride recording; and the locked-screen / suspended-radio state PLT-22 promises.

**What the design must decide.** How a stale source looks without a dialog (dimmed value, age label, strike-through), whether the ride continues on the last value or blanks the number, where the reconnect state lives on screens whose chrome is already full, and how a gap differs visually from a stale value so a 40-second-old number is never read as live (**decided 2026-12-13**: the gap is a bare marker — chip plus one amber dot on the phone stats, a hole with two amber edges and a dot in the laptop graph — while a stale source keeps the age of its last sample, LIVE-06).

**Acceptance.** With a sensor killed mid-ride, a tester sees within 2 s which source is stale and how old its last sample is; when it returns the screen shows reconnection and that the target was re-applied, with no dialog and no interruption to recording; a locked screen or suspended radio is visible on return.

**Version.** This surface spans v0.1 — Ride and v0.4 — Connect (PLT-22 is v0.4); it is versioned in the earlier release, v0.1 — Ride.

Approval: operator sign-off required before implementation. Status moves New to Specified only after approval.

#### DSN-03 · Design: notices across both clients

**What must be designed.** The notice surface on both clients: the phone gauge icon and its dialog (`04`, `11`) and the laptop reserved rail (`L09`), drawn as a 48 px band at the top of the graph (984 × 48, notice row 740 × 44) — the chip-plus-toast it used to be contradicted NTC-02 and is gone. Draw severity, cause, phase (warm-up or after the first interval), the action slots the control mode offers (two fixed slots Pause then Sim in ERG; Pause alone in SIM — NTC-04, design record 2026-12-29), the no-action state while the fault is recoverable, automatic acknowledgement within 2 s of restoration, the warm-up tone paired with the visual, and what the rail does when more than one notice is open.

**What the design must decide.** What the laptop rail is — a reserved column or a strip above the ride bar — and how it coexists with the graph and the interval queue without shrinking them on every notice (**decided 2026-12-13**: a reserved band at the top of the graph column, not a column beside the ride); whether multiple notices stack, queue or replace; how the phone icon shows severity and count; and how a recoverable fault states 'no action' without looking like a dead dialog.

**Acceptance.** An ERG target that is not taken produces one notice on each client with the same severity, phase and actions; a recoverable fault offers no action and resolves itself within 2 s of the connection restoring, leaving a trace; the laptop notice never covers the ride controls.

Approval: operator sign-off required before implementation. Status moves New to Specified only after approval.

#### DSN-04 · Design: workout detail and pre-start estimates

**What must be designed.** The template detail screen behind a library row and a planned entry (phone `02` and `01`, laptop `L01`, with `03` and `L02` as the pre-start check): a full-size profile with segment boundaries, targets and repeat-group brackets; the repeat count as the **only** input; and the derived, read-only duration — `repeats × (work + rest)` for an interval plan, the whole file's length for a free ride — set beside the repeat control in one row (repeats left, duration right) with no caption (the `from the repeat count` wording was removed 2026-12-20), and the estimate block with the total work (kJ), both recomputed after every repeat change and labelled as estimates (WKT-09). There is no load figure (2026-12-16). There is no duration control, no duration bound and therefore no capped-duration state; `DSN-04 · Detail — duration capped` is obsolete and is removed from this design.

**What the design must decide.** Whether the detail is a separate screen or an expanded row, how the profile and the estimate share one column on the phone, how a repeat change is expressed in whole blocks without a free-text field, how the repeat stepper and the derived duration share the phone column at 390 px (the stepper is 190 px wide), how the estimate labels itself before any ride exists, and how the path from the planned list reaches Start in one tap (WKT-20).

**Acceptance.** From the library or today's planned entry a tester opens a session, sees its full profile, changes the repeat count with the −/+ control, sees the derived duration and kJ update within 100 ms with no duration input anywhere on the screen, and starts it; the detail and the pre-start screen never disagree about the plan.

Approval: operator sign-off required before implementation. Status moves New to Specified only after approval.

#### DSN-05 · Design: post-ride summary and ride detail

**What must be designed.** The post-ride surfaces: phone `05`, laptop `L04`, and the laptop ride detail `L11`. Add the per-block interval table (block, duration, target W, avg W, avg cadence, avg HR); the devices line on the phone; the zone table on the phone; the stored-stream provenance line; the export and share entry; and `Quit` on the laptop. Keep the six headline stats and the 'of which SS' line.

**Removed from the user view 2026-12-29 (operator finding 4, v0.1.25).** The athlete-value snapshot line (`Snapshot in this ride · FTP 275 W · scale 100 % (n = 0, d = 0) · effective 275 W · HR max 193 (estimated) · zones … · plan fnv1a64:… · 3822 samples`) and its ANA-10 rule sentence (`Zones and normalised power are computed from this snapshot, not from today's FTP — a later FTP change cannot rewrite a finished ride.`) are no longer drawn on any ride surface — the operator: *"should be removed because it is not needed for the user"*. The values stay in the ride record (DATA-13) and zones and normalised power are still computed from them (ANA-10); only the displayed line and sentence go. The merged-ride sources line and the heart-rate zone block stay.

**Changed 2026-12-29 (operator finding 3, v0.1.25, issue #548).** The heart-rate zone block is its own section directly after the power `zones` block and renders the **same anatomy** as the power-zone block — overline, static stacked bar over the band words `h1` … `h5`, legend key, 44 px `ZoneRow` band variant (phone) / the four-column `BAND / BPM / TIME / SHARE` wide table (laptop) — on the heart-rate ramp `zone.h1` … `zone.h5` (style guide §13 "Heart-rate zones"), never the power colours. The neutral five-row text list (Q35 = b's "neutral chips" wording) is gone. Page order: stats → ride graph → power curve → zones → heart-rate zones → ride details → devices & sync → laps (wide main column: graph → power curve → zones → heart-rate zones → details → laps). `HR max not set` stays for a stored ride without bands; a live summary with an empty `hrZoneTimes` attaches no block.

**Moved 2026-12-29 (operator finding 6, v0.1.25).** The per-block interval ("laps") table is the last block of the phone `05` ride page — below the graph, the ride details, the devices line and the sync rows — in both the live and the stored ride (the operator: *"Please move the laps at the bottom of the page"*). Its six columns (Block, duration, target W, average W, average cadence, average HR), its label and the free-ride rule (no interval block when the ride has no intervals) are unchanged; the laptop `L04` content column already ended with the interval table and keeps that order.

**What the design must decide.** How the phone summary fits a seven-zone table and a block table without hiding the graph; whether the interval table is a sheet, a scroll section or the detail screen; whether the phone gets the full zone table or a compact share bar; and where export lives so it is reachable from both the summary and history without duplicating the action.

**Acceptance.** After a structured ride, a tester can identify the block where power faded, see the zone distribution and the device and sync line on both clients, export FIT, TCX or CSV, and reach Quit on the laptop.

**Version.** This surface spans v0.1 — Ride and v0.2 — History & Export (ANA-10 is v0.2); it is versioned in the earlier release, v0.1 — Ride.

Approval: operator sign-off required before implementation. Status moves New to Specified only after approval.

#### DSN-06 · Design: history list and ride actions

**What must be designed.** History on phone `13` and laptop `L12`: filter by date range and template, sort, a workout column, per-row sync state, and a row action that reopens a ride; export FIT, TCX or CSV is reached from the ride detail only (`DATA-05`); duplicate rides merge without discarding either raw log and the merged row states the already-merged state (`DATA-07`; the duplicate dialog is deferred, Q36 = b); a ride is deleted under the retention policy after an explicit confirmation. **Multi-select (issue 419, 2026-12-29):** the leading checkbox column, the filter-applies-first selection, the count line and the batch `Delete N…` / `Sync N` bar (wide shell footer / compact `BottomBarTwoAction`), the batch delete confirmation (`Delete 3 rides?` with `Also delete in Intervals.icu (2 of 3 synced)`) and the result line above the list (`Queued 3 rides` · `2 queued · 1 already synced` · `1 of 3 failed: <reason>`) are recorded in [`penpot/dsn-06-history-actions.md`](penpot/dsn-06-history-actions.md).

**What the design must decide.** Whether filters are a bar, a sheet or chips; how 200 rides stay scannable; whether the phone reopens a ride in the summary or in the graph detail; how merge presents two candidate rides and what it does to the sync queue; and how destructive actions confirm without putting a dialog on every row.

**Acceptance.** With 200 rides a tester narrows to one month and one template in two actions, reopens a ride from the phone, exports a FIT from that ride's detail, deletes one ride after an explicit confirmation, and merges a duplicate pair so one row names both sources; the list states the result of each action, and no ride is overwritten silently. **Multi-select acceptance (issue 419):** Ctrl+A on a filtered list marks only the visible rows, a filter change shrinks the selection to what is still listed, Shift-click selects the range in the current sort order, Ctrl-click toggles one row without opening it, the batch bar shows `Delete N…` / `Sync N` (wide footer and compact bottom bar), a batch delete keeps a failed ride checked and prints `1 of 3 failed: <reason>`, and a batch sync prints `Queued 3 rides` or `2 queued · 1 already synced` and re-reads the list.

Approval: operator sign-off required before implementation. Status moves New to Specified only after approval.

#### DSN-07 · Design: sync surface (state, conflict, retry, repair)

**What must be designed.** The sync surface on phone `12` and laptop `L10`, plus the per-ride state in history: per-destination and per-category state (queued, uploading, synced, conflict, failed) with counts and remaining wait; the conflict view with differing fields and keep-local / keep-remote-metadata / detach; retry, backoff and HTTP 429 behaviour; manual re-sync and repair per ride and destination; the sync audit log; credential entry, rotation and rejection; `Disconnect` and what it does to the queue; and the athlete-value direction control (off / remote-to-local / two-way).

**What the design must decide.** Whether the category switches also show state or state lives in a separate queue section; how a conflict is entered from a ride row versus the sync screen; whether repair is per ride, per destination or global; how the screen explains a ride that will retry in 2 h without a dialog; and what `Disconnect` says about unsynced rides before it is pressed.

**Acceptance.** A tester can read the state of every destination and category, open a conflicted ride, see the differing fields, choose keep local and see the audit log record it; a failed upload shows its next attempt and can be retried or repaired by hand; disconnecting a destination states what happens to the queue first.

Approval: operator sign-off required before implementation. Status moves New to Specified only after approval.

#### DSN-08 · Design: athlete and settings surfaces

**What must be designed.** The settings surface on phone `09` and laptop `L07`, and the athlete block it shares with setup `08` / `L06` and pre-ride `03` / `L02`: athlete values (FTP, max HR, scale) with their persistence and default; heart-rate zones derived from max HR with measured or estimated state and an estimate-from-age action; permission status rows with the route into OS settings; signals; retention; schema version, migration, backup-before-upgrade and rollback; the no-telemetry and outbound-destinations statement; and the entry to backup and restore.

**What the design must decide.** Whether settings is one list or athlete, signals, sync and data sections on the phone; how a changed FTP announces that it applies from the next segment boundary; where heart-rate zones live without becoming a chart; how migration and rollback are worded for a non-technical athlete; and whether retention is a setting or a data-management screen.

**Acceptance.** A tester changes FTP and max HR, sees the new values on the pre-ride screen, sees heart-rate zones derived from max HR, reaches OS settings from a denied permission, reads the telemetry stance and the schema version, and can start a backup from the same surface.

**Version.** This surface spans v0.1 — Ride, v0.2 — History & Export and v0.4 — Connect; it is versioned in the earlier release, v0.1 — Ride, because the athlete values gate the first ride.

Approval: operator sign-off required before implementation. Status moves New to Specified only after approval.

#### DSN-09 · Design: diagnostics and connection log

**What must be designed.** The diagnostics surface behind settings and the per-ride connection log: build and version, schema version, storage use, the capability matrix (BLE, ANT+, background recording, notifications, local-network access for the cluster), permission states, the connection log (connect, disconnect, error codes, control timeouts), the setpoint log (write, retry, fault decision, notice transition), and export or share of the log. Include the empty state and the no-ride state. **Amended 2026-12-26 (PLT-25): the Error reports surface** — one screen reached from Diagnostics (`Error reports · <count>`) and from the startup-failure state, reading the error-report directory without the store: a newest-first list of the captured reports (kind `Launch`, `Android crash`, `Rust panic`, `Start error`, time, one-line message), a detail panel with the full selectable report text, one action row (`Copy`, `Export`, `Export all`, `Delete all` behind a confirmation), an honest empty state, compact and wide per NFR-63, no network — and the `errors` section of the diagnostics export. The live screen is specified in §8.13; the written design record is [`penpot/dsn-09-diagnostics.md`](penpot/dsn-09-diagnostics.md) `Error reports` (no Penpot frame is drawn — Penpot is off since 2026-12-20; the record is the design source).

**What the design must decide.** Whether diagnostics is a screen with tabs or a single exportable report; how a per-ride log is reached from that ride as well as from settings; how much raw detail is shown versus exported; whether the capability matrix belongs in diagnostics or setup; and how the log stays readable when it is long. *(Error reports: decided 2026-12-26 — its own screen rather than a third list inside Diagnostics, because it must open when the store failed; the entry row in Diagnostics carries the count; newest first with the newest report open by default; the kind word, the time and the first message line per row; one action row; an empty state that names what would leave a report; no frame drawn.)* *(Capability rows: decided 2026-12-28 (issue #494) — the matrix gains the fifth row `localNetwork`: the cluster's LAN discovery needs no runtime permission on the laptop (mDNS) or below Android API 37 (the permission does not exist) and reads `allowed` there, while from API 37 the probe reports `allowed`, `denied` or `notAsked` from `ACCESS_LOCAL_NETWORK`; the setup permission rows stay setup-only because the matrix is the one capability truth (UI-46).)* *(Cluster log: decided 2026-12-30 (issue #670) — the Diagnostics cluster log names the cause of every link and session transition in its `reason` field: the link-lost cause (`peer closed`, `read error`, `frame error`, `write error`, `keepalive silence`, `refused: <refusal word>`, `disconnect`, `replaced`), the link-restored origin (`paired`, `dial`, `inbound`), the dial failure (`not nearby`, `unreachable`, `tls error`, `hello failed`, `no reply`, `unexpected frame`, `refused: <refusal word>`), the leader-change basis (`weight_election`, `owner_loss_fallback`) and the join refusal word (`protocol version`); the event kinds gain `dialFailed`, `sessionFormed`, `sessionAdopted`, `leaderChanged`, `joinRefused` and `sessionFault` (issue 676: this member's session lane died and was restarted — the reason word `panic`, `core` or `start`; while the lane is down the derived session state reads unavailable, never the stale block of the dead lane, and the lane comes back with backoff without an app restart). The in-memory ring stays at 256 entries (`CLUSTER_LOG_LIMIT`) and a consecutive repeat of the identical event (same kind, device, state and reason) collapses into the newest one, which keeps the newest instant — so a repeating flap cycle cannot bury the newest cause under copies of itself. The words stay machine words in the DTO; the Diagnostics screen maps them to catalogue copy and prints an unmapped word as it is.)* *(Cluster log detail: decided 2026-12-31 (issue 738) — the cluster log explains why the cluster changed state, still inside the same five DTO keys (`kind`, `state`, `reason`, `deviceName`, `atMs`). Five event kinds join the vocabulary: `pairingStarted` (the pairing window opened on this device), `pairingCodeRejected` (a wrong code, reason `wrong code, <n> attempts left` — never the code), `sessionQuorum` (state `held` | `lost`, reason `members <n> of <q>`), `sessionMember` (state `joined` | `left`, reason `role <role word>`) and `sessionPermit` (state `granted` | `renewed` | `refused` | `failed` | `released`, reason `<peripheral>, <detail>`). Existing kinds gain detail in `reason` after a `, ` tail: a `linkLost` names the peer's last frame (`last seen <age> ago`); a `dialFailed` names its attempt (`attempt <n>`); a `pairingRefused` names `code expired` or `code cancelled`; a `syncState` names its cause with the pending count and the last convergence (`no link` | `blocked` | `pending <n>` | `not converged`, then `pending <n>` and `converged <age> ago` or `never converged`), and the first observation of a peer is logged too; a lapsed permit is visible as the next `failed, no quorum` renewal. No cluster-log line carries a link measurement (NFR-55). The Diagnostics screen prints the state word and the cause of every entry and prints a `, ` tail verbatim.)*

**Acceptance.** A tester opens diagnostics from settings, sees build, schema and capabilities, opens the connection log of a finished ride, finds the disconnect and the control timeout with timestamps, and exports the log; the same log is reachable from the ride without duplicating the data. *(Error reports: a launch that dies before the first frame leaves `errors/launch.log` or a `kotlin-init` report, a Rust panic and a `run()` error leave theirs, the next start shows the newest report on the Error reports screen and in `Export diagnostics`, the screen opens while the store failed to start, the ten-file / 256 KB cap and `Delete all` hold, and nothing is uploaded.)*

**Version.** This surface spans v0.1 — Ride and v0.4 — Connect (PLT-10, PLT-12, PLT-25 and the diagnostics screen are v0.4); it is versioned in the earlier release, v0.1 — Ride, because the per-ride connection log starts with the first ride.

Approval: operator sign-off required before implementation. Status moves New to Specified only after approval. **Error reports section (PLT-25): approved 2026-12-26 on the operator's directive (`docs/requirements.md` revision 2026-12-26, §8.13).**

#### DSN-10 · Design: cluster states (quorum, lease, read-only, failover)

**What must be designed.** The cluster surface across phone and laptop: the membership table (device, role, owner, controller); the Main badge and election state; quorum lost and restored notices; the per-peripheral lease with controller and fencing token; the read-only mirror with 'controlled by <device>' and `Take over`; failover when an owner leaves (lost peripheral, re-claim); the late joiner's `joining` state and its atomic snapshot; the replication strip (last convergence, pending count); the link-score step change; and the display-only member.

**What the design must decide.** Where cluster state lives without breaking the ride layout (a strip, a sheet or a settings section); how read-only is expressed on a screen that is otherwise identical; how `Take over` confirms; how quorum loss is announced without a dialog, which CLU-12 forbids; and how a member that is also the Main shows its own role without adding chrome to the ride.

**Acceptance.** With two members, a tester sees which is Main and which peripheral each controls, takes over on the mirror, sees the previous controller become read-only, sees quorum loss and restoration as a notice, and sees a late joiner reach the same live state after `joining`; no member can write a peripheral it does not hold a lease for.

Approval: operator sign-off required before implementation. Status moves New to Specified only after approval. **DSN-10 approved 2026-12-29 on the operator's directive („DSN-10 freigeben“). Status New → Specified. The session frames (MEMBERS/QUORUM/LEASES, read-only, take-over, failover, proposal, claim conflict) stay unbuilt until their own v0.5 session slice (CLU-03…CLU-19); the replication frames are the approved scope of the CLU-23 UI.**

---

## 5. Verification at feature level

This document stops at **capability and feature level**. There is no separate
criteria layer: a feature states the behaviour *and* the rule that makes it
checkable, and the NFR table states how each quality target is measured.

1. **Each feature is one testable behaviour.** A `must` is accepted when its own
   sentence holds, including the numbers and edge cases it names — the 2 s
   source switch in DEV-04, the 100 ms preview update in WKT-10, the
   next-boundary application of an FTP change in WKT-16, the 3 + 1 taps of
   PLT-15. No feature needs a second document to be testable.
2. **Each NFR states how it is measured.** §6 names the equipment, the fault
   injection and the pass condition, so a target is never a wish.
3. **Failure paths are specified, not illustrated.** §9 fixes the ERG setpoint
   state machine, the two detection rules, the retry budget, the notice model,
   the rail geometry and the action slots.
4. **Traceability is by ID.** §12 defines the prefixes and the rule that a
   must-have with no measurable statement is a document defect.

Where a behaviour needs more than one sentence to be executable — the cold-start
tap count, the cluster's election, quorum and lease — §8.6 and §8.7 carry the
procedure, and PLT-15 and CLU-03…CLU-19 carry the requirement.

## 6. Non-functional requirements

Numbers are v1 targets. Each has a verification method; a target without a
method is a wish. Measurement conditions: one trainer at 1 Hz, one HR strap,
phone screen on, laptop on mains power. Cluster targets (NFR-34…NFR-55) add a
second client on the same WLAN and, for the 3- and 4-device cases, a third
device — a display-only member is sufficient unless the case names a driver.
Layout targets (NFR-63) are measured at 390, 768, 1024, 1200, 1440 and 1920 viewport px.

| ID | Area | Requirement | Target | Verification |
|---|---|---|---|---|
| NFR-01 | Capture rate | Store every notification received; support at least 1 Hz and up to 4 Hz per source; timestamp resolution 1 ms; no resampling. | 0 samples dropped while connected | Compare source notification count with stored sample count over a 10-minute ride |
| NFR-02 | Power-loss loss | Maximum ride data lost when power is cut. | ≤ 1 s | Pull power at a random point; count recovered samples versus a parallel reference recording |
| NFR-03 | Reconnect | Time from a device advertising again to `ready`, with control re-acquired. | p50 ≤ 5 s, p95 ≤ 10 s | 20 forced power cycles; measure each |
| NFR-04 | Staleness | Time from a missed sample to a visible stale indicator. | ≤ 2 s | Disconnect a sensor; measure screen change |
| NFR-05 | Control timeout | Every control command has a bounded wait; no unbounded UI block. | 2 s timeout per command; retries bounded by the §9.4 ladder (six writes per target, then the 15 s cap) | Inject a non-responding control point |
| NFR-06 | Gap definition | A gap is declared when no sample arrives within twice the expected period; gaps are stored with cause. | 100% of gaps recorded | Fault injection: 5 s, 30 s, 5 min |
| NFR-07 | Ride length | Continuous capture without restart. | 12 h | Soak test with synthetic source |
| NFR-08 | Clock | Monotonic timestamps within a ride; wall-clock offset recorded at start; drift corrected. | ≤ 50 ms drift per hour | Compare against NTP-synced reference over 4 h |
| NFR-09 | Live latency | Sample receipt to on-screen update. | ≤ 200 ms p95 | Instrumented source with known send time |
| NFR-10 | Graph performance | Frame time with a 3-hour ride loaded at 1 Hz. | ≤ 16 ms per frame | Profiler trace while panning and zooming |
| NFR-11 | Preview performance | Thumbnail generation for 50 templates; profile update after an adjustment. | ≤ 200 ms total; ≤ 100 ms update | Stopwatch and frame trace |
| NFR-12 | Data parity | Same ride on app and laptop: sample values identical; summaries equal. | 0 differing samples; ≤ 0.1% summary | Automated comparison of exported records |
| NFR-13 | Local operation | Capture and analysis with no peer and no destination reachable; queue durability. | 100% local; queue survives 30 days and 10 restarts | Radios off for 30 days with 20 rides |
| NFR-14 | Sync latency | Ride finish to successful upload whenever the destination is reachable. | ≤ 60 s p95 | 20 rides, measured from finish event |
| NFR-15 | Retention | Default raw retention; no automatic deletion. | Indefinite by default, ≥ 10 years capacity | Restore a 10-year synthetic store |
| NFR-16 | Backup | RPO and restore time for a 5-year store. | RPO ≤ 24 h; restore ≤ 30 min | Timed restore drill |
| NFR-17 | Storage | Compressed storage per ride-hour at 1 Hz with 8 channels. | **≈ 0.25 MB per ride-hour uncompressed** (3,600 s × 8 channels × 8 bytes = 230 kB), **≈ 0.7 MB/h** with indexes and metadata; 4 Hz power roughly quadruples it. A 10-year store of 750 ride-hours a year stays **under 6 GB** — so **nothing is downsampled to save space** (2026-12-04). Ceiling: ≤ 1 MB per ride-hour at 1 Hz, ≤ 5 MB absolute | Measure after 100 ride-hours; assert no sample count is reduced between the device and the log |
| NFR-18 | Platforms | Supported clients, in the operator's priority order (2026-12-04). | **1 Linux** (Linux Mint, x86-64), **2 Android 12+**, **3 Windows 10+**, **4 Google TV** (v0.6), **5 iOS 17+** (deferred: no macOS host available to build or sign it, so it is not a v1 delivery). Linux is the first target built and tested; macOS is not a target while no Mac exists | Device matrix run per platform actually built |
| NFR-19 | Startup | Cold start to usable workout screen; laptop to usable history. | App ≤ 2 s; laptop ≤ 5 s | Stopwatch, 10 runs |
| NFR-20 | Security | Transport and credential protection. | TLS 1.2+; credentials encrypted at rest; never logged | Log inspection and storage inspection |
| NFR-21 | Control authority | Exactly one client may hold trainer control. | 1 writer, N readers; handover ≤ 2 s | Two-client test |
| NFR-22 | No cloud dependency | Product works with no internet and no third-party account. | All features except sync | Isolated-network test |
| NFR-23 | Accessibility | Contrast, scaling, status not conveyed by colour alone. | WCAG 2.1 AA; 200% text scaling | Audit plus manual check |
| NFR-24 | Data integrity | Checksums per log segment; fsync at least every second; verify on read. | 0 undetected corruptions in fault injection | Corrupt a segment deliberately; expect detection |
| NFR-25 | Peer protocol | Versioned replication protocol between paired devices; an incompatible peer is refused with a clear message instead of half-syncing. | protocol version in every handshake; `v1`; 0 partial writes on refusal | Two-device test with a deliberately mismatched peer |
| NFR-26 | Testability | Device layer can be driven by a simulated source implementing FTMS semantics and fault modes. | Simulator covers connect, drop, delay, malformed, permission loss | CI runs the feature-level device tests against it |
| NFR-27 | Layout stability around notices | No notice may reflow the ride screen: the app shows a dialog, so the screen behind it is identical before, during and after; the laptop keeps a reserved rail. | App: 0 px movement of the value rows, gauge and progress bar across open/close of a dialog, measured on the screen behind it. Laptop: 0 px movement in the metrics and chart regions across the five rail states (empty, recoverable, actionable, queued, resolved) | App: measure element boxes with the dialog open and closed; diff. Laptop: measure boxes and diff screenshots in the five rail states on app portrait/landscape and the laptop at 100 % and 200 % text |
| NFR-28 | Fault-to-notice latency | Time from the fault decision (§9.3) to a visible notice and tone onset; and from the first out-of-band evidence to the notice when retries are exhausted. | Decision to notice ≤ 500 ms p95 (1 s max); first evidence to notice ≤ 28 s p95, ≤ 30 s max (§9.4's escalation point) | Simulated trainer with scripted no-response and drift; instrument timestamps at source, decision and render |
| NFR-29 | Notice accessibility | Every tone has an equivalent visual notice; the tone is never the only signal; the visual notice is complete with audio muted; no tone after the first interval. | 100% of notices; WCAG 2.1 AA; tone ≤ 2 s, once per notice | Manual matrix with audio on and off, screen reader and 200% scaling; verify silence after the first work interval |
| NFR-30 | Action slot stability | Notice actions keep the **slots the control mode offers** in a fixed order and size **whenever the notice is actionable** — ERG: two fixed slots (Pause, Sim); SIM: one fixed slot (Pause, no Sim); recoverable: no action group at all; an actionability change (recoverable → not recoverable) only reveals the slots and resolves emphasis, it never reorders, inserts or resizes an existing slot; a control-mode change moves the slot list with the mode (SIM → ERG adds the Sim slot, ERG → SIM withdraws it) on the same notice, never reordering or re-raising; the UI renders the slots the DTO carries and derives none from the mode (§9.7). | Slot rects identical across every actionable transition (0 px); only the resolved theme token differs; the recoverable state renders zero action controls and the rail keeps its height (0 px shift in the value row and chart, NFR-27) | Measure both rects across the escalation and the restored/re-raised cases and assert the computed token; assert zero action controls in the recoverable state; review rejects any screen that hard-codes primary emphasis |
| NFR-31 | Three-tap start | Taps from a cold start to the workout controlling the trainer on the primary path, with the trainer and sensors already paired; a tap is one discrete press, with no scroll, typing, long-press or menu traversal (§8.6). | ≤ 3 taps, and ≤ 5 s from the first usable screen to the first acknowledged target; exactly 1 extra tap per missing device | The by-hand procedure in §8.6, 10 cold starts on each path; every run passes, and any scroll, typing or menu visit fails the run even under three taps |
| NFR-32 | Local-first values | Athlete values (FTP, zones, settings, modes, templates, rides) are stored on the client, readable and writable with no other device present, and survive restart, app update, replication and 30 days without another device. | 100% of listed values present and editable with every other device off; 0 values lost across 10 restarts and 4 updates; 0 peer round-trips to read them | Switch every other device off, cold-start each client, change FTP, a mode and a setting, restart and update both, then bring the peers back and diff every value; 30-day run with no peer and a weekly restart |
| NFR-33 | Config write durability | Time from a confirmed FTP edit to a durable entry in the athlete record, and its effect on the running plan. | Durable ≤ 1 s; applied at the next segment boundary; the running interval's target unchanged | Edit FTP mid-interval, kill the client immediately, relaunch and read the record back; confirm the running interval kept its watts and the next boundary used the new FTP |
| NFR-34 | Cluster election | Time from the election trigger being decided (Main loss per NFR-37, a reach or peripheral-score change that survives the 15 s hysteresis, a broken peripheral link, a manual request) to every member holding the new role table and the new Main holding the session fence. | ≤ 1 s p95, ≤ 3 s max | 3-device rig, 20 runs each: kill the Main; degrade its reach so its weight falls; drop a peripheral's link score; call a manual election. Timestamp the trigger on each member and the fence grant on the new Main |
| NFR-35 | Replication, live metrics | Receipt of a sample on Main to the rendered value on a Mirrored device, 1 Hz, four series. | ≤ 250 ms p95, ≤ 500 ms max | Instrument source, Main broadcast and Mirrored render over 600 samples (10 min) with 3 members; the 1 Hz series travels through the replicated session document (`ClusterRideDto.metrics`/`graph`) |
| NFR-36 | Replication, interval transition | Boundary on Main to the new target, interval index and remaining time on every Mirrored device. | ≤ 100 ms p95, ≤ 200 ms max | 20 boundaries with instrumented timestamps; assert no Mirrored device still shows the previous target after the Main wrote the new one; the host publishes the ride position (`session_position`) on every ride tick and immediately after the resolving command (`ClusterRideDto.blockIndex`/`targetW`) |
| NFR-37 | Main loss detection | Last heartbeat received to `Main lost` declared on a surviving member. | ≤ 1.5 s (3 × 500 ms), p95 ≤ 2 s | Cut the Main's network — not its process — at a random point; 20 runs on 3 devices |
| NFR-38 | Failover to control | Time from `Main lost` to the trainer being written again, by role outcome: controller survived (no new writer needed), controller died but the owner survived (new lease), owner died (ownership transfer). | Controller survived: 0 interrupted setpoints and the next boundary written on time; new lease: ≤ 5 s p95, ≤ 10 s max; ownership transfer: ≤ 10 s p95 | 20 failovers per case: kill the Main, kill the controller, kill the owner; trainer-side log of writes with timestamps and fences |
| NFR-39 | Single writer | Intervals in which two devices hold a control connection to the trainer or issue a setpoint write. | 0, in 1,000 dual-claim trials and 20 real failovers; the losing claimant stops writing ≤ 200 ms | Trainer simulator logs every control connection and write with its device ID; force simultaneous claims, a partition with both BLE links alive, and a lease-expiry race at the TTL boundary |
| NFR-40 | Cluster sizes | Members, quorum and writer count at 2, 3, 4 and 5 devices with zero, one and two failures — the count is not capped (2026-12-04), so 2–5 are representative cases rather than a limit. "Not capped" is a statement about **cluster membership**: the number of simultaneous BLE links one device holds is bounded by its Bluetooth adapter and operating system, not by this app, and the app names that limit when the adapter refuses a link (DEV-14, 2026-12-28). | 2 → the pair Main + Mirror, 1 writer; losing the Mirror keeps the writer and control (quorum held), losing the Main stops writes with recording intact; 3 → quorum 2, 1 writer after 1 loss; 4 → quorum 3, 1 writer after 1 loss; 0 writers whenever quorum is lost; all matrix cases pass | Scripted matrix: for N in 2..4 kill 0, 1 and 2 members before Start, mid-interval and on a boundary; include the Mirror backgrounding itself (screen lock, app suspended) at N = 2 and assert the trainer keeps writing; read the role table, the fence log and the trainer log |
| NFR-41 | "Wired beats Wi-Fi" | A link counts as `wired` only when it is Ethernet at ≥ 100 Mbit/s **and** the 10 s cluster probe to every member shows RTT p95 ≤ 2 ms with 0% loss; a wired device must beat an otherwise equal Wi-Fi device. | Wired wins 30/30 elections when criteria 2–4 tie; a shaped wired link (50 ms RTT) is demoted to `wifi` within 2 s and loses the next election | 30 forced elections with a synthetic tie; `tc netem` the wired link to 50 ms delay and 1% loss, assert the demotion and the outcome |
| NFR-42 | Late join | Join request to the joiner rendering live state. | ≤ 2 s p95, ≤ 4 s max | 10 mid-interval joins with 3 existing members |
| NFR-43 | Mirroring | Every control/state change made on the acting device — settings (FTP, mode, scale, …), session actions (start, pause, resume, `Next`, finish, target change) and cluster status/role — to the rendered value on every other device; live sensor numbers and the ride graph are excluded (NFR-35, NFR-36). | median < 100 ms, p95 ≤ 200 ms from the action/save on device A to the rendered value on device B, control/state path | Loopback/rig latency runs measuring save on A → value on B for a setting, a session action and a cluster-status change (median < 100 ms, p95 ≤ 200 ms); 10 of each action, instrumented on both ends |
| NFR-44 | Cluster notices | Quorum loss to a visible notice and changed role badge; and layout shift caused by any cluster notice. | ≤ 500 ms p95; 0 px shift in the value row and the chart plot area | Measure the badge and element boxes across empty, role change, quorum lost and quorum restored states on app portrait and landscape and on the laptop; diff screenshots as in NFR-27 |
| NFR-45 | Value-sync safety | Silent overwrites of a locally confirmed FTP by an Intervals value; and the time for a remote value to appear as a proposal. | 0 silent overwrites in 100 injected conflicts; proposal visible ≤ 60 s after a sync cycle | Script 100 conflicts (remote newer, remote older, equal timestamps, remote deletion) and assert a confirmation is required and the local value is unchanged until it is given |
| NFR-46 | Proxied samples | Owner's receipt of a sample to the display of a consuming non-owner, for a peripheral used over the mesh. | Heart rate ≤ 600 ms p95; power ≤ 300 ms p95; ≤ 1 s max | Instrumented source, owner hop and consumer render; 10-minute ride with the strap on the phone and the laptop consuming it; same run repeated with power |
| NFR-47 | Proxied control | Command issued on a controller that does not own the peripheral to the trainer's acknowledgement and back to the controller's display. | ≤ 400 ms p95, ≤ 800 ms max, and ≤ 200 ms p95 above the direct controller-is-owner path | FTMS simulator timestamping intent, owner write, acknowledgement and controller display over 100 setpoint changes, direct and proxied |
| NFR-48 | One writer per peripheral | Intervals in which one peripheral receives writes from two devices, or carries two controllers. | 0, in 1,000 dual-claim trials per peripheral class and 20 owner-loss failovers | Simulator logs every write with device ID and fence; force a stale controller, a duplicate connection and an ownership transfer mid-write |
| NFR-49 | Ownership transfer | Owner loss to the peripheral re-published by another owner, or to `lost` being visible. | ≤ 10 s p95 to re-publish; `lost` visible ≤ 2 s after the inventory update | 10 owner kills, for a phone-owned strap and a laptop-owned trainer; measure inventory convergence and the strip's content |
| NFR-50 | Mesh status | Change of device role, peripheral owner or controller to the status strip and inventory; and layout shift caused by the strip appearing, changing content or yielding to a notice. | ≤ 1 s p95 to render; 0 px shift in the value row and chart plot area | Measure boxes across empty, strip, strip with a queued notice, notice only and resolved, on app portrait and landscape and on the laptop, at 100% and 200% text |
| NFR-51 | Peripheral link score | Recomputation interval, agreement between members, and time for a score change to show next to the peripheral. | Recomputed every 2 s per peripheral from a 10 s window; every member agrees on every peripheral's score within 3 s of a change; the bars change within 1 s of publication | Scripted link shaper and attenuator on 3 devices; change delay and loss per peripheral, then compare each member's score per peripheral with the injected condition and timestamp injection, computation and render |
| NFR-52 | Link score classification | The 1/2/3 boundary under scripted conditions, and that a score-1 peripheral stays usable. | 30/30 cases classified as defined: cable → 3; wireless −55 dBm / 15 ms / 0% → 3; wireless −70 dBm / 60 ms / 1% → 2; wireless −80 dBm / 150 ms / 5% → 1; two reconnects in 5 min → 1; a score-1 peripheral remains published, owned and controllable | `tc netem` plus an attenuator, one case at a time; assert the score, the bars, and that the peripheral is still offered for use |
| NFR-53 | Score and role stability | Elections caused by noise rather than real degradation, ping-pong between two devices, and bar changes without a link change. | 0 elections in a 60-minute ride with 1% loss and ±10 ms jitter; ≤ 1 election per real degradation event; 0 A→B→A reversals within 5 min; 0 bar changes without a matching measured change | 60-minute soak with 3 devices under that profile; count elections, role changes and bar transitions; inject one 3 s stall and one dropped packet and assert no change — reach, eligibility and the election stay unchanged: the held reach lands a lower band only after two consecutive 2 s recomputes (issue 698), as do the link bars and the cluster status |
| NFR-54 | Handover, one controller | Intervals with two session fences, two controllers for one peripheral, or two writers to one peripheral, during and after a re-election. | 0, across 100 forced re-elections (reach drop, peripheral link drop, Main kill, simultaneous calls) | Trainer simulator plus the fence log: one fence per session at every timestamp, one controller per peripheral, and the demoted Main silent within 200 ms |
| NFR-55 | Internal weight | Whether a device-level quality rating reaches the athlete, and whether the election weight is reproducible. | 0 device ratings, rankings or scoreboards in any client surface (screens, notices, strip, accessibility tree, logs shown to the athlete) and no device list ordered by link strength. Exception (CLU-19 amendment, 2026-12-30): the Cluster screen's device rows show the device's own link as three bars with the accessibility label `link strength N of 3` / `no link`; the election weight and the reach value stay internal tracing only; every member computes the same weight and the same winner from the same inputs. Exception (issue 698; clarified by issue 738): the internal link measurements (probe counts, RTT p50/p95/max, loss, reconnects, window, reach points, link class and level) may appear only in the diagnostics export file, never in a DTO, screen, notice, cluster log or accessibility tree; the named cluster log (`DiagnosticsDto.clusterLog`, CLU-01) is the read-only screen list and the export's `cluster_event` timeline, and no cluster-log line carries a link measurement | UI assertion over the accessibility tree of every screen and the strip (the rating/rank/weight words are absent; only those five link labels on the cluster route); then a scripted run where two members compute the weight from an identical replicated table and must agree, and a review check that the weight appears only in internal tracing |
| NFR-56 | Device-port boundary | No module in the UI, chart, notice, workout-execution or analysis layer may import a radio stack, a platform Bluetooth API (`CoreBluetooth`, Android Bluetooth, BlueZ/WinRT) or an ANT+ library; every device path is an adapter behind one port (PLT-18). | 0 forbidden imports anywhere outside the adapter directories; 3 adapters — direct BLE, the laptop bridge, the fault simulator — pass the identical port-contract suite; swapping the adapter changes no file above the port | A dependency-lint rule in CI that fails the build on a forbidden import edge (and a second run proving it fails on a deliberately planted import); the port-contract suite executed once per adapter against the same fixtures |
| NFR-57 | Language | The product's language: every user-visible string, notice, error message, exported log and document. | 100% English in v1; 0 locale-dependent string tables, language switches or runtime translation paths required; no screen renders a locale-formatted number, date or duration that changes meaning | Review of every screen's string catalogue, the notice texts and the exported connection log against a single per-client copy file; run the UI under two OS locales (en-GB and de-DE) and assert identical strings and number formats |
| NFR-58 | Mid-workout mode switch | Whether the ERG↔SIM switch releases or takes the setpoint as defined (§8.8), and whether it disturbs the record or the clock. | ERG → SIM releases the setpoint in one command (≤ 1 s); SIM → ERG holds the current interval target (≤ 2 s p95); 0 dropped samples and 0 ms of clock discontinuity across any switch; the stored start mode is unchanged in 100% of switches | 10 switches per direction at random points — inside a ramp, inside a steady block, while paused, while a notice is open — against an uninterrupted control ride on the same plan; diff the sample log, the clock and the interval boundaries; read the mode-memory record back after the ride |
| NFR-59 | Mid-workout scaling | The step arithmetic, the start value, the bounds, the control, the scope and what the record keeps. | `effectiveFTP = baseFTP × (1 + n/100)` with `n = n₀ + d`: the stored start scale is the ride's start — 105 % on `L02` starts the ride at `n₀ = 5` and makes the 80 % target 5 % above the plan's base watts; stepping to 100 % mid-ride returns the target to the plan's watts and leaves the stored scale unchanged; the scale is **adjustable at any time during the ride** (the in-ride stepper is enabled whenever a ride runs, disabled only at 50 % and 200 %, and hidden on free rides); a step taken mid-block recomputes **the current block's target as well as every later one** as `percentage × effectiveFTP`; the gauge and the graph keep their geometry (0 px change, same shape counts); 10 steps on a 250 W base give 275.0 W, not 276.2 W — 0 deviation from the additive formula across 100 random step counts, including mixed up/down runs; 1 % steps; 50–200 % of the start FTP accepted, 49 % and 201 % refused with the nearest valid value; the stored start scale is bounded by the same range; interval percentages, plan, preview and checksum unchanged; `% FTP` targets and ramp endpoints recomputed, absolute-watt targets untouched; the displayed effective FTP updates ≤ 100 ms after a step; ERG setpoint follows at the next write (≤ 1 s) with no jump to a ramp's end; SIM sets no setpoint; the stored ride carries base FTP, start scale, step count and ridden watts, and a completed interval's stored targets equal the watts it was ridden at | 100 random step sequences spanning both bounds and mixed directions, on a template that mixes `% FTP` and absolute targets; a ride started from a stored 105 % scale and stepped back to 100 %; a step taken mid-block on the running interval, at both bounds, while paused (inert) and right after a block boundary; measure the gauge and graph boxes and child counts before and after; recompute every target from the stored base FTP and step count and diff it against the executed trace; read the interval table and the recorded effective FTP back after the ride |
| NFR-60 | Build-vs-reuse | Whether every subsystem §13 names is an established implementation, and whether any protocol it names was hand-written. | Every §13 row is either a dependency present in the lockfile with its licence, or marked "no maintained option"; 0 hand-written Raft, CRDT or mDNS protocol implementations in the tree | Dependency inventory generated in CI: each §13 row resolves to a locked version and a licence file, and a newer upstream release is reported without failing; an import/socket lint (the NFR-56 shape) fails the build on consensus, CRDT or mDNS protocol code outside the named dependency |
| NFR-61 | Time basis between devices | Replication must stay correct while device clocks differ; the hybrid logical clock never moves backwards, so ordering survives a backwards clock jump. | Devices on one network are expected within ~2 s of each other; correctness holds to **60 s** skew (one winner per value, no flip-flop); beyond 60 s the peer's writes are accepted but the app states the clock difference and offers a resync; 0 lost or duplicated rides in 100 skewed convergences | Two devices with a scripted skew of 2 s, 30 s, 60 s and 300 s, plus a backwards jump of one hour mid-ride; converge repeatedly and assert one value per key, no A→B→A oscillation, and identical ride sets |
| NFR-62 | Recording off-screen | A ride keeps recording while the screen is off, the app is backgrounded or the device is locked. | Recorded duration equals wall-clock duration within 1 s per 10 min with the display off; 0 rides ended by backgrounding or a screen lock; after a system-initiated kill, at most the last uncommitted second is lost and the ride resumes with the gap named | 90-minute ride with the screen locked from minute 5; background the app ten times mid-ride; force-kill the process at a random point and reopen; compare the recorded sample count with the trainer-side log |
| NFR-63 | Responsive layout | Every screen is laid out by **content width, not device**: three breakpoints — **compact `< 600`**, **medium `600–1199`**, **wide `≥ 1200`** viewport px — on a **4 / 8 / 12 column grid**, gutter **16 / 24 / 24**, margin **16 / 24 / 24** (96 on a 1920 TV). A container is fluid between a stated minimum (its widest fixed child plus insets) and a stated maximum (its column span); the column, not the element, is what changes at a breakpoint. Rows wrap in one fixed order — a table cell becomes key over value, the metric trio goes 3 → 2 → 1, the chart legend drops under the plot, the title truncates before a control moves — and elements collapse in one fixed order: the nav rail 240 → 64 → screen header, the plan panel under the chart below a 1152 content column. **Width never changes** a type size (11/12/13/16/18; TV 18/24/32), a row height (44/48/52/56/64/88), a control height (56 touch, 40 pointer), the 44 px target, the chart's plot height, the 56 px notice band, the 8 s cooldown or the ride duration (§9.6, NFR-27) — and never introduces a `Previous` control at any width. | 0 fixed page widths and 0 clipped containers at 390, 768, 1024, 1200, 1440 and 1920; every master either fills its column or names its min and max; 0 controls below 44 px and 0 type sizes that change with the window | Render every screen at the six widths and assert no horizontal overflow, no clipped text and no control under 44 px; compare the collapsed and expanded element set against the tables in `docs/penpot/responsive.md` §3–§4; diff row heights and type sizes against the wide frame to prove they did not move. The History selection state of issue 419 (44 px checkbox hits, the count line, the compact batch bar and the wide footer with a selection active) runs the same six-width gate in `ui/e2e/history.spec.ts`. |
| NFR-64 | Test automation | **Test automation is part of the product, not optional.** Every feature ships with automated tests enforced in CI as a merge gate: **unit tests for the domain**, **adapter tests against the simulated device** (NFR-26), and an **end-to-end test of the primary three-tap path** (PLT-15); a failing test blocks the merge and blocks release. The test layers follow the hexagon (PLT-18, NFR-56): domain tests are pure — no I/O, no clock read, no runtime — use-case tests run behind the ports through `sb-testkit` doubles only, every adapter is tested behind its port and passes the identical port-contract suite, and a test-only dependency reaches a crate only through an entry in the architecture rules table, never as an implicit widening of the domain's allowlist. | Every feature row has at least one automated test in the CI `test` job; a red test blocks merge and release; **≥ 80 % line coverage** on the domain, ports and use-case crates (`sb-domain`, `sb-ports`, `sb-app`), adapters judged by the full port-contract suite rather than a line count; 0 I/O, clock or runtime calls in domain tests; 0 dev-dependencies absent from the rules-table allowlist | CI `test` job runs on every PR: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`; the coverage tool fails the job below the floor; the port-contract suite runs once per adapter against `sb-adapter-sim`; the three-tap e2e runs over the simulator through the shell's `sim` feature; a deliberately failing test is shown to block the merge; the architecture gate re-runs `scripts/check-architecture.sh` with a planted dev-dependency in `sb-domain` (R4) and fails if the gate passes |

---

## 7. Protocol reality check

The three device paths are not interchangeable. This section states what each
actually gives, what it costs, and what "robust" has to mean for it. The FTMS
facts below are from the Bluetooth SIG Fitness Machine Service 1.0.1
specification [S24]; source IDs refer to the table in
[`market-analysis.md`](market-analysis.md#sources).

### 7.1 Comparison

| Dimension | BLE FTMS | ANT+ FE-C | Vendor-specific |
|---|---|---|---|
| Transport | BLE GATT, service `0x1826` | ANT 2.4 GHz, device type 17 | BLE vendor services, or FE-C over BLE |
| Hardware needed | Phone or laptop with BLE | ANT+ USB stick on laptop; ANT+ radio on some Android phones; not iOS | Same as BLE |
| Telemetry | Indoor Bike Data `0x2AD2`, flags-driven fields | 4 Hz pages | Varies |
| Control | Control Point `0x2AD9`: request control `0x00`, target power `0x05`, target resistance `0x04` (as the SIM gear write: one `UINT8` in 0.1 units over the Supported Resistance Level Range `0x2AD6`, spec range `0..=255` without it), start/stop `0x07`/`0x08`; `0x11` simulation parameters are specified by FTMS but **not implemented** in the v0.1 adapter | FE-C control pages: target power, basic resistance, simulation | Vendor opcodes |
| Calibration | Optional spin-down `0x13`; support not guaranteed | Spin-down supported by many trainers | Vendor procedure |
| Timestamps | None; client must timestamp on receipt | Page counter, no wall clock | Varies |
| Failure signature | GATT disconnect, control permission lost (`0xFF` status), command timeout | Channel search loss, message loss | Disconnect, vendor error |
| Platform reach | iOS and Android native; browser only on Chromium | Laptop-first; poor phone reach | Device-specific |
| Cost | None beyond the device | Dongle and driver; test matrix | Engineering and reverse engineering |

### 7.2 BLE FTMS — what it gives and what it costs

**Gives:** one standard service for data and control; works from a phone with no
dongle; explicit capability discovery via the Feature characteristic; a
documented control point with a response/indication path; a standard status
channel that reports control-permission loss.

**Costs and traps:**

- **No timestamps.** The specification is explicit that the service provides no
  date-time information, and that a server — FTMS's own term for the GATT server
  on the trainer, not a StatsBiker server — must not store data across a link
  loss [S24]. The client is the only place a gap can be recorded. This is why
  DEV-06 exists and why the gap record is a first-class part of the ride.
- **Control is a lease, not a property.** Control permission is granted per
  connection, can be revoked by the trainer's own UI or by another client, and
  is reported as `Control Permission Lost`. It must be re-requested after every
  reconnect (DEV-07).
- **Calibration is optional.** Spin-down is an optional opcode (`0x13`), not a
  mandatory feature; feature detection must precede the UI (DEV-09).
- **Notification rate is device-dependent.** The spec mandates no fixed sample
  rate. NFR-01 requires storing what arrives rather than assuming 1 Hz.
- **OS behaviour differs.** Background BLE on iOS, Android's power management
  and desktop adapter quirks all produce different failure modes; PLT-12
  requires stating capabilities rather than assuming them.

**What robust means here:** request control before the first command; serialise
one in-flight control command; time out at 2 s; keep only the latest target
when busy; re-request control on reconnect; treat a missing optional feature as
normal; record every disconnect with its GATT error; never show a stale value
as live.

### 7.3 ANT+ FE-C — what it gives and what it costs

**Gives:** a mature control profile with 4 Hz telemetry, low and predictable
latency, and broad trainer support. Channel search and device-number persistence
are well understood. It is the natural laptop path.

**Costs:** it needs a radio. That means an ANT+ USB stick and driver on the
laptop, an ANT+-capable Android phone at best, and no iOS path without extra
hardware. Channel configuration is more intricate than GATT, message loss must
be tolerated, and there is no pairing UX to lean on.

**What robust means here:** scan and acquire a channel with a bounded search;
persist the device number and retry it first; tolerate missed pages without
declaring a disconnect; fall back between control pages when a trainer rejects
one; keep the same state machine and gap semantics as BLE.

**Stance (Q9, closed 2026-12-04; backlog 2026-12-12): low priority, kept in
view.** ANT+ is not in v1 and DEV-03 is `could` in `Backlog`, committing to no
release (§1.1, §3): it is designed for now and, when it is built, lands as an
adapter behind the device port (PLT-18), so adding it later changes no UI code
and costs no v1 scope. It is not dropped — a trainer or power meter that speaks
only ANT+ is a reason to build it, and the port is what makes that a small
change rather than a second device stack.

### 7.4 Vendor-specific paths

Older trainers and some advanced features (deep calibration, firmware-specific
modes) exist only in vendor services. Supporting them multiplies the test
matrix and ties the product to firmware behaviour that can change without
notice. They are a `could` (DEV-12): the standard path must never depend on a
vendor adapter, and a vendor adapter must be isolated behind the same interface
and feature-flagged.

### 7.5 The combined stance

"Robust" is not a protocol property; it is an application property. Across all
three paths it means:

1. one explicit state machine per device, visible to the athlete;
2. capability discovery before any control UI;
3. a timeout on every command and no unbounded wait;
4. reconnect with backoff and control re-acquisition;
5. gaps recorded with cause, never interpolated into the data;
6. a diagnostics record that survives the ride;
7. degradation to recording when control fails;
8. a simulator that can inject drop, delay, malformed and permission-loss
   faults in CI.

---

## 8. Platform contract and workout specification

### 8.1 App and laptop: one data set, one layout

The operator's decision is settled: the product is an app **and** a laptop
client, sharing one data set. **There is one layout — the workout layout**
(2026-12-12, PLT-04 withdrawn): the ride screen carries the same blocks on both
clients, and what differs is density, not layout. The phone draws a gauge where
the laptop draws a graph; both are the ride, and neither is an alternative view
the athlete switches into.

| Concern | Phone (390) | Laptop (1440) | Contract |
|---|---|---|---|
| Primary use | On the bars, mid-interval | At a desk, mid-interval | One screen each |
| Metrics | ≤ 6 large numbers | The same six plus the session strip | Same values, different density |
| Graphs | Gauge against the target | Two-axis graph, plan and heart rate | Same underlying series |
| Input | Pause, Next, target in the bar | The same controls in the bar | Same commands, different affordances |
| Trainer control | May hold the lease | May hold the lease | Exactly one writer (NFR-21) |
| Local only | Full capture | Full capture, analysis of the local data | Neither needs a peer or a destination |

**Identical across clients, always:** ride ID, start and end time, every sample
timestamp and value, interval boundaries, template identity and adjusted
structure, summary metrics, gap list, device set and sync state.

**May differ:** layout, number of visible metrics, chart density, typography,
input method, and which client currently holds trainer control.

**Parity is enforced, not hoped for:** both clients read the same canonical
record from their complete local replica (CLU-20), converged directly between
paired devices (CLU-21). A client may cache but may not invent a summary. NFR-12
makes divergence a test failure.

**Presentation is tokenised, not improvised:** both clients render from the
tokens in [`style-guide.md`](style-guide.md) — colour roles, type scale, spacing,
radii, elevation, the two densities, action emphasis, the notice region, chart
series and motion. PLT-14 makes the guide binding and NFR-30 tests the part that
matters most: emphasis is a theme variant, never a position or a hard-coded
style.

### 8.2 Template model

A template is a file in the library folder (`<data-dir>/workouts/` in v0.1, WKT-01), parsed into this model:

```
version:   1                # format version — required in every template file (WKT-02)
name:      "4 x 8 threshold"
sport:     bike
segments:
  - { type: warmup,  duration: 600 s, target: { kind: ramp, from: 50%, to: 70% }, cadence: 90 }
  - repeat: 4
    block:
      - { type: work,     duration: 480 s, target: { kind: power, value: 100% }, cadence: 95 }
      - { type: recovery, duration: 240 s, target: { kind: power, value: 55%  }, cadence: 85 }
  - { type: cooldown, duration: 360 s, target: { kind: ramp, from: 60%, to: 40% } }
```

The block above is an illustrative shape, not literal YAML syntax.

**Every template file carries a format `version`** (2026-12-16, Q21). The native
format is at version `1`; a file without a `version`, or with a `version` the
app does not know, fails validation and is counted with the failed files like
any other invalid template (WKT-02, WKT-13) — a template written for a newer
format is never guessed at.

A repeat group is the only adjustable structure in v1. A template may declare at
most one adjustable repeat group: a second one is a validation error — the file
fails to load and is counted by the import dialog, which names no reason
(WKT-13) — because two independent repeat controls make the duration
ambiguous. Templates without a repeat group have a fixed duration, and the plan
has no adjustable structure at all — the duration is shown as a value, never as
a control (WKT-07, WKT-28 withdrawn).

### 8.3 Preview specification

Two renders, one source:

| Render | Where | Must show | Must not |
|---|---|---|---|
| Thumbnail | Library list | Block silhouette over time, relative height by target, repeat-group grouping, and a cadence line where the template defines cadence | Text below 12 px, axes, legends |
| Full profile | Detail view | Time axis, power axis in W only with the athlete's current FTP tick highlighted (the `% FTP` label column removed 2026-12-20), segment boundaries, target line or ramp, repeat brackets with count, cadence as a secondary line, segment labels (one line where they fit; the label, repeat and time rows never collide; the scene is drawn at the panel's own CSS width at the app type steps so the labels do not scale with the panel) | Hand-placed annotations that are not derived from the model |

Both are produced by one render function `render(template, adjustments) → scene`.
The function is pure: same inputs, same scene. No per-template image is stored
or referenced (WKT-05). The test is mechanical: change a target in the file and
the preview must change; delete every cache and the preview must regenerate
identically.

### 8.4 Pre-start adjustment

One control, one adjusted plan:

1. **Repeat count (whole blocks).** Integer, `1..99`, default from the template.
   No fractional value exists in the model, the UI or the API (WKT-08). The
   stepper changes by one and **disables at the bound** — `+` at 99, `−` at 1.
   There is no text field and no error text: nothing an athlete can press
   produces an invalid value, so nothing has to be refused in front of them.
2. **Total duration (derived, not a control).** The block shows the wall-clock
   length the plan actually has, on the same row as the repeat stepper —
   repeats left, duration right, top edges on one line — with **no caption**
   (the `from the repeat count` wording was removed as unnecessary text,
   operator decision 2026-12-20). There is no duration step, no wall-clock
   request and no bounds hint on the screen (WKT-07, WKT-28 withdrawn
   2026-12-12): a longer session is a higher repeat count, and warm-up and
   cool-down are never modified.

Recomputed on every change (WKT-09): the achieved duration and total work in kJ,
both labelled as estimates. **There is no load figure** (2026-12-16, operator:
*"we do not compute workout load"*) — the estimate block carries the two figures
above and nothing else.

An FTP change is not a pre-start adjustment and does not rescale the plan in
place: it is saved on confirmation, applied to every `% FTP` target from the next
segment boundary, and leaves the running interval on the target it started with
(WKT-16). A cancel before confirmation discards the edit; the stored value and
the running interval are untouched either way.

Everything updates within 100 ms (WKT-10). Start executes the adjusted plan
object itself, not a re-parse of the file, so preview and execution cannot
diverge.

### 8.5 Adjustment examples

One control, so one shape of example. `4 × (8 min work + 4 min recovery)` with
16 minutes of fixed warm-up and cool-down:

| Request | Result | Why |
|---|---|---|
| 6 repeats | 6 blocks, 88 min | Whole blocks only — 72 min of blocks plus 16 min fixed |
| 5 repeats | 5 blocks, 76 min | The duration follows the count, it is never requested |
| 99 repeats | 99 blocks, 1204 min, `+` disabled | The bound is a disabled control, not a message (WKT-08) |
| 1 repeat | 1 block, 28 min, `−` disabled | Floor: warm-up, one block, cool-down |
| 3.5 repeats | Not reachable — the stepper cannot produce it | No fractional block exists in the control or the model (WKT-08) |
| No repeat group | Control disabled, reason shown | Nothing to step |

There is no duration request to resolve, so the table has no target-duration,
delta or bounds row: those belonged to the withdrawn control (WKT-07, WKT-28).

### 8.6 Cold start to control: the three-tap path

PLT-15 is written to be executed by hand. This subsection fixes the words so
that two testers count the same thing.

| Term | Definition used by the test |
|---|---|
| Cold start | The app process is not running (force-quit or reboot). Launching from the OS home screen is the *start condition* and is not counted as a tap. |
| Tap | One discrete press on an application control that performs an action: a button, a row, a stepper. A scroll, swipe, drag, long-press, text entry, keyboard shortcut or OS permission dialog is **not** a tap. |
| Controlling the trainer | The client holds control permission and the trainer has acknowledged the first segment's target write. Measured power settling is not part of the count. |
| Primary path | The remembered trainer and sensors are present, the athlete is signed in, and the library holds at least one template. |

**Pre-selected before the first tap.** On cold start the app shows:

- the workout the planned list puts first (WKT-20): the **first entry dated
  today**, or, when none is dated today, the **last workout ridden** — marked
  `Preselected` as the default choice in the chooser (operator decision
  2026-12-20: the word is the only mark; the row carries **no** highlight until
  the athlete opens it), so tap 2 is a single confirm rather than a search; when
  neither exists (a fresh install with nothing planned), the first template in
  the library is marked `Preselected` so the path still works;
- the remembered devices (DEV-11) listed as `connecting`, becoming `ready` (or `lost`) as they answer in the background;
- the athlete's FTP and zone model from the local store (PLT-17);
- the remembered control mode (WKT-17);
- if the previous ride was never finished, *Resume* and *Start fresh* with the
  workout still pre-selected.

**The counted path (revised 2026-12-04 — the operator's three taps).**

| # | Control | What it does |
|---|---|---|
| 1 | `Start workout` on the home screen | Opens the chooser with the planned entry for today already marked `Preselected` (word only, no highlight — operator decision 2026-12-20) and the sensors reported as connected. |
| 2 | `Choose` — the pre-selected entry, or another one the athlete opens and reads first | Confirms the workout and opens the pre-ride check; no scrolling or typing is needed for the primary path. |
| 3 | `GO` on the pre-ride check | The check shows FTP, max HR and the scale (the stored start scale, WKT-19) — read-only on the phone, steppers on the laptop — the control mode, the cluster state as its own CLUSTER section below the devices (state word · role · quorum chip with its status mark, or `no session` with its caption) and one line per device with its state; neither screen links into Settings. `GO` starts the workout, writes the first target and acknowledges it. |

The check screen is where a problem is *seen*, not where the path is lengthened: a
missing sensor is named on it and `GO` still starts the ride.

**When a device is missing.** The requirement becomes **3 + 1 = 4 taps**, not
"three anyway": one extra tap proceeds without the device — the screen names the
metric that will be missing — or pairs a replacement before Start. It is stated
on screen ("heart rate not connected — 1 more step") and is never a silent
relaxation of the number. Two missing devices make it 3 + 2, and the ceiling
rises by one per device the athlete actually chooses to fix on the way to Start.

**The test, by hand.** Pair the trainer and the HR strap, ride one workout to the
end, force-quit the app and let the trainer drop the link. Launch and count every
tap until the trainer acknowledges the first target: five runs, every run ≤ 3.
Power off the HR strap and repeat: every run ≤ 4, and the screen names the
missing sensor before Start. Any scroll, typing, menu visit or settings screen on
the path fails the run even if the total is under three.

### 8.7 Local cluster: roles, election, quorum, lease

Two devices open at once — and sometimes three — with one trainer and a strap.
Four questions have to be answered mechanically, not socially: who decides the
session, what survives a loss, who holds which radio, and who may write. The
three roles are defined in CAP-08; this subsection fixes the rules that keep them
apart.

#### 8.7.1 Two numbers: the peripheral link score, and the internal weight

There are two numbers in this section, and only one of them is ever shown to the
athlete.

**The peripheral link score (1–3) describes a radio link, not a box.** It is
computed by the peripheral's owner from that link's own measurements, over a 10 s
window, every 2 s:

| Input | Source |
|---|---|
| Transport | Cable where the peripheral supports one, otherwise the radio |
| Signal | RSSI on wireless, where the OS exposes it |
| Latency | Control round-trip p50 and p95 to that peripheral |
| Loss | Failed reads and writes over the window |
| Reconnects | Count in the last 5 minutes |

| Score | Condition |
|---|---|
| **3** | Cable, **or** wireless with RSSI ≥ −60 dBm, RTT p95 ≤ 30 ms, loss ≤ 0.5% and no reconnect in 5 min |
| **2** | RSSI ≥ −75 dBm, RTT p95 ≤ 80 ms, loss ≤ 2%, at most one reconnect in 5 min |
| **1** | Anything worse, including a peripheral with no full window of measurements |

It is shown **per peripheral**, next to its name, as three bars — `trainer · ●●●`,
`HR · ●` — with who controls it. That is the number the rider can act on: move
closer, re-pair, plug the cable in. It is never aggregated into a device rating.

**The election weight is internal.** It answers "which device should lead this
session" and it is never displayed, aggregated into a score, or offered as a
comparison:

| Component | Points | Rule |
|---|---|---|
| Reach | 0–6 | This device's own link to the mesh: wired Ethernet at ≥ 100 Mbit/s with RTT p95 ≤ 5 ms and 0% loss = 6; wireless with RTT p95 ≤ 30 ms and loss ≤ 0.5% = 4; wireless with RTT p95 ≤ 80 ms = 2; wireless worse = 1; not yet measured = 0 |
| Ownership | 0–3 | The highest peripheral link score among the peripherals this device owns; 0 if it owns none |
| **Weight** | **0–9** | Reach + ownership |

The reach is measured by a **link-level echo probe** (issue 698): one `LinkProbe`
frame per linked peer every 250 ms on the link loop, answered at once by the
peer's link loop — never through the session lane or its outbox — over a 10 s
window, with the nearest-rank p95 of the answered round trips, loss =
unanswered/total and a 2 s recompute.

Rules:

1. **The weight is never shown.** No screen, badge, list, notice, issue or log
   surfaces it as a device score, and no two devices are ranked anywhere the
   athlete can see (NFR-55). The inventory shows peripheral links and who
   controls them; the strip shows presence and roles; that is all.
2. **Eligibility is about reach, not ownership.** A device whose reach is 1 or 0
   is not a candidate for Main — it would drop the session — but it stays
   Mirrored and may own and control peripherals (CLU-05). A peripheral with a
   link score of 1 does not make its owner ineligible; it only lowers the
   owner's weight (Q23). Eligibility and rule 9 read the **held** reach: a
   lower band lands only after two consecutive 2 s recomputes below the held
   reach, a higher band on the first recompute (issue 698).
3. **Ranking.** Highest weight wins. Ties go to the device publishing more
   peripherals, then to the lower peripheral round-trip, then to the smaller
   device ID, so the winner is identical on every member.
4. **What this means for a TV, stated plainly.** A device that owns nothing has
   weight = reach only, so it is **normally Mirrored**: a phone on good Wi-Fi
   owning a trainer at score 3 weighs 4 + 3 = 7 against a wired TV's 6. The TV
   becomes Main only when its reach outweighs what the others add through
   ownership — a wired TV at 6 against a phone on weak Wi-Fi (2) owning a
   trainer link of 1 (2 + 1 = 3). Nothing prefers a TV, a laptop or a phone; the
   weight decides, and the TV is not the default.
5. **Margin and hysteresis.** A challenger unseats the incumbent only with a
   weight at least **1 point higher**, or an equal weight and strictly more
   published peripherals, sustained for 15 s across at least five consecutive
   computations; at most one election per 30 s, and a demoted device may not
   call one for 30 s. The cooldown is waived when the incumbent becomes
   ineligible or silent. One dropped packet or one RSSI sample changes nothing
   (NFR-53).
6. **Who initiates.** Any member may call an election on a trigger — a reach or
   peripheral-score change that survives hysteresis, a broken peripheral link,
   Main loss (NFR-37), or a manual request — and the call carries the trigger and
   the weight vector.
7. **Grant.** The quorum grants exactly one new **session fence**; the
   best-ranked candidate takes it. Two simultaneous calls resolve by the same
   ranking and the losing call is discarded.
8. **Demotion.** A Main that adopts a higher fence, or fails to renew, becomes
   Mirrored within 200 ms: it stops advancing the clock, disables its authority
   controls, and does not call another election for 30 s.
9. **No candidate.** If at least one member's reach is measured and none is at
   reach 2 or above — a marginal (1) or not-yet-measured (0) member is not a
   candidate — the state is `no eligible Main`: the session continues locally,
   no peripheral write is made, and a warning notice says so. The first member
   back at reach 2 triggers an election immediately.
10. **Owner loss and no preemption (Q22 = b, Q16 = c, 2026-12-29).** When the
   Main owns nothing and its only owner leaves, authority falls to the best
   remaining member that owns a peripheral — a second election with ownership
   as criterion 1 (operator reason: "Because TVs have not so much cpu power").
   Authority gained that way is kept while that member is healthy: the weight
   election decides at session start and on failure, and a returning owner
   does not preempt. No member and no user calls an election or a handover —
   the cluster elects and heals itself, and there is no user-facing `Take over`
   action (Q65 = a).

Rules that follow, and that the tests check:

- **The rider never sees a restart.** Leadership moves; the plan, the elapsed
  position, the interval index and the ride ID do not (CLU-11, NFR-38).
- **Authority is not connectivity.** An election never opens or closes a radio
  link: ownership and controller leases stay where they were, so a handover
  costs no BLE handshake and no re-pairing.
- **The lease outranks the election.** During a handover the peripheral lease is
  still the only write authority, and the session fence makes two Mains unable
  to act at once (CLU-06, CLU-07, NFR-54).

#### 8.7.2 Quorum

N is the number of trusted devices that joined this session. It is fixed at join
time and changes only through a clean leave that a quorum of the current set
accepts. **Quorum semantics start at N = 3**; the two-device pair has its own
rule, because majority arithmetic applied to a pair is what makes a sleeping
phone stop the trainer (Q14, settled 2026-12-04).

| Devices (N) | Quorum | One device drops | Two devices drop | Clean leave |
|---|---|---|---|---|
| 2 | **Main + Mirror**, and only Main participates for writes: the Main may write while it is alive, the Mirror never writes | Mirror drops, sleeps or backgrounds: **quorum held, control continues**, both keep recording where they are alive, no notice | Main drops: nothing can be granted — no writes, both sides record, warning notice, control resumes when the Main returns | Membership ends for the leaver; the remaining device continues as a single-device session with itself as Main, no re-election |
| 3 | 2 (majority) | Quorum held: the remaining two keep writing, re-electing only if the lost device was Main | Quorum lost: no writes, recording continues, warning notice | Accepted at 2; the cluster continues as a two-device session under the N = 2 row |
| 4 | 3 (majority) | Quorum held: the remaining three keep writing | Quorum lost: no writes, recording continues, warning notice | Accepted at 3; the cluster continues with N = 3 and quorum 2 |

Why the two rows differ, stated once: at N = 3 and above a majority makes split
brain arithmetically impossible and lets a *new* Main be granted a lease while
the old one is unreachable. At N = 2 there is no majority to be had, so the rule
is not "both or nothing" but **who may hold a lease at all**. In a pair, the
Main is the only device that can be a controller and the Mirror has no lease
authority; a grant needs a quorum that includes the Main. Losing the Mirror
therefore removes a screen and a replica, not a writer — and losing the Main
removes the only writer, which is why the pair records without control until it
comes back. One device sleeping can no longer stop the trainer, and the pair
still cannot produce two writers.

Rules:

1. **Quorum lost never stops the ride.** Recording, the workout clock and the
   local store continue on every device. Only peripheral writes stop, and the
   permit is allowed to expire rather than being re-granted elsewhere.
2. **No role change without quorum.** A Main without quorum keeps the session
   identity but is marked `no quorum`; it can neither grant a write permit nor
   admit a device. When quorum returns, the elected Main is granted a new fence
   and the next requested permit is granted without a new session, and the
   notice resolves on its own.
3. **Split brain is impossible, not unlikely.** From N = 3 no two partitions hold
   a majority. At N = 2 the argument is structural rather than arithmetic: the
   Mirror may not hold a permit and no permit can be granted without the Main
   in the quorum, so a split pair has one possible writer, not two. Either way
   an owner whose permit renewal fails stops writing within 200 ms (NFR-39).
   That is a rule, not a timeout heuristic.
4. **Cleaning up is not a crash.** A clean leave is explicit, is announced, and
   reconfigures N with the consent of a quorum of the old set. A crash, a network
   drop or a killed process never shrinks N.
5. **The pair is not a majority, and it does not need one (Q14, closed
   2026-12-04).** Two devices keep trainer control when the Mirror sleeps,
   backgrounds or leaves, because the Mirror was never in the write path. What
   two devices cannot do is replace a lost Main: at N = 2 there is no quorum to
   grant a permit to the survivor, so the session records without control until
   the Main returns or a third device joins. That is the operator's decision —
   availability of control over the pair's second member, not over the writer.

#### 8.7.3 Peripherals through the mesh

A peripheral has no independent life in the cluster: it exists while some member
physically holds it, and the mesh only publishes and routes it.

| Concept | Rule |
|---|---|
| **Inventory** | Every peripheral a member holds a live link to, with its peripheral ID, protocol, owner, capabilities and measured quality (CLU-15); replicated with the membership table and refreshed at least every 1 s |
| **Owner** | Exactly one member per peripheral; the only member with a radio link to it. Ownership is not transferable by election — it is claimed by connecting (CLU-18) |
| **Write permit** | Exactly one **active permit** per peripheral, held by the owner only while it writes (CLU-07). Nobody holds write authority while nothing is written: the owner requests a short permit for that peripheral from the cluster when it has something to write, the quorum grants it at the next fence, the owner writes while it is valid and releases it when it stops; validity is short (TTL 3 s) and renewed only while values change. The LEASES table shows the owner and its active permit. Without quorum there is no permit and no write — the session records only |
| **Write path, same device** | Intent → owner requests or renews its permit → owner writes → trainer acknowledges → acknowledgement lands in the shared state |
| **Write path, command from another member** | A control on any member → forwarded to the Main (an event for a one-shot action, a desired value for watts/mode/scale/gear) → owner writes under its valid permit at the current fence → acknowledgement back to the requester. The requester's control shows a spinner until that acknowledgement arrives and is not applied optimistically; still unacknowledged after ~5 s, the spinner stops, one quiet notice says the action was not applied, and the screen stays as it was (PLT-03). The owner refuses any write that does not carry the current fence |
| **Two claimants** | Both stop within 200 ms; the higher quorum-issued fence wins; the loser disconnects and becomes a reader; the conflict is logged (CLU-17) |
| **Owner leaves** | The peripheral leaves the inventory; another member that can reach it may claim and re-publish within 10 s; otherwise it is `lost`, its streams go stale and the notice names it (CLU-18) |

The permit, per peripheral:

| Field | Value | Rule |
|---|---|---|
| `peripheral` | peripheral ID | One permit per peripheral, not one per cluster |
| `holder` | device ID of the owner | The owner is the only writer; a permit is never granted to a non-owner |
| `fence` | integer, monotonic | Issued with the grant by the quorum; every command carries it; the owner rejects a stale one |
| `issued_at`, `expires_at` | Main's monotonic clock, replicated | Short TTL, 3 s; granted on demand and released when writing stops |
| `renewal` | only while values change | Requires a quorum acknowledgement; a renewal that cannot reach quorum is a failed renewal |
| on expiry | — | The owner stops issuing, stops accepting, and does not renew until it next has something to write |
| on a competing claim | — | Both stop within 200 ms; the higher fence wins; the loser becomes a reader and disconnects any control link it holds |

**Two shapes of change (CLU-08, CLU-10, 2026-12-29).** Everything one-shot —
stopping, `Next`, interval end, ride end, pause/resume — is an **event** of one
shape: a semantic action name (`skip interval`, `Next`, `stop`, `end ride`,
`pause`, `resume` — never a UI button id), a unique id and a `requested at`
timestamp in the shared state. The Main orders the event, applies it, advances
the state and marks it applied so that a re-sync never applies it twice; the
resulting state lands in the shared state. Each action request is its own event
and is applied exactly once; two devices requesting the same action are two
requests. Watts, mode, scale and gear are plain **desired values**, applied by
the device that owns the peripheral under a valid permit — there is no proposal
path and no Main-as-post-office for values.

Two invariants follow, and NFR-39 and NFR-48 measure them:

1. **One active permit per peripheral**, granted by a quorum with a monotonic
   fence.
2. **One radio writer per peripheral** — the owner — and the owner accepts
   writes only under a valid permit at the current fence.

They are separate guarantees on purpose. Write authority can move between
devices (a new permit fence) without the radio link moving, and the radio link
can move (ownership transfer) only by a device that can actually connect.

#### 8.7.4 What a late joiner receives

| Item | Content | Limit |
|---|---|---|
| Session | Ride ID, start time, state (running, paused, finished), elapsed and remaining | — |
| Plan | The adjusted plan object being executed, not the template file (WKT-10) | — |
| Position | Current interval index, repeat index, boundary times, last confirmed target | — |
| Inventory | Every peripheral with owner, controller, fence and measured quality | — |
| Metrics | The last 120 s at 1 Hz per replicated series, with `via <device>` where proxied | — |
| Roles | Membership table and session role per device | Render ≤ 2 s (NFR-42) |
| Events | Pending events and the ids of applied events, so a re-sync never applies one twice | — |

The snapshot is applied atomically. A joiner that cannot apply it discards it and
asks again rather than showing half a session, and it shows `joining` — not stale
numbers — until it is live (CLU-09).

**Drop rule (Q19/Q20, 2026-12-29).** A non-Main drops values it no longer
receives from the Main, and the Main drops values it received from the secondary
device; the overview states `reconnecting cluster`; device info (including Watt
and gear changes) is resynced through the CRDT document; `Skip` is not disabled
while the cluster reconnects — the control keeps its spinner and follows the
acknowledgement rule.

#### 8.7.5 Worked examples

| Situation | What happens |
|---|---|
| Wired TV (weight 6) against a phone on weak Wi-Fi owning a trainer link of 1 (2 + 1 = 3) | The TV leads, owns nothing, and routes a Start to the phone, which owns and controls the trainer and acknowledges in ≤ 400 ms (NFR-47). The TV won on weight, and the inventory still shows `trainer · ● · phone → phone` |
| Wired TV (6) against a phone on good Wi-Fi owning a trainer at 3 (4 + 3 = 7) | The phone leads — it is also owner and controller, the ordinary one-device case — and the TV is Mirrored. A TV is never preferred by class |
| Phone owns the trainer and the strap, both at 3, good Wi-Fi (4 + 3 = 7) | Phone is Main, owner and controller of both; the laptop mirrors and shows `trainer · ●●●`, `HR · ●●●` |
| The trainer's link drops from 3 to 1 while the phone leads | The bars fall to one, a `peripheral link` notice is raised, and the phone's weight drops by 2. If a challenger now leads by a point after 15 s, authority moves; the trainer stays owned by the phone, so nothing re-pairs and the workout continues at the same elapsed position |
| The leading laptop's Wi-Fi degrades so its reach falls 4 → 2 | Its weight falls below a challenger's; after the 15 s hysteresis the challenger takes a new session fence. The laptop becomes Mirrored within 200 ms, the plan and elapsed position continue, and the notice says who leads now |
| Main crashes mid-interval | Heartbeat misses reach three at ≈1.5 s, the survivors re-elect in ≤ 1 s, and the new Main continues the same plan at the same elapsed position under the same ride ID (NFR-37, NFR-38) |
| Two members call an election at once | The quorum grants one fence; the better-ranked call wins; the other is discarded and its caller waits for the cooldown |
| Every member's reach is marginal | `no eligible Main`: recording continues on all devices, no peripheral writes, warning notice. The first device back at reach 2 is elected without waiting for the cooldown |
| Laptop owns the trainer and crashes | The trainer leaves the inventory; if no member can reach it the peripheral is `lost`, its stream goes stale, the notice names it, and the session continues record-only (CLU-18) |
| Two devices connect to the trainer | Control permission is the arbiter: both stop within 200 ms, one owner and one controller remain, the loser becomes a reader, and the conflict is in the connection log (CLU-17) |
| Wired TV leads and its only owner leaves (Q22 = b, 2026-12-29) | Authority falls to the best remaining member that owns a peripheral (a second election with ownership as criterion 1); that member keeps authority while it is healthy — the weight election decides at session start and on failure, and a returning owner does not preempt |
| Every member has the same controls (Q18 = c, Q65 = a, 2026-12-29) | A control pressed on a non-Main is forwarded to the Main; it spins until the Main acknowledges, is never applied optimistically, and after ~5 s unacknowledged one quiet notice says the action was not applied and the screen stays as it was. There is no read-only mirror and no `Take over` — the cluster grants a handover itself and the user does not notice |


### 8.8 Switching control mode during the ride

The mode is not fixed for the ride (WKT-18). ERG holds a power target; SIM lets
the rider change resistance or gears. Both are legitimate mid-workout, and the
switch is one control, available at any point — inside a ramp, inside a steady
block, while paused, and while a notice is open.

| At the switch | What the system does | What the rider sees |
|---|---|---|
| **ERG → SIM** | One release: the ERG target stops being enforced, no further setpoint is written, and the trainer follows simulated resistance. **Any ride** — planned or free (WKT-26, operator decision 2026-12-23; planned rides included, amending 2026-12-24) — then writes its SIM gear through FTMS Target Resistance Level (`0x04`) when the trainer accepts gear writes — the remembered gear or the learned gear at or below the current ERG target, which is the free ride's manual watt target or the planned ride's momentary plan target at the switch (unknown → gear 2); `0x11` simulation parameters are not implemented (the v0.1 adapter writes `0x00`, `0x04`, `0x05` and `0x08`). The setpoint machine leaves `applied` for `idle` (§9.2). The switch resets the setpoint fault and its retry backoff (operator answer 2026-12-27): the fault of the target that was enforced is closed at the switch and its standing notice closes with it (NTC-01, §9.5) instead of standing on | The segmented control reads **SIM**; the target stays on screen as a **reference** line and the delta is still computed against it; the gear stepper shows the gear in force (`n / 9`, no label line — the same 44-px box as the ERG watt stepper) on either ride kind — on a planned ride it takes the band/footer slot the ScaleStepper holds in ERG; the intervention appears in the interval list |
| **SIM → ERG** | The target for the current segment — the plan's percentage applied to the effective FTP in force (WKT-19) — is written at the next write slot and held. If the write is not taken, the ordinary retry policy runs (§9.4) and a notice follows §9.7; the switch itself is never retried as a mode change. **A free ride has no plan target**: it writes its manual free-ride target instead (WKT-26, operator decision 2026-12-20). **On a record-only ride** (DEV-01 read-only trainer, DEV-05 no device — planned or free) the switch writes nothing: the plan target or manual free-ride target stays the displayed target, `enforcing` stays false and the setpoint machine stays `idle` (amending 2026-12-24) | The segmented control reads **ERG**; the target trace becomes the enforced target, labelled as enforced rather than as a reference; on a free ride the manual watt target is the enforced value. On a record-only ride the target stays visible and unenforced |

Rules:

1. **The clock does not notice.** The interval clock keeps running through the
   switch in both directions: it is not paused, not restarted and not re-based.
   A switch inside a ramp does not reset the ramp's elapsed position.
2. **The record does not notice.** No sample is dropped, no gap is written and
   the sample rate is unchanged. The switch is stored as an intervention with
   its timestamp and block index, the same shape as a pause or a `Next`.
3. **The setpoint is released, not abandoned.** ERG → SIM sends one explicit
   release, and the machine does not keep re-writing a target the trainer is no
   longer expected to hold; the selected SIM gear follows that release as its
   own command (WKT-26, on either ride kind). SIM → ERG re-enters `requested` at
   write 1 of a fresh ladder with the target for the moment (§9.4, operator
   answer 2026-12-27). **Record-only exception (amending 2026-12-24):** on a ride with no
   device (DEV-05) or a read-only trainer (DEV-01), neither direction writes;
   the setpoint machine stays `idle` and the switch is recorded as the mode
   change alone — the SIM gear is still selected and shown.
4. **Memory is what the workout started in.** The switch changes the ride, never
   the stored start mode (WKT-17): a workout that started in ERG and finished in
   SIM is remembered as ERG, and the next Start pre-selects ERG.
5. **Capability is checked, not assumed.** A trainer that does not expose the
   simulation control refuses SIM with the reason on screen and stays in ERG,
   and the refusal is recorded like any other control error. A planned ride
   **and a free ride** (WKT-26, operator decision 2026-12-20) on a read-only
   trainer (DEV-01) or with no device (DEV-05) can enter ERG as a record-only
   mode change — the plan's target, or the free ride's manual target, stays
   visible and nothing is written (amending 2026-12-24). The **gear write** on
   an ERG → SIM switch — a planned ride or a free ride — additionally needs the
   resistance target capability (DEV-08, amending 2026-12-23): without it the gear is still
   determined and displayed, nothing is written, and the switch gate remains
   the simulation capability.
6. **Nothing else changes.** The plan, its checksum, the segment list and the
   interval boundaries are untouched (§8.4); the switch is an intervention, not
   an edit.
7. **A switch is a fresh setpoint start, not a block boundary (operator answer
   2026-12-27).** The fault of the target that was enforced is closed at the
   switch and the retry ladder restarts: SIM → ERG commands the target at
   write 1 with the 0.5 s first retry, ERG → SIM clears the write count of the
   released target (§9.2, §9.4). The switch is no time segment and starts no
   interval, so the block-boundary rule of the reconnect ladder — the next
   control attempt due at once (DEV-07) — does not apply to it: the ladder
   keeps its attempt count and its due time.
8. **A switch while the trainer reconnects is accepted (operator answer
   2026-12-27).** Asked while the control device is disconnected and its
   reconnect ladder is running (DEV-07), the switch is never refused and
   nothing is written into the void: the ride moves to the requested mode at
   once and records its `ModeSwitch` row at the switch time and block index.
   The port write follows the reconnect: SIM → ERG leaves the target on the
   setpoint machine and the reconnect's own re-apply writes it once control is
   back (DEV-07), and ERG → SIM replays no release — a freshly reconnected
   trainer holds no target until one is written; the determined gear is
   remembered and shown.

### 8.9 Scaling the workout during the ride

A workout is a percentage plan, and scaling changes **the FTP it is ridden at**,
not the percentages (WKT-19). An interval programmed at 80 % FTP stays at 80 % in
the plan, in the preview and in the interval table; what moves is the wattage
that 80 % resolves to.

| Item | Rule |
|---|---|
| Control | The scale is a **stepper** on both ride screens (WKT-29): one group — `−` / value / `+`, label `SCALE`, the value an integer percentage (`100 %` = base FTP) — with the **recomputed target in watts** beside it and the live `effective FTP` in the target cell. It is available **at any time during a workout** — mid-block, between blocks and whenever the ride is running — and sets the scale for every target from that point on, **the current block included**. It is **reachable but inert while paused** (the DSN-14 sheet sits above it); `+` is disabled at **200 %** and `−` at **50 %** with the glyph dimmed and no error text (the WKT-08 shape); the control is **hidden on free rides** (no plan, no scale; the free ride's manual ERG watt target **and its SIM gear** have their own stepper, WKT-26). On the phone it sits in the band above the bottom bar (`16, 690`, 190 × 56; target at `218, 690`) and the ERG↔SIM switch moves into the screen header (`182, 4` header-local); on the laptop it sits in the screen header via the `ride-topbar` master (`1226, 4`). Wording on both clients: `SCALE`, integer value, `%`, `effective FTP` (2026-12-14) |
| Step | One press of `+` or `−` adds or removes **1 % of the start FTP** — `baseFTP / 100` watts — as an absolute increment |
| Arithmetic | `effectiveFTP = baseFTP × (1 + n/100)`, with `n = n₀ + d`: **`n₀`** is the stored start scale in 1 % steps (`n₀ = 0` at 100 %, written by the `L02` stepper and read-only on `03`, PLT-15), **`d`** the steps this ride has taken, **0 at Start**. Steps are **additive against the start value, never compounding**: `n = 2` is 102 % of base, not 101 % × 101 % |
| Range | `effectiveFTP` between **50 % and 200 % of the start FTP**, i.e. `n` from **−50 to +100**. **Settled 2026-12-04 (Q24 closed):** the operator confirmed this range and chose it knowingly, wider than the field's ±25 % on both sides (§14.1, §14.2). The bounds are **not an athlete setting** and there are no per-athlete bounds; the **stored start scale `n₀` is bounded by the same range** (2026-12-14). The control and the plan builder enforce the same bounds and refuse a value outside them with the nearest valid one (the WKT-08 shape) |
| Start value | **`n = n₀` and `effectiveFTP = baseFTP × (1 + n₀/100)` at Start.** `n₀` is the **stored start scale** the `L02` stepper writes and `03` shows read-only (PLT-15), default **100 %** (`n₀ = 0`), bounded by the Range row, surviving restart and carried into the next Start. **The steps the ride itself takes are per-ride**: `+`/`−` during the workout change `d` for this ride only and are **never written back** to the stored start scale, so the next workout starts from the stored value again (2026-12-14) |
| Targets | Every `% FTP` target and ramp endpoint is recomputed as `percentage × effectiveFTP` against the FTP the plan resolves (WKT-16) — **the block currently running included**, so a step changes its target at the next setpoint write. **Absolute-watt targets are not scaled** — they are absolute by definition — and the screen says so when a scaled workout contains one |
| Display | Both ride screens show **`effectiveFTP` live**, labelled `effective FTP`, not as the stored athlete FTP — the target cell on `04` and `L03` carries the line, as a label and not a seventh metric (LIVE-01, style guide §10), updating on every step (≤ 100 ms), and `04` shows the recomputed target in watts beside the stepper. The stored athlete FTP and every pre-start figure (WKT-09) keep the base value |
| ERG | The setpoint for the current target follows `effectiveFTP` at the next setpoint write, at most 1 s later (the WKT-11 cadence). Inside a ramp the ramp is re-based from its current position to the scaled endpoint; the setpoint never jumps to the end of the ramp |
| SIM | The displayed target, the delta and the graph change; **no setpoint is written**, because SIM enforces nothing (WKT-18, §8.8) |
| Graph and preview | The **gauge and the graph keep their existing form and geometry** — `04`'s gauge is 358 × 280 at `16, 80` and `L03`'s graph is 984 × 484 at `424, 88`, no new element added for the scale — while the **live target trace** and the remaining-work estimate re-render with the scaled watts within 100 ms (the WKT-10 budget). The template profile, the thumbnail, the plan's percentages and the executed plan's checksum do **not** change |
| Record | The ride stores `baseFTP`, the stored start scale `n₀`, the step count `n` (equivalently `effectiveFTP`) at every change with its ride-relative timestamp, and the watts actually ridden. The interval table stores the target watts each interval was executed at, so an interval that has already been completed keeps the watts it was ridden at and the ride re-reads without ambiguity months later |
| Interaction with an FTP change | A confirmed FTP edit (WKT-16) changes `baseFTP` from the next segment boundary and `n` carries over, so the effective value is recomputed on the new base; the two never fight over one target |
| Refused write (2026-12-21, review #280) | The scale step is the driver's **intent** and is committed and recorded at once (one `ScaleStep` row per tap; `targetW` shows the new target). The write goes to the device asynchronously; `writtenTargetW` stays the last acknowledged target until the ack arrives. A transient refusal keeps the intent, leaves `writtenTargetW` at the last acknowledged value and re-writes the identical target through the §9.4 ladder (backoff, `retrying → advisory`), with the existing notice; a permanent refusal shows `warned` and the previous target stays in force. A refused write never rolls the step back and never drops a tap; `pause`/`resume`/`next_block` answer the same way (state + intervention + snapshot before the ack). On the UI five fast taps are five `step_scale(±1)` intents in order with an optimistic scale overlay and a refusal shown in the reserved notice box without unmounting the ride |

**Worked example.** Base FTP 250 W, and the template's work interval is programmed
at 80 % FTP:

| Steps `n` | Effective FTP | The 80 % interval requires |
|---|---|---|
| 0 | 250.0 W | 200.0 W |
| 1 | 252.5 W | 202.0 W |
| 10 | 275.0 W | 220.0 W |

`250 × (1 + 10/100) = 275.0 W`, so the interval is `0.80 × 275.0 = 220.0 W`. A
compounding reading would give `250 × 1.01¹⁰ = 276.2 W` and 220.9 W — that is not
the model. Each press is **2.5 W, always**, because it is 1 % of the *start*
value, and the percentage in the plan never moves.

A ride that starts from a stored scale of **105 %** (`n₀ = 5`) begins at
`effectiveFTP = 250 × 1.05 = 262.5 W`, so the same 80 % interval requires
`0.80 × 262.5 = 210.0 W`; stepping back to 100 % mid-ride (`d = −5`) returns it
to 200.0 W, and the stored start scale stays 105 % for the next ride.

This is the field's convention in its arithmetic, not an invention: the workout's
percentages stay and one intensity value moves. The **start scale** is the one
part this document stores between rides (2026-12-14, PLT-15, §14.2); the steps
the ride itself takes last only for that ride (§14.1).

Scaling is not a pre-start adjustment of the plan: it does not rewrite the
adjusted plan object, its percentages, its checksum or the template, and it does
not replace the plan stored with the ride. The stored start scale is an athlete
setting (PLT-15, PLT-17); the ride's own steps are a per-ride FTP offset `d` with
its own trace, recorded so that a ride read back months later explains why the
watts do not match the file's percentages at the athlete's current FTP.

### 8.10 The planned list: what it is, and what it deliberately is not

**Operator decision, 2026-12-04: no calendar.** A calendar is too much for now,
so scheduling is exactly one surface — a **planned workouts list that starts
with today** — and nothing more. A week view, a month view, drag-and-drop and
periodisation are not deferred features with a place in the model; they are
absent, and adding one later is a new decision rather than an extension of this
one.

| Item | Rule |
|---|---|
| Source | Planned entries in the local store, each naming a template in the library and a date; optionally enriched from Intervals.icu when the operator turns that source on (below) |
| Window | **Today forward.** Every planned workout dated today or later appears; there is no past section and no fixed horizon — the list ends where the planned workouts end |
| Order | Date ascending with today first; entries on the same date keep a stable order so a refresh never reshuffles them |
| Entry | A preview thumbnail rendered from the same parsed template model the workout executes (WKT-03, WKT-05), with the workout's **duration** and estimated **work (kJ)** (WKT-09) |
| Open | **One tap** on an entry opens that preview with Start ready, with no intermediate screen; the pre-start adjustments (WKT-06, WKT-07) stay available on the preview, and Start begins the workout |
| Pre-selection | The list is what supplies PLT-15's pre-selected workout: the **first entry dated today**, or, when none is dated today, the **last workout ridden** (§8.6) |
| Absent, deliberately | Week view, month view, drag-and-drop, periodisation, calendar editing, recurring plans and plan generation (§10 keeps prescribing plans out of scope) |

**The Intervals.icu source, verified 2026-12-04.** Intervals.icu publishes
planned workouts as calendar events, and its public API documents a read
endpoint for them: `GET /api/v1/athlete/{id}/events`, with `oldest` and
`newest` required and optional `category` (use `WORKOUT`), `resolve=true` and
`ext` (`zwo`, `mrc`, `erg`, `fit`). Each returned event carries
`start_date_local`, `category`, `name`, `type`, `moving_time`,
`icu_training_load` and the structured `workout_doc` (`workout_file_base64`
when `ext` is given), so duration, load and a profile are available without a
second call. Sources: Intervals.icu, *Downloading planned workouts from the
API*, `forum.intervals.icu/t/downloading-planned-workouts-from-the-api/93737`
(guide, 13 March 2025) and *API access to Intervals.icu*,
`forum.intervals.icu/t/api-access-to-intervals-icu/609` (calendar endpoints
announced 13 April 2020), both read **2026-12-04**; the API index is
`intervals.icu/api-docs.html`. This is a read of planned workouts, not our
calendar: the client issues only `GET`, and creates, updates and deletes
nothing remotely.

- **Off by default and per destination** (PLT-11): no third-party call happens
  until the operator enables the source, and enabling it uses the same
  credential handling as SYNC-09.
- **Read-only and non-authoritative:** a remote entry is displayed and can be
  started; it is never written back, and editing or deleting a remote event is
  not a product action. A remote workout is previewed and ridden from its
  `workout_doc` through the same plan model as a native template, so it needs no
  file import, and the entry is cached locally so the list still renders with the
  service unreachable. A remote entry and a local entry for the same template and
  date are one row, not two.
- **Failure never empties the list:** an unreachable service, a rejected
  credential or a rate limit leaves every local planned workout visible and
  marks the source unavailable with the reason; the list does not fall back to
  blank and does not retry in a loop beyond the SYNC-06 backoff shape.
- **Turning the source off** removes the remote-sourced entries and keeps every
  local planned workout, every imported template and every ride.

### 8.11 The setup screen: permissions asked once, and explained

Written because permission prompts at first use are where a fitness app loses its
sensors — the athlete taps "Don't allow" to get on with the ride and the trainer is
never found again.

**Order.** The setup screen comes **before any operating-system dialog**. It states
in plain words what the app is about to ask for and what each permission buys on
the first ride; only then does the first system dialog appear.

**Shape.** One row per permission, each with a short purpose line and a
**checkbox**, so granting them all is a deliberate act rather than a chain of
popups:

| Row | What the explanation says |
|---|---|
| Bluetooth scan and connect | find and control the trainer, the pedals and the straps |
| Location, where the platform requires it for scanning | Android requires it for BLE discovery; the app does not record or use a position |
| Notifications | say that a ride is running and that the trainer dropped, with the screen off; and that cluster sync is running while the app is minimised |
| Background activity / battery-optimisation exemption | keep recording with the screen locked and keep cluster sync running while the app is minimised (PLT-22, CLU-21) |

**Behaviour.** Tapping a row raises that one system dialog; a granted row ticks;
a denied row says which feature stops working and offers the route into system
settings and a retry. The athlete may continue with fewer permissions — the screen
then states exactly what is disabled, and PLT-12's capability report carries the
same sentence into the app instead of failing at the first device call.

**Once.** The screen is a first-run step and is reachable again from settings; it
does not reappear on every start, and a permission revoked in the OS is reported
as a capability change rather than a silent failure.

### 8.12 The starter library: five sessions across four time slots

Shipped with the app (WKT-24) so the first run is not empty. Every session is
`% FTP`, includes its own warm-up and cool-down in the stated duration, and is an
ordinary template that can be adjusted before Start (WKT-06…WKT-10).

**The library is organised by time, not by name** (2026-12-06, WKT-27; amended 2026-12-22
for the Norwegian 4 × 4): four slots — 30, 60, 90, 120 minutes — each with at least one
session, and the 60-minute slot with two. The slot is a dose ceiling: a session's own
duration, warm-up and cool-down included, never exceeds its slot, and a protocol goes into
the smallest slot that holds it without cutting a documented part of it. The five sessions
cover five different stimuli rather than five flavours of one.

**The descriptions are functional, not promotional** (2026-12-04): at most seven
words, stating what the session does, with no evaluation and no encouragement —
"the one that hurts" and "barely work" are exactly the kind of wording that is
banned here.

| Slot | Name | Structure | Description (functional, ≤ 7 words) |
|---|---|---|---|
| **30** | **VO₂max 30/15** | 5 min warm-up 55→65 %, then 3 × (8 × [30 s at 125 %, 15 s at 60 %]) with 1.5 min at 55 % between sets, 4 min down at 50 % — 24 reps, 12 min at 125 % | "Short shorts that hold you near VO₂max." |
| **60** | **Norwegian 4 × 4** | 10 min warm-up 55→70 %, then 4 × 4 min at 110 % with 3 min at 55 % between, 3 min down at 50 % — 16 min at 110 %, 38 min total | "Four four-minute efforts with three minutes between." |
| **60** | **Over-Under 3 × 12** | 10 min warm-up 55→70 %, then 3 × 12 min of [1 min at 105 %, 1 min at 90 %] with 4 min at 60 % between sets, 6 min down at 50 % — 18 min over, 18 min under | "One minute over, one minute under." |
| **90** | **Sweet Spot 3 × 20** | 15 min warm-up 60→72 %, then 3 × 20 min at 90 % (88–92 %) with 5 min at 60 % between sets, 5 min down at 50 % — 60 min of sub-threshold work | "Three twenty-minute blocks at 90 % FTP." |
| **120** | **The Long Ride** | 15 min warm-up 55→65 %, 75 min at 65 % (63–68 %), 20 min at 80 % as a race-pace finish, 10 min down at 55 % | "Two hours easy, finishing at race pace." |

**Why these five.** The 30-minute slot carries short-short
intervals because 15 seconds "off" does not let VO₂ kinetics fall away, so twelve minutes
of work buys time near VO₂max that a steady effort cannot — Rønnestad's 30/15 group gained
8.7 ± 5.0 % VO₂max over ten weeks against 2.6 ± 5.2 % for effort-matched 5-minute
intervals (PubMed 24382021). Sixty minutes carries 36 minutes of over-under work, which
needs a real warm-up and cool-down that a 30-minute slot does not have. Ninety minutes is
the smallest session that holds three 20-minute sub-threshold blocks with a proper
warm-up — the 70.3 and Olympic race-pace dose. Two hours is the only one where duration
*is* the stimulus: 90 minutes easy plus a race-pace finish is what the polarized evidence
actually rewards (Stöggl & Sperlich, PubMed 23264537), and compressing it would delete the
endurance block while adding a second threshold session. The 60-minute slot carries a
second session because the Norwegian 4 × 4 is a VO₂max stimulus of its own, not a variant
of the over-under: four 4-minute bouts at 90–95 % HRmax (≈ 85–90 % VO₂max on the ACSM
scale Helgerud uses) with 3 minutes of active recovery are the long-interval format the
evidence supports for time near VO₂max (Helgerud, PubMed 17414804: +7.2 % absolute VO₂max
in eight weeks, three times a week, against no change at lactate threshold or 70 % HRmax;
the same protocol in heart-failure patients, PubMed 17548726; Buchheit & Laursen, PubMed
23539308, for the ~4-minute interval and the ≥ 3–4 minute submaximal recovery). It needs
38 minutes — 10 min warm-up, 4 × 4, 3 × 3 recovery, 3 min cool-down; Wisløff 2007 reports
"total exercise time = 38 minutes" — so the 30-minute slot cannot hold it, and cutting it
to 30 would drop the warm-up or the 3-minute recovery. The over-under stays because it is
the library's only threshold session and the 4 × 4 does not replace it. Recorded so the
library does not overclaim: the two classic 4 × 4 trials were treadmill running and
walking, not cycling, and in trained cyclists 4 × 8 min at 90 % HRpeak gained more VO₂peak
than 4 × 4 at 94 % HRpeak (Seiler, PubMed 21812820: 11.4 % vs 5.5 %) — a recognised
protocol, not a proven cycling gold standard, which is why the name and description carry
no evaluation.

One session per slot is the rule, with one exception: the 60-minute slot carries two,
because that is the slot where a second, genuinely different stimulus fits. With no
calendar and no plan builder in v1 the athlete picks by feel, and feel picks the familiar
session rather than the one the week needs; variants would add choice, not stimulus, which
is why the library does not grow further here. A small, fixed library also makes each
session a benchmark — identical duration and targets mean the fade in heart rate, cadence
and RPE is the progression signal, which is the only one left now that the app computes no
NP, IF or TSS (DATA-14).

Every session is built from repeat groups, so WKT-06's "whole blocks only" adjustment
works on them, and every one is rideable at the 200 W default, which is the point of
shipping them.

---

### 8.13 The Error reports screen: what killed the last launch, without a terminal

**Why it exists (PLT-25).** The v0.1.19 APK passed `scripts/apk_launch_test.py` T1–T6 yet died
on the operator's phone before the first frame with no visible error, no log access and a
release APK that `adb run-as` cannot read. A failure the athlete cannot see is a failure the
athlete cannot report. PLT-25 therefore makes the capture and its screen one product feature on
**every platform** (phone and laptop share the shell and the `ui/`).

**Capture — what leaves a report.** Every writer lands one small text file in
`<app-data-dir>/errors/` (on Android `Context.getDataDir()` = Tauri's `app_data_dir()`,
`/data/user/0/<pkg>/errors/`):

| file | written by | when |
|---|---|---|
| `launch.log` | Kotlin `SbApplication.onCreate` via `ErrorFiles.launchBreadcrumb`; the shared shell (`sb_shell_core::run`) appends the same line when this process's line is missing | every process start, one appended line `<epoch-ms> launch pid=<pid> version=<versionName>` — a death before any handler still leaves "the process started"; one line per process (a pid already in the file adds nothing), so the laptop, which has no Kotlin layer, leaves its line through the shell |
| `android-<epoch>-<thread>.txt` | Kotlin `SbApplication`'s `Thread.setDefaultUncaughtExceptionHandler` via `ErrorFiles.androidCrashReport` | any uncaught exception; the handler then delegates to the previous handler (never swallows) |
| `kotlin-init-<epoch>.txt` | `MainActivity.onCreate`'s `try/catch` around `super.onCreate` via `ErrorFiles.kotlinInitReport`, then the throwable is rethrown | a death before the first frame (the native library load fails / dlopen); the library is never loaded a second time |
| `rust-panic-<epoch>.txt` | `std::panic::set_hook` installed at the top of `sb_shell_core::run` | any Rust panic; the previous hook still runs; backtrace only when `RUST_BACKTRACE` is set |
| `start-error-<epoch>.txt` | the `Err` path of `sb_shell_core::run` in each app root, before `exit(1)`; and `record_boot_failure { failure }` when the app shell's `boot()` lands in the error state (the per-read deadline or a failed start read) | "StatsBiker could not start: …"; a failed start records the error message, the action (the pending read), the route, the version, the time and the boot phase trail (`js-boot-entry`, `core-ready`, each start read asked → answered/failed, `deadline-fired`, monotonic ms of the UI clock). A start that finished writes nothing |

The Android crash and Kotlin-init reports carry the exception class, message, full stack, thread
name, timestamp, `Build.MODEL`, `Build.VERSION.RELEASE`/`SDK_INT`, `Build.SUPPORTED_ABIS`,
`Os.sysconf(OsConstants._SC_PAGESIZE)` (the 16-KB page-size signal) and the app version. The Kotlin writer
never throws (every step wrapped — a broken capturer must not crash the app). The Rust hook
never panics; the data directory is resolved once in `setup` and held in a `OnceLock`, an unset
path is a silent no-op, and the hook is installed only in `run` — a normal test run writes no
report. **Cap:** at most 10 files and 256 KB in total in `errors/`, the oldest deleted first; the
reader applies the same ten-report / 256 KB cap. **Nothing leaves the device** and no report
carries a secret, credential or ride datum.

**Entry points.** (1) Diagnostics → row `Error reports · <count>`; (2) the startup-failure state
(a failed start shows the error, `Retry`, `Details` and `Error reports`); (3) Settings reaches it
through its Diagnostics entry in the `App` section (no second Settings entry). The screen's three commands
(`error_reports`, `clear_error_reports`, `export_error_reports`) read the `errors/` directory
through their own port and **do not wait for the store**, so the screen opens while
`Startup::Failed`; `record_boot_failure { failure }` writes the one failed-start report into the
same directory under the same caps, so the screen and the diagnostics export carry it.

**List, detail, actions.** Newest first: kind word — `Launch`, `Android crash`, `Rust panic` or
`Start error` (both the `start-error` and `kotlin-init` files read `Start error`; an unknown name
reads `Report`) — the time (`YYYY-MM-DD HH:MM`, 24-hour, device timezone; `Unknown time` when the
name carries none) and a one-line message (the report's `message:` line, else its first line,
collapsed and cut at 140 characters; the launch breadcrumb names its newest line — the start the
row's time already reads — not the oldest line the file still holds). The newest report is open by default; a row tap shows
**the full report text** in a selectable `<pre>`. One action row: **`Copy`** (the selected
report's text), **`Export`** (the selected report as one `.txt` through the existing save dialog
and atomic write), **`Export all`** (all reports as one `.txt`), **`Delete all`** (the shared
danger confirmation; only the confirmation calls `clear_error_reports`). The written state uses
the diagnostics written line (`Written <file> · <size> · <path>`). The **empty state** is honest:
`No error reports` with what would leave one. Nothing is uploaded.

**Diagnostics export.** `Export diagnostics` (JSON + text) carries an **`errors`** section: one
entry per report with `file_name`, `kind`, `timestamp_ms` and the verbatim `text` — the same
reports, same text one export hands us. With no report the diagnostics export is unchanged (no
`errors` entry, byte-stable).

**Layout (NFR-63, style guide).** One screen header (compact `ScreenHeaderPhone` `Error reports`
with back; wide the LaptopShell header — except opened from the startup-failure state, where no
LaptopShell exists and the screen draws its own `ScreenHeaderPhone` with back), one action row,
shared components only — no copies.
Compact stacks action row → report list → detail panel → status/error line; wide draws two columns
inside the LaptopShell (action row + list left, detail right). Every control clears the 44 px
target floor, no horizontal overflow, no clipped text at 390 / 600 / 768 / 1200 / 1440 / 1920 px.
The screen is a route of its own (`errorReports`); back returns to where it was entered from
(Diagnostics, Settings, or home when the failed start has no origin). From the startup-failure
state back returns to that failed-start view and does not re-run the start.

---

## 9. Failure handling in Race Mode: ERG setpoint and notices

Race Mode is the brief's name for workout execution with ERG enforcement
(WKT-11): the client holds the trainer lease, writes a target power, and the
trainer is expected to hold it. This section specifies what happens when the
trainer does not take the target over. It adds one control loop (the ERG
setpoint), one notice model and one reserved layout region. It does not change
the template model (§8.2), the preview-equals-execution checksum (§8.4) or the
ride record.

The design rule is one sentence: **no wrong number, no moved graph, no silent
failure.** Detection, retry and escalation are explicit states, and every notice
has a fixed place to live.

### 9.1 Terms

| Term | Meaning |
|---|---|
| Race Mode | Workout execution with ERG enforcement: the client holds the trainer's controller lease and writes each target power. |
| Control mode | What Start begins in and what ERG enforcement means: **ERG** or **SIM**. These are the only two values memory can hold (WKT-17). |
| Sim | Free/simulation control (DEV-08, WKT-18): the trainer follows simulated resistance and no target is enforced. The ride's resistance control is the gear `0..=9` (WKT-26; a planned ride and a free ride alike, amending 2026-12-24). It is a start mode when chosen at Start and reachable mid-workout through the switch (§8.8). |
| Setpoint | One target power for one segment, as written to the trainer. |
| Settling time | 6 s after a target write is acknowledged, or the end of the defined target ramp if that is later. |
| Disturbance | A setpoint fault that is permanent or survives the retry budget. A single failed write that a retry repairs is not a disturbance and raises no notice. |
| Recoverable | The fault is still recoverable: the device is `ready`, control permission is held, the fault class is not permanent and the trainer still answers (§9.7, C2). |
| Notice | The structured message about a disturbance: cause, phase, tone flag, **actionability**, its actions if it has any, and lifecycle. |
| Notice rail | The reserved layout region that hosts notices, present whether or not a notice exists (§9.6). |

**Mode memory (WKT-17, Q13 closed 2026-12-04) is written at Start, not at the
end.** The remembered value is exactly one of **ERG or SIM** — what the workout
began in. Nothing that happens after the first target write touches it: a
failure, a retry, a switch to SIM mid-workout (WKT-18) or a change of the ride's FTP
scale (WKT-19) are events inside the ride, and the next Start reads the mode
the previous ride *started* in. Because Start offers only those two modes and the
mid-workout switch writes no memory, the memory can hold nothing else (§11, Q13).

**Aim was removed on 2026-12-04.** It was never part of the operator's concept —
a mis-transcription — so it appears in no feature, no §9 state, no action slot
and no style-guide rule. The two control modes are ERG and SIM, and the
actionable notice offers **Pause (primary) and Sim**, nothing else.
`diverted (paused | sim)` in §9.2 names the two ways a notice can leave ERG: a
per-ride diversion, not a mode.

### 9.2 ERG setpoint state machine

The setpoint has eight states. A target is **applied** only when the write is
acknowledged *and* measured power is inside the band after settling;
acknowledgement alone is not application. That distinction is the whole point of
the requirement. The eighth state, `advisory`, is the "recoverable — no action"
case Q12 settled: the fault is still recoverable, so the notice informs and the
retry keeps running, and no action is offered at all.

```
                 target change
                      │
                      ▼
 idle ──────────▶ requested ──ack + inside band after settling──▶ applied
                      │                                            │
        permanent     │                                  D1 or D2 │
        error         ▼                                            ▼
                   warned ◀───── retries exhausted, C2 false ──  retrying
                      ▲                                        │  ▲
                      │ C2 turns false (in-place escalation)   │  │ success
                      │                                        ▼  │
                  advisory ◀───── retries exhausted, C2 true ─(retry)
                      │
      no action group │  a retry applied and held, or restoration (§9.8)
                      ▼
                   resolved

  warned ──user action──▶ diverted (paused | sim) ──resume / new segment──▶ requested
```

| State | Meaning | Entered from | Leaves to |
|---|---|---|---|
| `idle` | No ERG target is being enforced: before Start, in SIM, or after the ride ends. | — | `requested` on the first target or on resume |
| `requested` | Target written; waiting for acknowledgement (at most 2 s) and then for the settling window (6 s). One command in flight only. | `idle`, `applied` (new target), `diverted` (resume) | `applied` once acknowledged and inside the band after settling; `retrying` on a transient error; `warned` on a permanent error |
| `applied` | Acknowledged and measured power inside the band after settling. | `requested`, `retrying` | `drift` on D1 or D2; `requested` at the next target |
| `drift` | The detection rule has fired on an applied target. No notice yet. | `applied` | `retrying` for a transient fault; `warned` for a permanent fault |
| `retrying` | Attempt *n* of 3 in progress; the athlete sees no notice. | `drift` | `applied` on success (silent close); `advisory` when the budget is exhausted and C2 still holds; `warned` when it is exhausted and C2 does not |
| `advisory` | **Recoverable — no action.** The notice is raised, no action is offered, and the retry path stays open at a slow cadence (§9.4). | `retrying` (C2 true) | `resolved` when a retry is applied and held, or restoration completes (§9.8); `warned` when C2 turns false |
| `warned` | **Not recoverable.** Notice raised with the two actions; retries stopped; waiting for an action or restoration. | `retrying`, `requested` (permanent error), `advisory` (escalation) | `diverted` on an action; `resolved` on automatic acknowledgement |
| `diverted` | Pause or Sim chosen; notice remains until resolved. | `warned` | `idle` on Sim; `requested` on resume in ERG; `resolved` at ride end |
| `resolved` | Notice acknowledged and closed. | `advisory`, `warned`, `diverted` | `idle` or `requested`, according to the active mode |

Transition rules:

1. A new target replaces any pending target; the machine restarts at
   `requested` and the retry count resets. Only the latest target is ever
   applied (§7.2).
2. Pause freezes the machine and stops the retry clock; resume re-enters
   `requested` with the same target. `Next` (WKT-12) behaves like a new
   target.
3. A link loss suspends the machine in `drift`, `retrying` or `advisory` and
   hands recovery to DEV-07. On `ready`, the retry count resets and the last
   target is re-applied through `requested`.
4. `advisory` and `warned` are the **same fault at two actionabilities**, not two
   faults: a notice raised in `advisory` escalates to `warned` in place when C2
   turns false — same `notice_id`, same phase, same tone decision already taken —
   and the two slots appear without the notice being re-raised or re-toned.
   Nothing but C2 decides which of the two a fault enters (§9.7).
5. Ride end closes the machine. An open notice is recorded as unresolved; no
   notice can outlive its ride.
6. Failure handling never alters the executed plan: the segment list, targets
   and checksum are exactly those previewed (§8.4). Pauses, mode changes and
   advancing with `Next` are recorded as interventions, as WKT-12 requires.

### 9.3 What counts as "not taken over"

Detection uses the resolved power source (DEV-04), 1 s samples, median values to
reject single-sample spikes, and two rules. The band is
`B = max(10 W, 5% of target)`.

| Rule | Name | Condition | Fault code |
|---|---|---|---|
| D1 | Steady deviation | From the end of the settling time, the median measured power over a rolling 5 s window differs from the target by more than `B`, with cadence inside the configured cadence window for at least 80% of that window. | `deviation` |
| D2 | Accepted write, no response | For a write that changes the target by at least 15 W: 10 s after acknowledgement, the median power over the last 5 s differs from the median over the 5 s before the write by less than 5 W. The trainer said yes and did nothing. | `no_response` |

D2 is evaluated first for target changes and catches the case the requirement
names — the ERG target is accepted but resistance does not change. D1 covers a
target that was applied and then drifted (wheel slip, heat, a trainer leaving
ERG on its own).

Neither rule fires, and no fault is recorded, when any of these hold:

- cadence is below the low bound of the configured cadence window (the athlete
  stopped or is spinning down);
- the target is still inside its settling time;
- the target is 0 W, the workout is paused, or the mode is SIM;
- the trainer reports an explicit device fault;
- the resolved power source is stale (LIVE-06).

A fault clears only after 5 s back inside the band (hysteresis). A cleared fault
does not reopen a notice that was already acknowledged.

Fault classification decides the path:

| Fault code | Signature | Class | Retry |
|---|---|---|---|
| `deviation` | D1 | transient | yes |
| `no_response` | D2 | transient | yes |
| `write_timeout` | No response or indication within 2 s | transient | yes |
| `operation_failed` | FTMS response `0x03` | transient | yes |
| `link_lost` | GATT disconnect or ANT+ channel loss | transient, delegated to DEV-07 | resume after `ready` |
| `unsupported` | FTMS response `0x01` | permanent | no |
| `invalid_parameter` | FTMS response `0x02`, or target outside the advertised range | permanent | no |
| `not_permitted` | FTMS response `0x04`, control permission lost | permanent until re-acquired | no blind retry; one re-request per DEV-07 |
| `device_fault` | Trainer-reported fault or over-temperature | permanent for the session | no |

### 9.4 Retry policy

| Parameter | Value |
|---|---|
| Initial write | One per target change |
| Response timeout | 2 s per write, as NFR-05 |
| Backoff | **Exponential, doubling from 0.5 s: 0.5, 1, 2, 4, 8 s**, then **15 s** for every further attempt — the cap, not a fixed cadence |
| Attempts per target | **6 writes**: the initial write plus five retries, one in flight at a time |
| Escalation point | After the fifth retry (write 6) fails — ≈15.5 s of backoff and ≤ 28 s wall clock from the first fault decision: C2 false → `warned` (two actions), C2 true → `advisory` (no action) with the retry continuing |
| Value re-written | The identical target; no ramp restart, no smoothing reset |
| Advisory cadence | While `advisory`, further retries continue at the 15 s cap, one write in flight; a write that is applied and held closes the notice silently (ERG-01), and a re-write that fails does not change the notice |
| Budget | At most 28 s from the first fault decision to the notice: 15.5 s of backoff plus six 2 s write timeouts |
| Permanent faults | No retry; `warned` on first observation (a permanent fault is never recoverable, §9.7) |
| Reconnect | Counter resets; DEV-07 re-applies the last target |
| Logging | Every attempt with time, target, acknowledgement or error, and outcome (ERG-04) |

Retries are deliberately silent. A 1 s hiccup must not make the graph flicker or
push a notice at an athlete mid-interval; the operator's own criteria require a
silent success case (ERG-01). Silence is bounded: six writes, five doublings and
28 s, and then the notice is mandatory. The ladder is why the first repair is
cheap — a transient write timeout is usually gone at 0.5 s — while a fault that
survives every doubling still reaches the athlete in under half a minute. A retry
never changes the target, never pauses the clock and never writes a gap.

**Why the retry outlives the announcement in the recoverable case.** The operator's
decision (Q12, 2026-12-04) is that a fault which is still recoverable gets no
action at all — only the notice and the retry. That is only coherent if the retry
is still running when the notice appears, so `advisory` is not a terminal state:
the notice states the truth (target not being followed), the 15 s-capped cadence keeps
trying, and the athlete is asked to decide nothing while there is nothing to
decide. The moment the trainer stops answering or the fault turns permanent, C2
is false, the notice escalates in place to `warned` and the two actions appear
(§9.7).

### 9.5 Notice model

| Field | Content |
|---|---|
| `notice_id` | Stable, unique within the ride; preserved across escalation |
| `severity` | `warning` in v1; one level, no colour-only distinction |
| `cause` | Fault code from §9.3, or the source that stopped sending (sensor stale) |
| `phase` | `warmup` or `after_first_interval`, evaluated when raised and frozen for the life of the notice |
| `tone` | True iff `phase = warmup` and audio is enabled |
| `actionability` | `recoverable` (**no action**) or `not_recoverable` (**two actions**), set from C2 when raised and re-evaluated on every device state change (§9.7) |
| `primary_action`, `secondary_action` | Only when `actionability = not_recoverable`, and only the actions that do something in the control mode (NTC-04): `pause` then `sim` in ERG; `pause` alone in SIM (`secondary_action` empty — Sim in SIM would be the no-op) — that order is emphasis, and the slots never move. When `actionability = recoverable` both are empty and **no action group is rendered**. |
| `target_w`, `measured_w`, `attempts` | The numbers shown to the athlete |
| `block_index` | Segment executing when the fault was decided |
| `raised_at`, `escalated_at`, `acknowledged_at`, `acknowledged_by` | Ride-relative timestamps; `escalated_at` is set when a recoverable notice turns not recoverable; `acknowledged_by` is `athlete` or `system` |
| `state` | `raised`, `escalated`, `acknowledged`, `resolved` |
| `expires_at` | `raised_at + 8 s` — the announcement deadline, fixed when the notice is raised; no tap, dialog or setting moves it |
| `announcement` | `visible` or `cleared automatically`; the latter is written to the ride log when the cooldown ends the announcement, and the record itself stays open until its condition clears |

Text rules: one sentence of cause, the target and measured power, the attempt
count, and — **only when the notice is actionable** — the actions the notice
actually offers, which are the ones that do something in the current control
mode (NTC-04): `Choose Pause or Sim.` in ERG, `Choose Pause.` in SIM. A
recoverable notice says what is true and that the system is still retrying; it
names no action, because it offers none. No toast, no sheet; the app's only
covering surface is the notice dialog (NTC-02). The notice is two lines at
default text size and wraps inside the notice's line at larger sizes.

Lifecycle: `raised` → `escalated` when a recoverable fault stops being
recoverable (same notice, actions appear, nothing re-toned) → `acknowledged` when
the athlete activates an action or the system acknowledges on restoration →
`resolved` when the mode change is in effect or the target is confirmed. A notice
raised as `not_recoverable` skips `escalated`. Choosing an action acknowledges
the notice but does not close it; the rail keeps showing the chosen mode until
the fault clears or the ride ends. Automatic acknowledgement on restoration
closes a notice directly from either state (§9.8), whether or not its announcement
is still on screen.

**The announcement is not the notice.** At `expires_at` the announcement clears
itself — 8 s after it was raised, without a tap, on both clients, at every
severity — and the record carries `cleared automatically` in the ride log. The
notice itself is not dismissed with it: it still resolves when the condition
clears (§9.8). Dismissal by cooldown hides nothing, because a fault that is still
present is carried by the **standing state** — the laptop's reserved rail and the
phone's status row on the live screen — which has no cooldown, no action slots and
no tone, and is removed only when the condition clears or the ride ends. Tapping
the standing state opens the announcement again as a new occurrence with its own
8 s, which is how the notice's action slots return after the announcement has
cleared.

### 9.6 The notice rail

The rail is a fixed layout slot, allocated at layout time, never created on
demand:

| Client and layout | Position | Reserved height |
|---|---|---|
| App, workout mode, portrait | **Status row** — full-width band between the value row and the control bar; notices use the gauge icon and dialog (NTC-02) | 64 pt |
| App, workout mode, landscape | **Status row** — full-width band below the value row; notices use the icon and dialog | 56 pt |
| Laptop, live workout layout | Full-width band at the top of the chart panel, above the plot area | 56 px |

Rules:

1. The slot exists when no notice is present and is not reclaimed. Empty space
   is the price of a stable graph.
2. Height depends only on layout and the accessibility text-size setting, never
   on notice text, cause or action labels. A text-size change is a layout
   change; a notice is not.
3. Content is clipped or wrapped inside the rail. It never overlays the value
   row or the chart.
4. One notice is visible at a time. Further notices queue behind a count badge
   inside the rail; they do not stack, scroll the page or open a panel.
5. No toast, snackbar or sheet may carry a §9 notice on either client; the app's
   dialog is the only surface allowed to cover the screen (NTC-02).
6. Resolution leaves the same empty slot at the same height.

NFR-27 makes this testable: identical bounding boxes and zero layout shift in the
value row and the chart plot area across the five rail states, including the
recoverable notice that carries no action group.

**Standing state, not a notice.** The slot is also where a condition stands
after its announcement has cleared: the same record keeps a row in the reserved
box — no cooldown, no action slots, no tone — and the row is removed only when
the condition clears or the ride ends. On the laptop that row is the rail; on the
app it is the status row, and tapping it opens a fresh announcement with its own
8 s (NTC-01, NTC-02).

### 9.7 Actions: none while the fault is recoverable

The operator settled the no-action rule (Q12, 2026-12-04). The actionable state
offers the actions that do something in the current control mode (NTC-04,
2026-12-29), and **Pause is the primary one** — it is the only action that
stops the workout clock:

> While the ERG fault is still recoverable there is **no action at all** — only
> the notice and the retry. **Pause (primary) and Sim** appear only when the
> fault is **not recoverable** — and only in ERG: in SIM the notice offers
> **Pause alone**, because Sim would be the no-op.

Two predicates decide what the athlete is offered. C2 alone decides whether there
are actions; C1 survives only as the tone condition.

| Condition | Definition |
|---|---|
| **C1 — first interval not reached** | The workout clock is before the start of the first work segment: the active segment is warm-up, or no work segment has begun. A template with no warm-up makes C1 false from Start. C1 is frozen for the life of the notice. It sets `phase` and therefore the tone (§9.5); it does not influence emphasis. |
| **C2 — fault recoverable** | The device is `ready`, control permission is held, and the fault class is not permanent (§9.3). The trainer still answers, so the retry path can be reopened. C2 is re-evaluated on every device state change. |

| C2 (recoverable) | Notice state | Actions offered | Emphasis |
|---|---|---|---|
| true | `advisory` — **recoverable, no action** | **none** — no action group is rendered; the notice text and the 15 s-capped retry are the whole response | — |
| false, ERG | `warned` — **not recoverable** | Pause, Sim in the two fixed slots | **Pause primary**, Sim secondary |
| false, SIM | `warned` — **not recoverable** | Pause alone in the one fixed slot (Sim would be the no-op and is not offered) | **Pause primary** |

Consequences, stated so they are not read as omissions:

1. **Pause is primary because it is the only action that stops the clock.** Sim
   hands resistance back to the rider and keeps the clock running; Pause stops
   it and keeps the ride. In ERG both stay on offer — the rider chooses between
   stopping the session and finishing it in free/simulation; in SIM Sim would
   be a no-op, so the notice offers Pause alone (NTC-04).
2. **C1 does not change emphasis, only the tone.** A warm-up notice may still
   sound a tone (NTC-03); that is its whole remaining effect on the notice.
3. **Escalation is in place.** A notice raised in `advisory` that loses C2 (the
   link drops, permission is lost, the error is reclassified permanent) becomes
   actionable without being re-raised or re-toned: same `notice_id`, same phase,
   same frozen tone decision, and the two slots appear (§9.2 rule 4).
4. **The rail never grows a group it does not have to.** The recoverable notice
   renders text only, inside the same reserved height; the action group appears
   when the state changes and the value row and chart still do not move (NFR-27,
   NFR-30).

| Action | Clock | ERG | Target display | Ride |
|---|---|---|---|---|
| Pause | Stops; resumes where it stopped | Steps the ERG target down to 20 % of the current watts; resume restores the full target (LIVE-12) | Target remains, marked paused | Recording continues |
| Sim | Continues | ERG off; free/simulation control (DEV-08, WKT-18) — one release, no further setpoint | Target shown as a reference, not enforced | Recording continues |

Each action is one click, with no confirmation dialog: the athlete is mid-ride.
Each is recorded as an intervention with timestamp and block index, and neither
ends the ride (ACT-02, WKT-12).

**Fixed action slots.** Whenever a notice is actionable, the actions its
control mode offers are present, in the same slots, in the same order: two in
ERG (`pause`, `sim`), one in SIM (`pause`). Only the emphasis changes, never the
position, and a notice that is not actionable renders no slots at all.

| Slot | Action | Order | Size | Emphasis (when actionable) |
|---|---|---|---|---|
| 1 | Pause | First | Equal to the other slot (full width in SIM) | `primary` |
| 2 | Sim (ERG only) | Second | Equal | `secondary` |

1. The slots are allocated when the layout is built, not when C2 is evaluated.
   The notice re-uses the same slots for every actionable state it passes
   through, including the escalation from `advisory`. A control-mode change
   moves the slot list with the mode on the same notice: SIM → ERG adds the Sim
   slot, ERG → SIM withdraws it, with no reorder, no re-raise and no second
   escalation entry.
2. A state change writes only the resolved theme variant for each slot. It does
   not reorder, insert, remove or resize a button, and it never changes the
   action group's width.
3. No screen, component or platform style may hard-code primary emphasis.
   Emphasis is resolved from the theme's `notice.action.primary` and
   `notice.action.secondary` tokens; a screen that styles a primary button
   outside the theme fails review and the UI test.
4. Emphasis is not colour alone (NFR-23): the variant may change weight, border
   or fill, and the label never changes.
5. The action group sits inside the rail (§9.6). A state change changes nothing
   outside it: the value row and the chart plot area keep their bounding boxes.

### 9.8 Automatic acknowledgement on restoration

Restoration is a sequence, not a single event:

| Step | Condition | Budget |
|---|---|---|
| 1 | Device reaches `ready` | — |
| 2 | Control permission re-acquired (DEV-07) | ≤ 10 s, per NFR-03 |
| 3 | Last target re-applied through `requested` → `applied` | ≤ 2 s after `ready` |
| 4 | Measured power inside the band for 5 s | 5 s |
| 5 | Notice acknowledged and resolved, no click | ≤ 2 s after step 4 |

Rules:

1. Acknowledgement is automatic only when all five steps hold. A reconnected
   trainer that still ignores the target is not "restored", and the standing state
   stays.
2. `acknowledged_by = system` and both timestamps are written to the ride; the
   tone stops at acknowledgement.
3. If the athlete chose Pause, the notice clears but the workout stays paused.
   Automatic acknowledgement never resumes a paused workout.
4. If the athlete chose Sim, or switched to SIM mid-workout (WKT-18), the notice
   clears but the mode is not switched back to ERG. Automatic acknowledgement is
   not an undo.
5. If the notice was raised for a permanent fault, restoration alone does not
   acknowledge it; the target must actually be re-applied and held.
6. **A recoverable notice needs no click to clear, and no action to exist.**
   Because `advisory` offers no action, its only exits are the ones in the table:
   a retry that is applied and held (§9.4), or restoration of the sequence above —
   plus the 8 s cooldown, which ends the announcement but not the notice (NTC-01).
   A target that is applied by the 15 s-capped retry closes the notice as a silent
   resolution under ERG-01, and the same 5 s in-band confirmation applies.

### 9.9 Worked examples

| Situation | Detection and retry | Notice |
|---|---|---|
| Warm-up, one write timeout, retry applies at 0.5 s | No fault decision; logged as a failed write and a successful retry | None |
| Second interval at 220 W, trainer acknowledges writes but power stays at 150 W | D2 at 10 s (`no_response`); six writes on the 0.5, 1, 2, 4, 8 s ladder, all unchanged. The device is `ready` and control is held, so C2 is true | **Recoverable — no action**: warning, no tone, target and measured power stated, retry continues at the 15 s cap. If the trainer later stops answering, C2 turns false, the same notice escalates in place and Pause and Sim appear with Pause emphasised |
| Warm-up ramp to 140 W, trainer drops the link mid-ramp | `link_lost`; DEV-07 reconnects and re-applies on `ready` | Warning with tone if still in warm-up; the fault is not recoverable while the link is down, so the actions are offered, and if re-application holds the notice is acknowledged by system |
| Trainer answers `0x01` (unsupported) for a target above its range | Permanent fault, no retry; C2 false from the first observation | Warning with the two actions, Pause primary; no blind retry, and the fault is recorded with its code |

### 9.10 Traceability

| Clause | Features | NFRs |
|---|---|---|
| State machine and retry policy | ERG-01, ERG-04 | NFR-05, NFR-28 |
| Detection and fault classification | ERG-02 | NFR-04, NFR-06 |
| Notice model and tone | NTC-01, NTC-03 | NFR-23, NFR-29 |
| Reserved notice rail | NTC-02 | NFR-27 |
| Actionability (none vs the mode's action slots: Pause, Sim in ERG; Pause in SIM) and escalation | NTC-01, NTC-04, ACT-01 | NFR-27, NFR-30 |
| Action routing and semantics | ACT-01, ACT-02 | NFR-21 |
| Fixed action slots and theme-driven emphasis | NTC-04 | NFR-30 |
| Automatic acknowledgement | ERG-03 | NFR-03, NFR-28 |
| Mid-workout ERG↔SIM switch (§8.8) | WKT-18 | NFR-58 |
| Mid-workout scaling (§8.9) | WKT-19 | NFR-59 |
| Established implementations for consensus and replication (§13) | PLT-20 | NFR-60 |

Adjacent contracts: DEV-07 supplies reconnection and re-application, DEV-08 and
WKT-18 the mode switch (§8.8), WKT-19 the scaling (§8.9), WKT-11 the ERG
execution policy, WKT-12 the intervention record, LIVE-06 staleness and PLT-03
parity.

---

## 10. Explicitly out of scope

| Out of scope | Why |
|---|---|
| **Maps** | The product's subject is the time series, not geography; a map adds a tile pipeline and a rendering stack with no analytical value. |
| **Routes** | Route files, elevation profiles and course following turn the product into a navigation tool and pull the roadmap toward content. |
| **Virtual worlds and 3D** | Content-heavy, capital-intensive, and orthogonal to graphs; competing here would produce a worse Zwift and no better data product. |
| **Social features** | Feeds, clubs, kudos and leaderboards need network effects and other people's data, both of which conflict with a single-user self-hosted system. |
| **Racing and events** | Requires live multiplayer infrastructure, anti-cheat and a community; none of it improves device robustness or analysis. |
| **Training-plan generation and coaching** | The athlete may import plans and execute workouts; prescribing them is a different product with different evidence standards. |
| **Multi-sport recording** | Running, swimming and rowing have different data models; v1 is a cycling trainer product. |
| **Payments, accounts, multi-tenant hosting** | Single-user self-hosted by design; adding tenancy changes the security and data model for no v1 benefit. |

Sync to services that happen to have maps (Strava, Garmin) is in scope; building
maps is not.

---

## 11. Open questions

These are decisions for the operator, not gaps in the analysis. Each states the
options, the consequence and a recommendation where the research supports one.

**Answered on 2026-12-04:** Q5, Q7, Q9, Q12, Q13, Q14 and Q24 are closed. They stay
below as one line each with the decision, so the history of the argument is
visible instead of deleted; the rest are still open, and a closed question is
never reopened by a later reading of its paragraph — the decision line governs.
**Answered on 2026-12-29:** Q15–Q23 are closed (the cluster-session decisions,
each with its decision line; also recorded in `docs/planning/cluster-session-questions.md`).

**Q1. Is the server the system of record, or a peer replica? — CLOSED 2026-12-04.**
Decision: **there is no server.** Every device holds a complete replica (PLT-06),
paired devices converge with each other (CLU-20…CLU-23), and "saved" means
locally finalised — a ride is complete the moment it ends, whether or not another
device has seen it. Convergence is last-writer-wins per value on a **hybrid
logical clock** with a deterministic device-ID tie-break, because without a server
there is no clock authority to appeal to; rides are append-only and never merged,
and deletions travel as tombstones. The self-hosted Docker stack, the server
discovery and the API authentication requirement are removed with this answer
(PLT-06…PLT-08, NFR-25).

**Q2. Which sync target is first, and in which direction? — CLOSED 2026-12-04.**
Decision: **Intervals.icu only.** The operator will work with Intervals.icu first
and treats every other destination as deprioritised: Garmin activity import, Strava upload
and structured-workout import stay recorded as `could` (SYNC-10, SYNC-11, SYNC-17) and
land in **v0.4 — Connect** with the rest of the sync work, not in Ride or History.
Upload of finished rides is the direction for the athlete's own data;
athlete values come back only when the operator enables it (SYNC-15).

**Q3. Which template formats must be importable? — CLOSED 2026-12-04, re-affirmed 2026-12-07.**
Decision: **the native format, plus structured workouts imported from Intervals.icu and Garmin**
(SYNC-17). ZWO, ERG and MRC are **not** importable and there is **no in-app editor**: WKT-14 and
WKT-15 were deleted with their stories on 2026-12-07, because workouts are the shipped defaults or
come from those two services and nothing in the app writes a template back to the folder. The
library is fed by the native format, by structured-workout import, and, when enabled, by planned
workouts from Intervals.icu (WKT-20).

**Q4. How do templates reach the laptop client? — CLOSED 2026-12-04.**
Decision: **through the replication, not through a folder that one device owns.**
Templates and planned workouts are records in the store every device holds
(CLU-20) and arrive by convergence (CLU-21); there is no server folder to be the
single source, and no file-sync tool is part of the contract. A local folder may
still be *imported* as a convenience, but it is an import, not a second truth.

**Q5. What is the canonical on-disk ride format? — CLOSED 2026-12-04.** Decision: **the native append-only log is the canonical ride record and FIT is export only** — reading (a); encoded in DATA-01, DATA-05 and DATA-11, so no stored ride is ever read back from an export.

**Q6. Single athlete forever, or a household? — CLOSED 2026-12-04.**
Decision: **one athlete.** There is no account, no household and no tenant, so nothing
in v1 carries an athlete switch. The record schema still names the athlete, so a second
one would be additive rather than a migration — but no feature, screen or query is built
for it now.

**Q7. How does the laptop client get BLE and ANT+? — CLOSED 2026-12-04.** Decision: **the UI has nothing to do with BLE — device access sits behind a port and BLE/ANT+ live only in adapters, with the laptop's BLE path a bridge adapter behind the same port** (PLT-18, NFR-56); that boundary is what lets a browser UI be a full mesh member, so native shell versus browser remains a build choice that changes no requirement.

**Q8. Authentication: built-in or delegated? — CLOSED 2026-12-04, dissolved.** Decision:
**there is no authentication**, because with the server removed there is nothing to log
in to (Q1). Access control is **device pairing** (PLT-07, PLT-08, CLU-22): a device is
trusted after pairing and unknown devices cannot replicate. Neither built-in passwords
nor delegated SSO is built, and none may be added as a "fix" later without a decision.

**Q9. Is ANT+ part of the first scope or a later minor? — CLOSED 2026-12-04.** Decision: **low priority and kept in view — not in v1, designed for now, not dropped**; DEV-03 becomes an adapter behind the device port (PLT-18, §7.3), so it costs no v1 scope and needs no UI change when it arrives. **The priority and the version recorded in this answer are superseded:** DEV-03 is `could` — the operator has no ANT+ stick — and left `v0.3 — Every trainer` for **`Backlog` on 2026-12-12** (§3), so it commits to no release; the mechanism and the not-dropped reading stand (§7.3).

**Q10. Does a stored calibration offset get applied automatically? — CLOSED 2026-12-04, withdrawn.**
Decision: **calibration is not part of the product at all.** No spin-down, no stored
offset, no correction of recorded power, no display of a calibration state — the
operator handles the trainer's calibration outside the app and this will not change.
DEV-09 is withdrawn, ERG has no calibration precondition, and the connection log's
calibration field goes with it.

**Q11. Who owns trainer control when both clients are open? — CLOSED 2026-12-04.**
Decision: **the client that started the current workout holds the lease** until it
releases, disconnects or loses the link, with a visible handover control; in a cluster
the election decides instead (CLU-04, CLU-11) and the Main holds it. Only the manual
override remains open, and that is Q16.

**Q12. The second condition behind "Pause is primary" — CLOSED 2026-12-04.** Decision: **while the ERG fault is still recoverable there is no action at all — only the notice and the retry; Pause and Sim appear only when the fault is not recoverable, with Pause primary and Sim secondary.** The notice model therefore carries a distinct `recoverable — no action` state (`advisory`, §9.2, §9.5), and §9.7, ACT-01, NTC-01, NTC-04, NFR-27 and NFR-30 are written to it; the actionable state carries two slots, **Pause primary and Sim secondary**.

**Q13. Mode memory — CLOSED 2026-12-04, corrected 2026-12-04.** Decision: **the remembered mode is exactly one of ERG or SIM, and it is saved at Start, not at the end — a later failure, a fallback to Sim or a mid-workout switch to SIM does not change what is remembered**; a switch is a per-ride event and never a mode-memory write (WKT-18), so memory is what the workout started in. A third, non-controlling view does not exist: it was a mis-transcription, and the actionable notice offers **Pause (primary) and Sim**. Encoded in WKT-17, §8.8 and §9.1, and the two-mode memory is what PLT-15 pre-selects.

**Q14. Quorum with exactly two devices — CLOSED 2026-12-04.** Decision: **the two-device quorum is Main + Mirror and quorum semantics start at three devices** — only the Main participates in a pair, so a Mirror that sleeps, backgrounds or leaves never costs the Main its control, while a lost Main at N = 2 records without control until it returns; from N = 3 the majority rule `floor(N/2)+1` applies (§8.7.2, CLU-06, NFR-40).

**Q15. May a device with the best connection but no screen be Main? — CLOSED 2026-12-29.**
Decision: **(a)** — session authority is a decision role; any member may be Main, including one that
owns nothing and has no screen; the role badge on every screen names the Main and the status strip
shows the mesh (CLU-04, `cluster-session-questions.md`).
CAP-08 lets any member be Main, including one that owns nothing (CLU-04), so a
headless mini-PC on Ethernet can lead a session whose only screen is a Mirrored
tablet — and the athlete then has no screen at that machine saying it is in
control. Options: (a) yes — session authority is a decision role, the role badge
on every Mirrored screen names the Main, and the status strip shows the mesh;
(b) no — Main must have a screen, so a headless device becomes a "peripheral
host" that owns and controls the trainer while a screened device leads, adding a
constraint to CLU-04 that the operator's "best connection decides" rule does not
contain. Recommendation: (a), which is what the current text encodes. Decide only
whether the missing screen is acceptable, because the role split itself is
already settled.

**Q16. May the operator force Main manually? — CLOSED 2026-12-29.**
Decision: **(c) no override at all** — the cluster elects and heals itself with no user involvement;
there is no `Make this device Main` and no `Take over` action; the weight election decides at session
start and on failure (CLU-11, Q65 = a).
The election is automatic and weight-driven (CLU-04) and PLT-03 keeps an explicit
handover. A manual override is a different thing: it is the only mechanism that
can outrank the internal weight, and because the weight is never shown, an
override is also the only way the athlete can act on a judgement the cluster does
not model — a device they know is about to be unplugged, say. Options: (a) a
`Make this device Main` action that holds until the device's weight changes, its
reach degrades or the peripheral inventory changes, then returns to automatic;
(b) an override that holds until explicitly released; (c) no override at all —
only a handover of the session fence, with the election deciding again at the next
change. Recommendation: (a), with the override shown in the role table and a
visible `auto` restore, because an override that outlives its reason is how the
worse device keeps driving the trainer.

**Q17. How is pairing and trust established on an untrusted LAN? — CLOSED 2026-12-29.**
Decision: **(a) with CLU-02 changed to ten wrong attempts per code** — six-digit code valid 120 s,
pinned keys on both sides, **ten wrong attempts per code**, then the code is invalidated and
connections for that code are blocked until a new code is shown (blocking the cluster as a whole
meanwhile is fine; the block is per code).
CLU-02 specifies the home case: a six-digit code shown on the admitting device,
pinned keys on both sides, 120 s validity, ten attempts, and no code again after
the first join. On a shared WLAN — a gym, a flat — that code is the only secret.
Options: (a) the code as written; (b) the code plus a physical confirmation on
both devices within 60 s; (c) a pre-shared cluster key the operator copies once
into each device. Recommendation: (a) at home, (b) if riding where the WLAN is
not the operator's; in all three the pinned key means a code is needed once per
device, and a removed device needs a new one. Confirm which applies.

**Q18. What may the Mirrored device do — display only, or may it pause? — CLOSED 2026-12-29.**
Decision: **(c) full control from every member** — every member shows the same workout screen with
every control (pause, `Next`, scaling, stop, ride end); a control pressed on a non-Main is forwarded
to the Main and shown as applied only after the Main's acknowledgement (spinner while pending, no
optimistic apply; ~5 s timeout → one quiet `not applied` notice, screen unchanged). The single writer
stays (CLU-06, CLU-07 permit; CLU-10, PLT-03). There is no read-only Mirrored layout.
CLU-10 makes Mirrored strictly read-only apart from `Take over`, so the phone
cannot pause when the laptop is Main. But the phone is usually the device in the
athlete's hand. Options: (a) display only plus `Take over`, as written; (b)
display plus **Pause**, forwarded to the Main as a command the Main executes — one
writer is preserved because Main still writes, and Stop and `Next` stay Main-only;
(c) full control from any device, serialised through Main. Recommendation: (b):
pause is a safety action and forwarding it costs no second writer, while stopping
or advancing with `Next` changes the ride and belongs to Main. If (b) is chosen, CLU-10's
"read-only" becomes "read-only except Pause", Q18 disappears into the feature,
and NFR-43 covers the forwarded command.

**Q19. Does a Mirrored device keep the session alive when Main drops off the
network? — CLOSED 2026-12-29.**
Decision: **(a) as written, with the drop rule** — the survivor records, does not control and
re-elects when quorum allows; at N = 2 nothing is granted. **Drop rule:** a non-Main drops values it
no longer receives from the Main, and the Main drops values received from the secondary device; the
overview states `reconnecting cluster`; device info (including Watt and gear changes) is resynced
via the CRDT document (`loro`); `Skip` is not disabled — the control spins and follows the ack rule
(CLU-08, §8.7.4).
CLU-06 and CLU-11 say yes as far as recording goes: every device keeps its own
shadow log of the same ride ID, the session continues locally, and the survivors
re-elect when quorum allows. At two devices a lost Main cannot be replaced — no
quorum remains that could grant a lease to the survivor (§8.7.2) — so the
Mirrored phone records but does not control, and the ride is finalised once under
one ride ID — from the Main's log when it can be reconciled, from the surviving
shadow log otherwise, with a disagreement treated as a conflict for review under
PLT-17. Options: (a) as
written; (b) the Mirrored device claims the lease immediately on Main loss, which
is a second writer by another route and is excluded by CLU-06; (c) the Mirrored
device ends its participation
and the athlete restarts the workout there, which abandons the cluster and
records a second ride. Recommendation: (a). It keeps one ride, one writer and an
honest gap; (c) is the only option that loses data, and (b) contradicts CLU-06.

**Q20. What happens when the owner device sleeps or backgrounds the app — CLOSED 2026-12-29.**
Decision: **like Q19** — the same drop rule: values no longer received are dropped, the overview
states `reconnecting cluster`, device info is resynced via the CRDT document, and the existing
Android foreground service (`RideRecordingService`, PLT-22) keeps a locked phone mid-ride in the
cluster.
A published peripheral exists only while its owner holds the link (CLU-15), and
the OS is the real owner: iOS suspends background BLE, Android's power management
throttles it, and a locked phone may keep the strap connected while delivering
nothing. Options: (a) the peripheral leaves the inventory when the owner's app is
suspended and returns on foreground, so the mesh never shows a dead link as live;
(b) the inventory keeps the last value, marked stale, and the owner keeps a
foreground service while a session is running so suspension cannot happen
mid-ride; (c) nothing special — the consumer's stale indicator (LIVE-06) is the
only signal. Recommendation: (a) for correctness plus (b)'s foreground service
during a session, because a strap that silently stops mid-interval is exactly the
staleness DEV-06 and LIVE-06 exist to prevent. This decides whether CLU-15 gains
a "suspended" state and whether PLT-12 must report background-BLE capability per
client.

**Q21. May the mesh use a peripheral over a lossy link, with a visible quality
warning? — CLOSED 2026-12-29.**
Decision: **the floor is dropped** — a weak link is usable locally and through the cluster alike, the
same rule as Q23: no refusal floor and no dismissible warning gate; the peripheral labels (one-bar
score) and stale handling (LIVE-06) stay.
The inventory carries measured quality (RSSI, median round-trip, loss), and a
proxied peripheral adds a WLAN hop to every sample. Options: (a) refuse to publish
or use a peripheral below a quality floor, so the athlete sees "not available"
rather than bad numbers; (b) publish it, mark the stream and the strip with a
quality warning, and record the provenance in the ride; (c) publish and say
nothing. Recommendation: (b) with the ride recording the proxy path (CLU-16),
because a trainer at 300 ms of added latency is still usable for steady efforts
and a refused one is not — but the numbers must be labelled as proxied rather
than presented as direct. Decide the floor and whether a warning can be
dismissed.

**Q22. May a TV-class device be Main while owning nothing — and what happens
when its only owner drops? — CLOSED 2026-12-29.**
Decision: **(b)** — when the only owner leaves, authority falls to the best remaining member that
owns a peripheral (a second election with ownership as criterion 1). Operator reason, verbatim:
"Because TVs have not so much cpu power". **No preemption:** authority gained that way is kept while
that member is healthy; the weight election decides at session start and on failure; a returning
owner does not preempt (CLU-11, §8.7.1 rule 10).
The current text says yes when its weight wins (CLU-04): the TV on Ethernet leads, owns nothing and
routes its commands through the laptop that owns the trainer. What is not settled
is the consequence: when that laptop leaves, the TV can neither write nor
reconnect, so the session continues record-only (CLU-18) while the authority sits
on the one device that can do nothing. Options: (a) as written — authority stays
where the election put it and the notice says the trainer is gone; (b) authority
falls to the best remaining member that owns a peripheral, which is a second
election with ownership as criterion 1; (c) authority always prefers an owner, so
the TV can only be Main when no member owns a trainer — which contradicts the
operator's "best connection decides". Recommendation: (a) for v1, because it is
one rule and the failure is visible; revisit if a TV Main becomes common. This is
the one place where the three roles pull against each other, and it should be
decided rather than discovered.

**Q23. May a peripheral with a link score of 1 still be owned and controlled? —
CLOSED 2026-12-29.**
Decision: **(a)** — yes, with the one-bar score visible before Start; the permit separates who writes
from how good the link is, and it is the same rule as Q21 (no floor).
CLU-05 says yes: a marginal link is still a link, and the alternative is a
peripheral that sits in front of the athlete and cannot be used. The score is
shown next to it precisely so the rider can act — move closer, re-pair, plug the
cable in — rather than have the cluster refuse the device on their behalf.
Options: (a) yes as written, with the one-bar score and a `marginal` label
visible in the inventory before Start; (b) no — a peripheral below score 2 is not
offered for control, only recorded if another member can reach it; (c) yes, but
the athlete must confirm before Start that a one-bar peripheral is acceptable.
Recommendation: (a). The lease already separates "who writes" from "how good the
link is", the bars make the risk explicit, and a rule that hides a working
peripheral costs a training session to protect against a number the athlete can
already see.

**Q24. What are the scaling bounds, and may the athlete change them? — CLOSED 2026-12-04.** Decision: **the bounds are 50–200 % of the start FTP** — `n` from **−50 to +100**, one step = **1 % of the start FTP**, `effectiveFTP = baseFTP × (1 + n/100)` — and they are **not an athlete setting**, so option (c) is rejected. This is a **deliberate departure** from the field's ±25 % (Zwift, §14.1), and the operator **chose the wider range knowingly**: the ±25 % is the reference point for the decision, not a correction still to be applied. Encoded in WKT-19, §8.9 and NFR-59; the control and the plan builder refuse a value outside the range with the nearest valid one.

---

## 12. Traceability and conventions

- Feature IDs: `DEV`, `LIVE`, `WKT`, `DATA`, `ANA`, `SYNC`, `PLT`, `CLU`, `ERG`,
  `NTC`, `ACT`, two digits. A feature is never renumbered; a withdrawn feature
  keeps its ID and is marked withdrawn.
- NFR IDs: `NFR-<nn>`, stable for the life of the product.
- **No separate criteria layer.** No `As a … I want …` line, no
  Given/When/Then block and no scenario section exists anywhere; the feature
  line carries the behaviour and its rule, and §5 says how it is verified.
- A `must` feature is accepted on its own behaviour sentence plus the NFRs it
  cites; a must-have with no measurable statement is a defect in this document,
  and the check is by review against §5.
- Every issue in the repository maps to one capability and embeds its feature
  table (ID, priority, behaviour). There are no per-feature issues either: 141
  active features would duplicate this document and go stale independently of
  it.
- **English is the product's language** (PLT-19, NFR-57): UI strings, notices,
  exported logs, issues, plans and this document. No string table, language
  switch or locale-dependent formatting is built in v1.
- **Radios live behind the device port** (PLT-18, NFR-56). A section that names
  BLE, ANT+ or a Bluetooth API is naming an adapter; nothing above the port may
  import one, and a requirement that would need to is a defect in this document.
- **A protocol with an established implementation is a dependency, not a design**
  (§13, PLT-20): quorum, election, log replication, CRDT state and LAN discovery
  come from the maintained libraries named there, and a hand-written one is a
  defect measured by NFR-60.
- Visual values live in [`style-guide.md`](style-guide.md). A feature or a
  section that needs a colour, size, radius, shadow or duration cites the token
  there; no hex value appears in a screen, an issue or this document.

---

## 13. Established solutions to reuse

Two parts of this document describe distributed agreement: the cluster's quorum,
election and fencing (§8.7.2, §8.7.3) and its replicated session state (§8.7.4,
CLU-08). Both are solved problems with maintained implementations, in several
languages, under permissive licences. **PLT-20 makes reuse a requirement:** the
product uses those implementations instead of a protocol of its own, and a
subsystem named here that is written from scratch is a defect, not a shortcut.

The rule has three tests, and a candidate has to pass all three:

1. **Maintained** — a release in the last twelve months, or a repository with
   commits in the last month and a written reason why releases lag; a library
   whose last release is years old is named as such and not recommended.
2. **Licensed** — an OSI-approved licence that permits redistribution in a
   self-hosted product, recorded next to the dependency.
3. **Pinned** — an exact version in the lockfile, with its licence file, so an
   audit can answer "which consensus library, which version, which licence"
   without reading the code (NFR-60).

The figures below were read on **2026-12-04** from the crates.io and pub.dev
registry APIs and the GitHub releases API; "last release" is the latest stable
release on that date, and the source column names the page it came from.

**The core's language is decided (§15).** On
2026-12-04 the operator decided the cluster core is **Rust**: the maintained
implementations this section depends on are native Rust, and the BLE library
that reaches every target is too (§13.1). The requirement is a maintained
implementation **in the core's language**; the core sits behind the same port
(PLT-18) as any other adapter, and the UI reaches it without importing a
protocol. Nothing in this section presumes a UI framework, a server language or
a local store.

### 13.1 Consensus: quorum, election and fencing (CLU-06, CLU-11, §8.7.2)

One **Raft group per session** carries everything that needs agreement: the
membership table, the session fence, controller grants and the per-peripheral
lease. The mapping is direct and is why no protocol has to be invented:

| Requirement today | Raft concept |
|---|---|
| Quorum `floor(N/2)+1` from N = 3 (CLU-06) | The group's majority; the library refuses a write without it |
| One session fence, monotonic, never two Mains (CLU-06) | The log index of the committed leader-change entry; a stale leader's writes are rejected |
| Per-peripheral permit, on demand, with a short TTL and renewal only while values change (CLU-07) | A replicated entry carrying peripheral, holder, fence and expiry, written when the owner has something to write and renewed only while values change; expiry is read from the replicated clock |
| Permit grant, ownership change, role change | Committed log entries, applied in one order on every member |
| The N = 2 pair rule (§8.7.2) | A group with **one voter** (the Main) and the Mirror consuming the log without voting — not a two-voter group, which would need both. The pair rule and Raft agree because one voter is a quorum of one |

| Candidate | Stack | Licence | Last release | Status | Source |
|---|---|---|---|---|---|
| **openraft** | Rust (`openraft` crate) | MIT OR Apache-2.0 | **0.10.2, 2026-11-30** | active: repository pushed 2026-12-04; 2.7 M crate downloads | crates.io/crates/openraft · github.com/databendlabs/openraft |
| **hashicorp/raft** | Go | MPL-2.0 | **v1.8.0, 2026-09-16** | active: repository pushed 2026-11-29; maintained by HashiCorp | github.com/hashicorp/raft |
| **etcd-io/raft** | Go — the library, without the etcd server | Apache-2.0 | **v3.7.0, 2026-06-23** | active: repository pushed 2026-11-19 | github.com/etcd-io/raft |
| **tikv/raft-rs** | Rust | Apache-2.0 | **v0.7.0, 2023-03-07** | repository active (pushed 2026-12-01) but **no release since 2023** — not recommended for a new build | github.com/tikv/raft-rs |

**Platform coverage behind the language decision (read 2026-12-04).** The
operator's decision of that date (§15) rests on two facts: the maintained
consensus and CRDT cores named in this section are all Rust crates, and the BLE
library that reaches all five build targets is Rust too. The second fact comes
from outside §13, so it is recorded here, where the Rust candidates first appear —
with the release whose platform list was quoted, and any newer release named
beside it:

| Library | Release checked | Platforms it reaches | Licence and note | Source |
|---|---|---|---|---|
| **btleplug** | **0.13.5, 2026-10-10** | its platform feature table has four columns — **Windows, macOS/iOS, Linux, Android** — that is, exactly the five build targets of NFR-18 | MIT / Apache-2.0 / BSD-3-Clause (crates.io metadata); async host-mode BLE, the adapter side of PLT-18 | crates.io/crates/btleplug · github.com/deviceplug/btleplug |
| **Kable** | **0.45.0, 2026-09-15** (0.46.0, 2026-11-17 is newer) | Android, Apple and JS natively; its **JVM** target reaches the radio through its own **btleplug** FFI bridge (`kable-btleplug-ffi`) | Apache-2.0; a Kotlin Multiplatform client therefore reuses the Rust adapter instead of replacing it | github.com/JuulLabs/kable |
| **flutter_blue_plus** | **2.3.15, 2026-11-05** (2.3.16, 2026-11-29 is newer, same platform list) | iOS, macOS, Android, Linux and Web; **Windows is not covered** — the README points at `flutter_blue_plus_winrt`, a separately maintained package | free for personal, non-profit and educational use; **a commercial licence is required for for-profit use** | pub.dev/packages/flutter_blue_plus |

Read together, btleplug is the device-port adapter on all five targets and a
Kotlin client reaches the same adapter through Kable, so a Rust core costs no
target. The Flutter row is the one that leaves Windows to a third-party package
and carries a commercial licence — a cost of the UI choice, which §15 leaves
open, not of the core's language. Consensus and replication do not enter that
trade at all: with a Rust core, `openraft` above and `loro`, `automerge` or
`yrs` in §13.2 are linked into the core, not called across a boundary.

### 13.2 Local state synchronisation (CLU-08, CLU-09, §8.7.4)

What is replicated *without* needing agreement — settings, athlete values, the
adjusted plan, the 1 Hz metric stream, the interval events, the late-join
snapshot — is a CRDT problem, and it is the one place where a hand-written
operation log hurts most: merge order, causality, idempotence and snapshot
compaction are exactly the bugs a maintained CRDT library has already paid for.
**Leases and role changes are not CRDTs** and stay in the Raft group; a CRDT may
carry the plan and the metrics, never the write authority.

| Candidate | Stack | Licence | Last release | Status | Source |
|---|---|---|---|---|---|
| **Automerge** | Rust core (`automerge` crate) with JS/WASM bindings | MIT | **0.12.0, 2026-09-16** (Rust); **automerge-js 3.5.0, 2026-09-16** | active: repository pushed 2026-12-04 | crates.io/crates/automerge · github.com/automerge/automerge |
| **Loro** | Rust core with JS/WASM bindings | MIT | **1.20.0, 2026-12-04** | very active: releases through December 2026 | crates.io/crates/loro · github.com/loro-dev/loro |
| **y-crdt** | Rust port of Yjs (`yrs`) | MIT | **0.28.2, 2026-11-19** | active: repository pushed 2026-11-20 | github.com/y-crdt/y-crdt |
| **Yjs** | JavaScript/TypeScript | MIT | **13.6.33, 2026-09-23** | active: repository pushed 2026-11-23 | github.com/yjs/yjs |

### 13.3 LAN discovery (CLU-01)

Discovery is mDNS/DNS-SD (RFC 6762/6763): advertising a service, resolving it,
and noticing when it stops. It is small enough to look easy and full of edge
cases (cache-flush bits, probing, name conflicts, IPv6), so the product uses the
platform's implementation or a maintained library and never a hand-written
packet parser.

| Candidate | Stack | Licence | Last release | Status | Source |
|---|---|---|---|---|---|
| **mdns-sd** | Rust, querier **and** responder, macOS/Linux/Windows | Apache-2.0 | **0.22.1, 2026-12-02** | active: repository pushed 2026-12-04 | crates.io/crates/mdns-sd · github.com/keepsimple1/mdns-sd |
| **bonsoir** | Dart/Flutter plugin wrapping **Apple Bonjour** and **Android NSD** | MIT | **7.1.6, 2026-10-25** | active: repository pushed 2026-11-29 | pub.dev/packages/bonsoir · github.com/Skyost/Bonsoir |
| **nsd** | Flutter/Dart plugin over the same platform APIs | MIT | **5.0.1, 2026-04-04** | maintained, small project: a single repository, no release cadence | pub.dev/packages/nsd · github.com/sebastianhaberey/nsd |
| **multicast_dns** | Dart, from `flutter/core-packages` | BSD-3-Clause | **0.3.3+1, 2026-06-09** | maintained by the Flutter team, but **query only** — it cannot advertise, so it cannot implement CLU-01 alone | pub.dev/packages/multicast_dns · github.com/flutter/core-packages |

**With the core in Rust (§15), discovery is the one row that does not cover all
five targets.** `mdns-sd` 0.22.1 (2026-12-02) is the only candidate in this table
that both advertises and queries, and it names macOS, Linux and Windows; iOS and
Android are served by the platform's DNS-SD instead — Apple Bonjour and Android
NSD, the APIs `bonsoir` and `nsd` already wrap in this table. So the two mobile
targets get a per-platform discovery adapter, the same shape PLT-18 assumes for
the radios (one port, per-platform adapters), and no mDNS packet parser is
written for this product. That is a coverage note against CLU-01, not a
reopening of the core's language: discovery stays inside the core on desktop, and
on mobile it calls the OS service rather than a second BLE or consensus stack.

### 13.4 Where there is no good option yet

This has to be said plainly, because these gaps are what the core-language
decision had to clear — and the first two still bear on a choice that remains
open, the UI framework:

- **No maintained Raft implementation exists in the Dart/Flutter package
  ecosystem.** A search of pub.dev for `raft` and `consensus` on 2026-12-04
  returns no consensus library. That would matter **only if the cluster core
  were written in Dart**. It is Rust (§15), so the gap does not bind: the core
  sits behind the same port (PLT-18) as the device adapters, and a Dart/Flutter
  UI calls it rather than reimplementing consensus. A Raft implementation
  written in the UI language to avoid that boundary is the hand-rolled protocol
  this section forbids.
- **No production-ready CRDT in that same ecosystem.** `automerge` on pub.dev is
  **0.0.0, published 2026-08-18** — a placeholder, not a release. The Dart `crdt`
  package is Apache-2.0 at **5.1.3, 2024-11-02** with a single small repository
  behind it; it is not comparable to the maintained cores above and is not
  recommended for the replicated session state. The maintained options are the
  Rust cores in §13.2; with the core in Rust (§15) they are part of it, so no
  CRDT crosses a language boundary at all.
- **`multicast_dns` cannot advertise.** It is a querier only; CLU-01 needs both
  directions, so discovery uses a platform DNS-SD binding or the discovery
  service of the cluster core, which is now Rust (§15) — see §13.3 for the two
  mobile targets in that row.
- **A two-voter Raft group is not what §8.7.2 describes.** The pair rule is a
  group of one voter plus a non-voting reader; configuring a two-voter group
  would make a sleeping Mirror stop the trainer, which is the defect Q14 closed.

### 13.5 What this section does not decide

Which row is chosen is a build decision, and **one stack choice is now settled**:
the cluster core is Rust, decided by the operator on 2026-12-04 (§15), so the
`openraft` row of §13.1 and the Rust cores of §13.2 are its own libraries rather
than FFI dependencies. The local store is settled too — SQLite (§15); the UI framework and
the shell are settled and there is no server language to choose. What is not
open is the class: **a maintained Raft
implementation for agreement, a maintained CRDT implementation for replicated
state, and platform or maintained mDNS/DNS-SD for discovery**, pinned with its
licence, in the core's language, with the gap list above carried into the design
rather than discovered during the cluster build.

---

## 14. Conventions adopted from the field

Every core interaction below is one an athlete has met in other trainer software,
so it has a convention — and this document should say "this is how the field
behaves", not "this is what one sentence implied". The table states the
convention, the products that establish it, and a source read on **2026-12-04**.
Where no public source exists it says **unverified** and no requirement rests on
it. A future correction lands here first: change the convention row, then the
feature that cites it.

### 14.1 The conventions

| Interaction | Convention in the field | Established by | Source |
|---|---|---|---|
| Workout intensity during a ride | **The workout's intervals and percentages do not change; the watts do.** TrainerRoad: the intensity control "allows you change the IF of the workout while keeping the workout's intervals the same", the profile redraws at the new intensity, and the completed ride appears "in its original form" with the actual intensity line over it. Zwift: the bias control changes "the difficulty of every block" of the workout, temporarily, and the control is labelled as an intensity percentage | TrainerRoad, Zwift | TrainerRoad, *How to Change Workout Intensity* (updated 2026-08-13); Zwift, *Adjusting Your Workout Intensity* (updated 2026-02-23); Zwift, *How-To: Adjusting the Difficulty of a Workout* |
| The arithmetic of the adjustment | **One intensity percentage of the base, in percentage points — additive, not compounding.** The control is a single percentage (100 % is the plan as written; 105 % is the plan × 1.05), so two increments read as 102 %, never as 101 % × 101 %. The step size is **unverified** — Zwift's article states the ±25 % range, not the increment | Zwift (percentage display), TrainerRoad (IF percentage) | same as above; the 1 % increment itself is described only in Zwift forum posts (*Modify workouts while riding*), so it is unverified |
| Bounds of the adjustment | **±25 % around 100 %** in Zwift. Note that Zwift's own pages disagree — the older *Using Workout Mode* article still says ±10 %; the newer *Adjusting Your Workout Intensity* (2026-02-23) is the one to trust | Zwift | Zwift, *Using Workout Mode* (older text) vs *Adjusting Your Workout Intensity* (2026-02-23) |
| Lifetime of the adjustment | **Temporary: the current workout only, never the stored FTP.** Zwift: "a temporary adjustment and applies only to the workout you're currently doing". TrainerRoad warns the control "should not be used as a substitute for changing your FTP" | Zwift, TrainerRoad | as above |
| What the ride keeps | **The original workout plus what was actually ridden.** TrainerRoad: after the ride the workout shows "in its original form", with the green actual/intensity line showing what was done | TrainerRoad | TrainerRoad, *How to Change Workout Intensity*; *Live Workout Display Explained* |
| Pause → resume mid-workout | **Pause stops the workout player's clock and resume continues at the point it froze — paused spans are never interval work.** SYSTM runs the player on three timers (elapsed, remaining workout, remaining interval) and its auto-pause starts and stops the workout with pedalling; Zwift's pause stops the workout timer and releases ERG, and resuming continues where the ride stopped; TrainerRoad detects a pause as its own event and accounts those seconds separately from the interval work, so they lower the workout's score rather than counting as effort. **Where a vendor counts down, the countdown precedes the workout clock** — TrainerRoad starts a 3 s countdown when cadence crosses 60 rpm and the player's clock starts after it. **No vendor documents a countdown on resume**: a settling lead-in after `Continue` is this product's own addition, so its accounting is decided here, not inherited | SYSTM, Zwift, TrainerRoad (pause and resume); TrainerRoad (countdown before the clock) | SYSTM, *Understanding the workout timers* and *Using the Auto-Pause function* (both updated 2026-10-24); Zwift Community KB, *Can I pause a workout after I've already started riding?*, and the Zwift forums thread *Disable erg mode faster after stopping pedaling* (2022-12-01); TrainerRoad blog, *Version 0.5.1!* — "Cadence to Play or Pause a Workout"; TrainerRoad forum, *"Pauses lowered your score"* |
| ERG → SIM (slope/simulation) mid-ride | **ERG releases trainer control and the trainer switches to a simulated road; resistance becomes manual** (gears or an explicit resistance control). Zwift: without ERG the trainer "will feel like you are riding on a flat road, and you'll have the option to manually adjust your resistance", and the resistance controls exist only when ERG is off. TrainerRoad offers ERG, Resistance and Standard as switchable modes from the toolbar during a workout, the manual ones needing gear changes | Zwift, TrainerRoad | Zwift, *Using Workout Mode*; TrainerRoad, *Smart Trainer Modes Explained* |
| SIM → ERG mid-ride | **The workout is not restarted:** the block and the clock continue and ERG takes control of the trainer again. That the resumed setpoint is the running block's target is **inferred, not stated** in either product's article — the sources establish "the workout continues", not the exact target — so it is marked **unverified** | Zwift, TrainerRoad (structure); — (target resumption) | TrainerRoad, *Smart Trainer Modes Explained*; Zwift, *Using Workout Mode* |
| Workout preview derived from the executable model | **No public source.** No vendor documents whether its preview is rendered from the same model it executes. The observable behaviour — the profile redrawing when intensity changes (TrainerRoad) — is consistent with a derived render, but it does not prove the pipeline. **Unverified**, so WKT-05 stands on our own reasoning and the checksum test in §8.4, not on precedent | — | — |

### 14.2 Where this document follows the convention, and where it departs

| Point | Field | This document |
|---|---|---|
| What scaling moves | Percentages fixed, watts move | **Same** (WKT-19, §8.9): `effectiveFTP = baseFTP × (1 + n/100)`, percentages untouched |
| Arithmetic | One percentage of the base, in points | **Same**: `n` steps of 1 % of the start FTP; two steps = 102 % of base, never 1.01² |
| Lifetime | Current workout only | **Departure** (2026-12-14): the **start scale is a stored athlete value** — the `L02` stepper writes it and both checks show it, bounded 50–200 % (PLT-15, PLT-17) — and the ride starts from it (`n = n₀`). The ride's own steps `d` are per-ride, changeable **at any time during the ride** through the ride-screen stepper (WKT-29), and never written back; `n` is 0 at Start only when the stored scale is 100 % |
| What the ride keeps | Original workout plus actual effort | **Same, spelled out further**: base FTP, step count/effective FTP with timestamps, and the watts actually ridden (§8.9) |
| ERG → SIM | Trainer released to a simulated road, manual resistance | **Same** (WKT-18, §8.8), plus the clock and the record are explicitly unaffected |
| Pause → resume | Clock stops with the pause, resume continues at the frozen point, paused seconds are not work | **Same, plus one move the field has no counterpart for**: `Continue` restores the target at once and opens a fixed 5 s lead-in that no tap cancels, and **the lead-in is spent outside the workout clock** — the clock, the remaining times and the plan's boundaries restart when the countdown clears (LIVE-12, WKT-12). The field's own order — a countdown *before* the clock at a workout's start — is the precedent: a lead-in charged to the interval would be the interval's first 5 s, not a lead-in. A resume therefore costs the athlete no interval time and moves only the wall clock |
| Range | ±25 % (Zwift) | **Different, deliberately**: **50–200 % of the start FTP** (`n` −50…+100), wider on both sides. Q24 is **closed 2026-12-04**: the operator confirmed the wider range **knowingly**, so the field's ±25 % is the reference point for the decision, not a bound to fall back to |
| The number on screen | The bias/intensity percentage | **Different**: the screen shows the **effective FTP** live (the operator's correction), from which the percentage follows; the two are the same quantity expressed differently |

Nothing in the departure column changes the model — the three departures are the
bounds, the displayed number and the stored start scale, all visible to the
athlete and all decided above rather than inherited.

### 14.3 Sources

| Source | Used for | Read |
|---|---|---|
| TrainerRoad, *How to Change Workout Intensity*, support.trainerroad.com/hc/trainerroad-support/articles/202026740 (article updated 2026-08-13) | intensity keeps intervals, profile redraws, ride saved in original form | 2026-12-04 |
| TrainerRoad, *Smart Trainer Modes Explained*, support.trainerroad.com/hc/trainerroad-support/articles/360024069532 | ERG / Resistance / Standard, switching mode during a workout | 2026-12-04 |
| TrainerRoad, *Live Workout Display Explained*, support.trainerroad.com/hc/en-us/articles/201974500 | the actual-intensity line over the workout profile | 2026-12-04 |
| Zwift, *Adjusting Your Workout Intensity*, support.zwift.com/en_us/adjusting-your-workout-intensity-B1PftWd1g (last updated 2026-02-23) | ±25 %, temporary, current workout only | 2026-12-04 |
| Zwift, *Using Workout Mode*, support.zwift.com/hc/en-us/articles/208467596 | ERG off = flat road with manual resistance; the older ±10 % text | 2026-12-04 |
| Zwift, *How-To: Adjusting the Difficulty of a Workout*, zwift.com/news/4966 | the difficulty control scales "every block" | 2026-12-04 |
| Zwift Community KB, *Can I pause a workout after I've already started riding?*, kb.zwiftriders.com/zwift-pausing-workout; Zwift forums, *Disable erg mode faster after stopping pedaling*, forums.zwift.com/t/595180 | pause and resume of a workout; the pause stops the workout timer and releases ERG | 2026-12-13 |
| Wahoo SYSTM, *Understanding the workout timers*, support.wahoofitness.com/hc/en-us/articles/4402734420754, and *Using the Auto-Pause function*, …/4402737934866 (both updated 2026-10-24) | the player's three timers (elapsed, remaining workout, remaining interval); auto-pause starts and stops the workout with pedalling | 2026-12-13 |
| TrainerRoad blog, *Version 0.5.1!* — "Cadence to Play or Pause a Workout", trainerroad.com/blog/version-0-5-1; TrainerRoad forum, *"Pauses lowered your score"*, trainerroad.com/forum/t/113405 | a countdown runs before the workout clock starts; a pause is its own event, accounted apart from interval work | 2026-12-13 |
| Intervals.icu, *Workout Builder*, intervals.icu/features/workout-builder/ and the forum thread *How are planned workouts updated on changing FTP?*, forum.intervals.icu/t/121386 | % FTP steps, absolute watts, recomputation when the athlete FTP changes; no mid-ride bias control is documented | 2026-12-04 |

Two cautions a reader should carry:

- **A forum post is not a specification.** Where a support article and a forum
  post disagree, the article governs; where only a forum post exists, the claim
  is labelled unverified in §14.1.
- **Intervals.icu has no documented mid-ride scaling control.** It expresses
  steps as `% FTP` or absolute watts and recomputes the watts when the athlete's
  FTP changes, which is the same *model* as this document but not the same
  *control*; it is cited here for the model, not for a bias feature it does not
  publish.

---

## 15. Stack decisions (all four decided)

The requirements are stack-neutral by construction: PLT-18 puts every radio
behind one port, §8.1 fixes the data contract between clients rather than the
code that implements it, NFR-18 fixes the platforms and not the UI toolkit, and
§6 measures behaviour rather than architecture. **All four choices below are
settled — on 2026-12-04 the operator decided the cluster core is Rust, that the
UI is a web view in Tauri v2 rather than a native toolkit, and that there is no
server at all, and on 2026-12-16 the local store is SQLite**; they are listed so
that nobody reads a candidate table in §13 as a stack choice. **No requirement
in this document depends on any of them**; if a choice would change a
requirement, the requirement is wrong, not the choice.

| Decision | State | Reason / constraints |
|---|---|---|
| **UI framework** | **decided 2026-12-04, operator: web view in Tauri v2 — no native toolkit** | Build effort, measured rather than assumed: a native Rust toolkit (Slint 1.19) needed **141 lines** for one workout screen but pulled **1030 crates** and requires system libraries — fontconfig and GL development headers — that a web view gets from the operating system; and the chart work (axes, zoom, selection, tooltips) would be hand-built instead of taken from a time-series library. The UI renders HTML/CSS in a web view over the Rust core, so §13.1's BLE coverage is decided by the core, not by the UI |
| **Cluster-core language** | **decided 2026-12-04, operator: Rust** | btleplug covers all five target platforms — Windows, macOS, iOS, Linux, Android — and the maintained consensus and replication implementations, openraft, loro and automerge, are native Rust, so nothing sits behind a language boundary (§13.1–§13.2) |
| **Server** | **none — decided 2026-12-04 by removing one** | The operator asked whether a server is needed at all and answered it by design: every device holds a complete replica (PLT-06) and paired devices converge directly (CLU-20…CLU-23), so there is no service to write, deploy, authenticate or back up. The self-hosted Docker stack, server discovery and API authentication are removed with it (Q1) |
| **Local store** | **decided 2026-12-16, operator: SQLite — a database, not JSON documents** | Operator, 2026-12-16 (Q20): *"SQLite is fine but it must be a database, not JSON documents."* One embedded SQLite database per client, owned by the core and reached only through the ports, with **a schema and numbered migrations** applied at open (v0.1 ships its first migration; PLT-09's full migration surface stays v0.4). The constraints it has to meet are unchanged: durability and crash recovery (NFR-02, NFR-24), local-first values surviving restart, update and 30 days with no other device (NFR-32), backup and restore with identical ride IDs (DATA-10); the **append-only canonical ride log** (DATA-11) stays insert-only — ride tables written one transaction per append, no update and no delete (ADR-0004, ADR-0007); and **DATA-12's serialisability** is a property of the records, not of the engine — a JSON dump is a query and an export, never the storage format. Template files stay ordinary files in the library folder (`<data-dir>/workouts/` in v0.1, WKT-01, WKT-02) |

**What the Rust decision settles, and what it leaves open:**

1. The core crate owns the domain model, the device port and its adapters
   (btleplug), consensus (openraft), replication (loro/automerge) and the local
   store. The UI is a thin shell over it.
2. **On iOS the core must be a linked library, not a separate process** — the
   platform does not permit spawning a helper binary. On desktop it may be
   either; that is still open.
3. The **local store** is settled as well — SQLite (2026-12-16, §15 above,
   ADR-0007); there is no server language to choose (Q1). No stack choice among
   the four remains open.
4. The FFI discussion in §13 narrows to the UI↔core boundary only: consensus and
   replication no longer cross a language boundary at all.

**What the UI decision settles, and what it leaves open:**

- The UI is **HTML/CSS in a web view over the core**; no native toolkit. A native
  Rust toolkit was **considered and rejected** — Slint 1.19 was the candidate and
  the measurement above is the reason, so this is a decision on record, not an
  option nobody looked at.
- The **shell is Tauri v2** (decided 2026-12-04, operator). It carries the web UI
  and links the Rust core in-process; the mobile targets additionally need Xcode
  and the Android toolchain, and its generated `gen/` projects — signing,
  `Info.plist`, permissions — are source, not build output. **Dioxus was the
  considered alternative and is not chosen**: it is at 0.7 with 0.8 in alpha, and
  it has an open class of defects where a dead WebView renderer leaves a blank
  window (Dioxus #5885) that matters exactly for a long-running workout screen.
  A **local server plus browser** was the third option and is not chosen either:
  it cannot be packaged as a mobile client later. The Tauri plugin gap does not
  bite here, because **BLE lives in the Rust core, not in a plugin**.
- **Build order — a note, not a requirement:** **desktop first**, then mobile. The
  core, the device port, capture, graphs and ERG are proven without signing,
  provisioning or an Android toolchain; mobile is the same UI in a different
  shell. The cost of this product sits in the five targets, not in the toolkit.

Each decision is checked against the same rule: it must not move a number in §6,
change a feature's behaviour in §4, or put a radio or a protocol above its port.
