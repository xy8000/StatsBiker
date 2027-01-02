# Changelog

All notable changes to the StatsBiker laptop app, newest first. Each entry is
written by `.github/workflows/release.yml` from the conventional commits since
the previous release tag (`scripts/release-notes.py`), for the version in the
root `Cargo.toml` — the one version source the tag `vX.Y.Z` and the app's
footer also name.

<!-- Entries are prepended below this line by the release workflow. -->

## v0.1.34 — 2027-01-02

### Features

- **cluster**: 1 s connect timeout and 4 s dial budget across candidates (#780 Card C) (`dba07bfd`)
- **cluster**: pairing failure diagnostics name the dialled candidates (#780 Card D) (`f03423f7`)

### Fixes

- **cluster**: dual-stack listener serves the advertised IPv6 addresses (#780 Card B) (`5ccb5f4c`)
- **ui**: Error reports header and back from the failed start; drop copy status and leaves note (#800) (`e5027dc6`)

### Other changes

- apk_launch_test: allow the new ClusterDiscovery.refresh JNI name (#780 Card A) (`fa7da5eb`)
- Phone re-resolves discovered NSD services every 2 s so a changed laptop address reaches pairing (#780 Card A) (`a1932249`)
## v0.1.33 — 2027-01-01

### Features

- **ui**: Summary power curve — Ride and Max lines, legend, mean-max caption and the 6 h ladder (#788) (`768c5943`)
- **ui**: laptop fullscreen — ending a workout exits fullscreen; F11 toggles it (#794) (`9a24db73`)

### Fixes

- **cluster**: apply a remote ride delete of an unknown ride without failing the content_hash CHECK (#784) (`8fa8d061`)

### Documentation

- record the mean-max caption in DATA-15 and fix the power-curve comment (#797) (`1175ba50`)

### Other changes

- Power curve: dense 1-2-3-5 ladder — 23 durations, whole minutes after 60 s (#788) (`461b8ece`)
- Power curve: close the curve at the ride's own length when not on the ladder (#788) (`eb1778c4`)
- UI docs: amend ui/README.md wide L03 footer rows to the #789 arrangement (#789) (`3ee0df70`)
- Fix history_export rehearsal: deleting a ride reshapes the all-workouts Max curve (#788) (`97ac2e62`)
- Power curve: all-workouts Max series and the 27-duration ladder to 6 h (#788) (`c21fef4d`)
- wide workout footer — centre device chips, SCALE right of chips, ERG|SIM rightmost (#789) (`d8359999`)
- generic bounded failure-context ring for every subsystem error (#781) (`acb19c40`)
- Serialize the real-time two-node tests in sync_convergence so snapshot polling cannot slow another test's pairing (#782) (`600433a2`)
- Make the fail-once self-heal test deterministic: gate the joiner digest so the syncing head is observed (#782) (`d310b153`)
- Cluster self-heals: reopen a failed replication lane on the same link with bounded backoff (#782) (`2d89c154`)
- cluster_link: catch-up test proves keepalives without reading Ping from the pinned trace (#779) (`19c5d006`)
- apply failure names the failing record and store text; Rep frames pinned in the trace (#779) (`d777833d`)
## v0.1.32 — 2027-01-01

### Features

- **diagnostics**: export context — platform, build, process, start stage and error reason (#756) (`eff94886`)

### Fixes

- **ui**: keep the diagnostics origin across the Error reports detour (#757) (`55bfe0ac`)
- **cluster**: a blocked replication lane names its failing step in the cluster log and diagnostics export (#764) (`13d90c0a`)
- **ui**: retry a still-opening capabilities answer inside the boot budget and carry error context in the failed-start report (#755, #756) (`a9b4bf95`)
- **ports**: keep the error test module at the end of error.rs (#764) (`3b03d9ce`)
- **cluster**: keep the loaded peer cursor when a replication step fails (#764) (`7d9dd950`)
- **startup**: cover the store busy timeout, report start stages, name the still-opening reason (#755) (`0a59d8d0`)

### Refactoring

- **startup**: thread the stage callback through Shell::build without a duplicate parameter list (#755) (`9a379d6e`)

### Documentation

- **ui**: record the issue 759 Cluster row read states in comments, README and DSN-10 (`48511203`)

### Tests

- **diagnostics**: expect the build commit from GITHUB_SHA in CI (#756) (`38dda04e`)
- **scripts**: apk_launch_test T9 fixtures carry osRelease and deviceModel (#756) (`c0222b00`)

### Chores

- **ui**: spell issue numbers in comments so the token lint does not read them as colours (`65791ac2`)

### Other changes

- diagnostics export carries the cluster frame trace and replication lane notes (#766) (`243d32fc`)
- outbound redial prefers the peer's last working address and names the dialled candidates (#764) (`5a0531d1`)
- Diagnostics cluster-log dialog fits the screen, list scrolls, Close reachable (#765) (`18df62b6`)
- a failed replication lane keeps the channel keepalive (#764) (`2e40bef8`)
- cluster error status word and band precedence (issue 763) (`fa39f972`)
- Settings Cluster row always shown with its read state (#759) (`efd67777`)
- section heading hierarchy — one 18/600 type.title.section heading component (#758) (`68193ff1`)
## v0.1.31 — 2027-01-01

### Features

- **cluster**: mirrored ride end, discarded phase and ride-scoped session document (issue 735) (`d2eee28c`)
- **ui**: pre-ride CLUSTER section below the devices with tone marks (issue 736) (`78cb7448`)
- **cluster**: richer cluster-log entries — kinds, causes and details (#738) (`98339f63`)
- **ui**: truncate long device names in rows, chips and titles (issue 732) (`d61c2d48`)

### Fixes

- **ui**: cluster section ack follow-up (issue 736) (`a446f694`)
- **ui**: compact 48 px device rows on pre-ride and Pair (issue 737) (`6530e51f`)
- **ui**: tighten the compact pre-ride body gap to fit the inset viewport (issue 736) (`32ff8ea5`)
- **cluster**: watt +/- reaches the trainer consistently through the cluster (issue #734) (`f760a199`)
- **ui**: one row box for the Cluster lists (issue 727) (`a58ded7a`)
- **ui**: right-anchor the wide workout control bar and restore the mode switch track (#733) (`f28e0d94`)
- **ui**: busy spinners keep their node across poll renders (issue 731) (`c6274517`)
- **cluster**: keep link presence and sync word off the snapshot store stall (issue 730) (`d07fe49d`)
- **cluster**: a host not nearby yields the defined host not found outcome (issue 729) (`59c95ffa`)
- **cluster**: phone publishes and dials every resolved host address (issue 729) (`9b6c262f`)
- **ui**: keep the History header checkbox cell static so the band rim covers it (#728) (`0b6292b6`)

### Documentation

- **penpot**: fix issue 736 box numbers after issue 737 (issue #736) (`1e0be618`)

### Tests

- **cluster**: cover the desired/command branches and drop a dead check (issue #734) (`a07a52b6`)
## v0.1.30 — 2026-12-31

### Features

- **android**: live ride notification — live data, quick actions and tap (#699) (`85b76526`)
- **ui**: mounted refresh for Home, Pre-ride check and ChooseWorkout (issue 714) (`8d7c1168`)
- **notifications**: live ride snapshot, action commands and Android bridge (#699) (`cc7e3621`)
- **cluster**: wake the replication pump on local change, gossip at once, TCP_NODELAY (issue 692) (`7c20a93f`)
- **cluster**: diagnostics export carries per-peer link measurements and cluster events (#698) (`f55d460f`)
- **ui**: mirrored workout — auto-switch and render the cluster ride (#695) (`051d8693`)
- **ui**: pre-ride check shows the one-line cluster state (#696) (`b292301b`)
- **ui**: show a resting status line in the Cluster screen notice band (issue 697) (`a1e25b77`)
- **cluster**: publish the ride into the session and expose the mirrored workout read (#695) (`4dbf121e`)
- **android**: keep cluster sync running while the app is minimised (#694) (`d22733f4`)
- **ui**: remove the STORE line from the Cluster screen (`d8ed4e13`)

### Fixes

- **notifications**: mirror planned ride shows the block clock in the interval slot (issue 699) (`8fc78a8e`)
- **android**: scope receiver assertion to the merged app block; sonar cleanups (#699) (`ccb8f8b7`)
- **android**: placeholder RideRecordingService statics for the pinned live-notification JNI contract (#699) (`702c9b11`)
- **ui**: restore ChooseWorkout compact row focus after the rebuilt tile's render (`b9f704c0`)
- **ui**: fixture transport keeps the saved pre-ride check for the poll (issue 714) (`d1a35599`)
- **ui**: pre-ride cluster line accessible text joins and docs rows (#716) (`30da1f29`)
- **shell**: gate the notification imports to the non-Android build (#699) (`05f54602`)
- **scripts**: apk_launch_test T9 fixtures carry the notification JNI methods (#699) (`531415ed`)
- **ui**: mirrored workout NFR-63 at 1200 px, cluster-ride topbar selector, mirror fixture at six widths (#715) (`765df709`)
- **cluster**: reload shell settings after a remote apply and retry a failed cluster start (#692) (`a122d9ee`)
- **cluster**: reload shell settings after a remote apply and retry a failed cluster start (#692) (`2bdca6b0`)
- **ui**: move the ride fullscreen toggle into the topbar and redraw its icon (#691) (`7feaf30d`)

### Documentation

- **ui**: pre-ride cluster line poll cadence is 100 ms (CLUSTER_POLL_MS), not 1 Hz (`56beb079`)

### Chores

- **sonar**: exclude the app's Kotlin from coverage measurement (#724) (`7b8833b5`)

### Other changes

- Power curve: monotone envelope over the duration ladder (DATA-15, #700) (`d2936bd7`)
- Fix reach rig: a stalled link thread slows both directions of that link (#698) (`154b029d`)
- Cluster reach: link-level echo probe and reach down-hysteresis (#698) (`c452710d`)
- Fix SonarCloud findings on the Settings poll (issue 692) (`6cac13c8`)
- Settings polls its reads while mounted (issue 692) (`d9725425`)
- rounded table surfaces aligned to the card edges via one shared component (`2c637922`)
## v0.1.29 — 2026-12-30

### Features

- **ui**: Cluster screen — members vs not-in-cluster, big cluster status, link bars only (issue 668) (`64e46288`)
- **cluster**: ClusterStateDto.clusterStatus with the core settle latch (issue 668) (`89a2f386`)
- **diagnostics**: cluster log prints the cause and the new event kinds (#670) (`ea3ba430`)
- **diagnostics**: cluster log names why links and sessions changed (#670) (`88f34c15`)
- **shell**: the laptop holds the display awake on the ride screen (#659) (`59db6376`)
- **ui**: laptop start picture before the first frame (#660) (`f4944df1`)
- **shell**: set_fullscreen — the desktop window's fullscreen command (#658) (`4df93e26`)
- **ui**: Sync — one page per connection, a Settings SYNC row opens its provider (issue 657) (`bc26b302`)
- **brand**: round app icon — circle background master, re-rendered icons, roundIcon (#655) (`417baad4`)

### Fixes

- **brand**: rounded-square icon master and Android adaptive launcher icon (#684) (`894f549b`)
- power curve covers the ride's full length across sample gaps (#680) (`bf092b0a`)
- **cluster**: session lane survives openraft log reversion at rejoin and recovers from a dead lane (#676) (`dc33c34a`)
- live readout and graph average all samples in one 1 s update window (#678) (`6bdf5453`)
- **cluster**: bound catch-up batches and link writes; loop owns silent teardown; redial only absent links (#669) (`f7568bde`)
- **export**: write Android SAF content:// destinations through the document provider (#671) (`0835a144`)
- **ui**: drop the Estimate caption and shrink the Choose workout estimate card (#656) (`a1590635`)

### Refactoring

- **diagnostics**: catalogue lookups for the cluster log words (#670) (`4a7f6622`)

### Documentation

- regenerate the OpenProject work-package export for the DSN-09 record (#670) (`a893473c`)

### Tests

- **android**: keep Documents in R8 and list writeDocument in the JNI launch gate (#671) (`ec916c20`)

### Other changes

- Settings Backup & restore row and dialog (`0969e2d4`)
- drop the no-answer contention hint from the device overview (`ec13b76c`)
- fullscreen toggle button on the laptop ride screen (#658) (`47a18b34`)
## v0.1.28 — 2026-12-30

### Features

- **cluster**: three-bar link indicator, no Connect/Disconnect, no not reachable (CLU-19, NFR-55, issue 633) (`bb96924b`)
- **cluster**: one Devices table, captions and state words (issues 632-638) (`5e2001b0`)
- **cluster**: CS-11 — foreign peripheral use: proxied readings, routed commands, provenance (`7bdd4206`)
- **ui**: CS-13 — ride surfaces: role slot, every control, notices, chips (CLU-10/12/19, PLT-03) (`d1a09dd4`)
- **cluster**: CS-12 — Cluster screen: MEMBERS, QUORUM, LEASES, KNOWN and the notice band (`11d2a4da`)
- **cluster**: CS-10 — actions and the acknowledgement rule, the shadow log, finalise once (`75c5d9ac`)
- **diagnostics**: the read-only cluster log in Diagnostics (PLT-20, CLU-01, #639) (`ca765ec3`)
- **cluster**: CS-08 — inventory publish, refresh, leave, record-only, late trainer and the KNOWN section (`420b99a4`)
- **cluster**: BE — cluster link auto-connect, stable presence and link level in the snapshot (CLU-01, CLU-04, CLU-19, CLU-23) (`13a72648`)
- **cluster**: CS-07 — link measurement, score, reach and eligibility (`58402a12`)
- **cluster**: CS-09 — replicated session state (loro) and the late-joiner snapshot (`f0cad6e6`)
- **cluster**: CS-06 — per-peripheral on-demand permit, fencing and write authority (`a33f3dfc`)
- **cluster**: CS-05 — the replicated membership table, the quorum per N, the pair rule and the session fence (`4f0c8c76`)
- **cluster**: CS-04 — session transport and Raft plumbing (proto 4) (`4396d159`)
- **cluster**: CS-03 — session contract: ports, migration 40, DTO, fixtures (CLU-03/06/07/10/15/19) (`eb7d53fe`)
- **cluster**: CS-02 — domain session rules (§8.7.1–§8.7.3) in sb-domain (CLU-04/05/06/07/11) (`e3b2fbbf`)
- **cluster**: drop the replaced-value message (CLU-21/CLU-23, plan §10.12) (`61ab90f6`)

### Fixes

- **cluster**: keep deviceKindWord for the ride's device chips (CS-13) (`c47d895a`)
- **cluster**: CS-09 — never advance the peer's known document version on receive (`1628bd90`)
- **cluster**: CS-07 loopback rig waits for the converged table before comparing it (`f238448c`)
- **cluster**: CS-07 clippy — is_multiple_of in the scripted-profile test helper (`5753f096`)
- **ui**: clear the new-code findings the structural batch introduced (`90e4e676`)

### Refactoring

- **ui**: flatten the last two nested ternaries (typescript:S3358) (`f8c63781`)
- **ui**: declare the string and boolean props on SbElement (typescript:S7760) (`744f1ce9`)

### Tests

- **ui**: cover the resolved-notice helper's branches (CS-14) (`cabc9e07`)
- **ui**: CS-14 — browser proof of the cluster session surfaces (CLU-10/12/19, NFR-50, NFR-55) (`6ca488ea`)
- **cluster**: wait for the reach diagnostics to settle before comparing them (CS-07 rig flake) (`a918eb98`)
- **diagnostics**: cluster-log sweep skips clusterLog; manual-disconnect test injects the advert after the block (PLT-20, CLU-01, #639) (`9deb4076`)
- **cluster**: the laptop lane test asserts discovery refresh; auto-connect is the service's (CLU-01) (`d0a822b9`)
- **cluster**: CS-03 — rewind the library-upgrade and migration-journal fixtures past migration 40 (`9929ea96`)
- **cluster**: CS-03 — bump the laptop rehearsal schema-version constants to 40 (`507b3534`)
- **shell**: pin CURRENT_VERSION to migration 39 in the shell schema tests (`4dfc8d60`)
- **ui**: use the dedicated assertion matchers Sonar names (typescript:S5906) (`871fba68`)

### Chores

- **ui**: flatten the nested promise chains into async/await (typescript:S9381) (`c1dc83c6`)
- **ui**: reject command failures with a real Error carrying the ErrorDto (typescript:S6671) (`e036b157`)
- **ui**: extract the nested ternaries into independent statements (typescript:S3358) (`3f3a3782`)
- **ui**: read text props through a nullish-safe helper (typescript:S7760) (`bd0097c6`)

### Reverts

- **ui**: withdraw the S7760 text-prop helper until the component boilerplate is de-duplicated (`1f1a098f`)

### Other changes

- CS-01: dependency gate — openraft 0.10, loro 1.21, tokio behind sb-cluster/session (`ea0ccc86`)
## v0.1.27 — 2026-12-30

### Features

- **ui**: cluster link state on the Intervals.icu row (SYNC-16, CLU-23) (`9f388890`)
- **sync**: link owner gate, start-up reconcile, SyncLinkDto contract and the backup roundtrip (CLU-20/21, SYNC-15/16) (`10bdce13`)
- **retention**: prune the replication tombstones on the retention policy (Q60) (`71e11391`)
- **cluster**: engine releases the keystore key of a displaced link record (`f3152b55`)
- **cluster**: BE — link record, replicated sync config and converged upload state in the store (CLU-20/21, SYNC-15/16) (`94b5677a`)
- **ui**: History multi-select — checkbox column, filter-applies-first selection, batch Delete/Sync bar wide + compact (#419 UI) (`6f7a8311`)
- **ui**: SYNC-18 — the Discard/Save dialog after End workout for rides under five minutes (#588) (`b4de98ee`)
- **sync**: SYNC-08 §6 / DATA-09 — batch sync_rides and delete_rides + remoteTargets read (#419 BE) (`9b79cef5`)
- **be**: SYNC-18 — short-ride end decision: Discard or Save under 5:00 wall clock (`9f8898ed`)
- **cluster**: replication status UI — REPLICATION section, reconverged line, HLC line (CLU-23) (`de11d6b0`)
- **sync**: SYNC-13 remote delete at Intervals.icu — RemoteDeletePort, delete_ride_with_remote, audit, contract (#417) (`5dc8b5a7`)

### Fixes

- the InMemorySecrets Debug deadlock, the reopen clock test and the duplicates schema version (`e4ac87b0`)
- **cluster**: ten wrong pairing attempts per code (CLU-02, Q17) (`39469d05`)
- **ci**: pin NDK r30 (30.0.16248370), the latest stable — 31.0.16996043 is r31-beta1 (`c7f6b54b`)
- **ci**: pin the NDK by full version 31.0.16996043 — setup-ndk 404s on the r31 tag (`fd52c723`)
- **ui**: delete confirmations state the consequence and ask `Also delete in Intervals.icu` (#417 UI, #418) (`c5b964fa`)
- **be**: box the large SYNC-18 DTO variants for clippy (large_enum_variant) (`b698d2eb`)
- **sb-adapter-export**: parse the launch breadcrumb epoch with ? (clippy::question_mark) (`c3c31693`)
- launch breadcrumb per process start, Launch row names the newest start, first-paint e2e (`f62f89fe`)
- cold start paints first and shell state exists before the window (issue 563) (`4c348386`)
- **ui**: ride-details actions in the shared shell footer — Delete… · Export · Done (issue 416) (`f05d9757`)
- **ui**: EXPORT block on the diagnostics content edge; connection log only under Diagnostics (#410, #411) (`dd35c5c8`)
- notice actions follow the control mode — no Sim while already in SIM (NTC-04, #413) (`792c0b78`)
- **ui**: keep sync/audit back origins, ride context and scroll reset; audit-log wide table again (#409, #414) (`84588b4a`)

### Refactoring

- **ui**: split the Workout screen into concern modules (`8263af79`)
- **ui**: split the Settings screen into concern modules (`926fd836`)
- **be**: point the boot-budget guard and the docs at lane_runtime.rs (`0491f763`)
- **be**: extract the lane and tick runtime into lane_runtime.rs (`374ac66b`)
- **sb-app**: split flow.rs into 11 capability submodules (`4e79965f`)
- **ipc**: split sb-ipc lib.rs into domain modules (`0cfe50c8`)
- split scripts/check-android-build.py into scripts/android_build_gate package (`de08ecec`)
- NoticeActionSlots::count() — clear clippy::len_without_is_empty (NTC-04) (`54fcfd18`)

### Documentation

- **cluster**: regenerate the OpenProject mirror for the ten-attempt CLU-02 (`96308d26`)
- **cluster**: record the remaining 2026-12-29 decisions — link state part 2, permit and event model, ack and stickiness rules (`1625c867`)
- **planning**: record Q58 = a and the Q60 answer in the cluster-sync docs (`8fad2e3a`)
- **cluster-session**: record the operator answers Q62-Q67 (Q65 stays open) in the questions file and the plan (`0c9cd5be`)
- **cluster**: record the Intervals.icu link decisions of 2026-12-29 and plan the link-state slice (`e66c2c69`)
- **openproject**: DSN-10 moves to Specified (approved 2026-12-29) (`9edbcc7b`)
- **planning**: cluster-session plan — session roles, shared device inventory and mesh sharing (CLU-03…CLU-19) (`40adde69`)
- **cluster**: DSN-10 approved by the operator — record the sign-off (`df13ff14`)
- SYNC-18 — short rides under 5 minutes ask Discard or Save on End workout (#588) (`50436896`)
- refresh stale facts in README and architecture README (`9fae8d7e`)

### Tests

- **store**: cover the replicated configuration payloads and rebuilders (`927669b6`)
- **laptop**: keep the cluster command's data_version at the double's 37 (`38211e82`)
- **laptop**: the e2e rehearsal and the cluster command tests follow migration 38 (`20e1e967`)
- **laptop**: the schema service tests follow migration 38 (`ca8a03e4`)
- **store**: bring the store tests onto schema 38 (migration 0038, cluster_link_state) (`017e53ac`)
- **cluster**: the eight two-node link-state scenarios over real stores, and the clock of a reopened handle (`7a3a11de`)
- **cluster**: the engine releases the displaced link's keystore key on apply, and a refused delete stops the lane (`9a8c544d`)
- **ui**: cover the fallback arms of the touched readout and Devices helpers (`8999db55`)
- **ui**: follow the ten-attempt pairing budget in the fixture and e2e (CLU-02, Q17) (`36335a33`)
- **cluster**: link-state store tests, migration 38 docs and the REP_VERSION 2 expectations (`7737c140`)
- laptop notice_actions expects Sim refused once the ride is in SIM (#413, NTC-04) (`5eaf4057`)
- a second Sim tap in SIM is refused, not a silent re-acknowledge (#413, NTC-04) (`46199056`)

### Chores

- **ui**: read and write data-* attributes through dataset (typescript:S7761) (`702898bd`)
- **ui**: mark public static property lists readonly (typescript:S1444) (`4b306d43`)
- **ui**: prefer optional chain over guarded access (typescript:S6582) (`5875885f`)
- **ui**: use .at(-1) instead of [length - 1] (typescript:S7755) (`e36a0522`)
- **ui**: merge consecutive Array#push calls (typescript:S7778) (`c93a2cbe`)
- **ui**: merge duplicate module imports (typescript:S3863) (`37cda0a5`)
- **deps**: rusqlite 0.37->0.44, sha2 0.10->0.11, hkdf 0.12->0.13, getrandom 0.2->0.4 (`6e7c40a9`)
- **android**: regenerate the Gradle verification metadata for AGP 9.5.3 / Kotlin 2.5.0 (`1eeb6565`)
- **deps**: refresh Cargo.lock within ranges and the ui npm patches (`9ab1b6c3`)
- **ci**: temporary workflow_dispatch job to regenerate the Android Gradle verification metadata (`06fb99f9`)
- **ci**: temporary workflow to regenerate the Android Gradle verification metadata (`648646a2`)
- **android**: bump the build stack — Kotlin 2.5.0, AGP 9.5.3, Gradle 9.9.4, NDK r31 (`fe547a56`)
- **ci**: bump the GitHub Actions to their Node-24 majors (`a1a279b5`)
- **android**: record jackson-datatype-json-org 2.15.3 (tauri 2.13 android runtime) in Gradle verification metadata (`3daf2ae0`)

### Other changes

- Create CODE_OF_CONDUCT.md (`26849f6a`)
- SYNC-18 work package, amended rows, re-derived docs (#588) (`222d46d3`)
## v0.1.26 — 2026-12-29

### Features

- **ui**: issue 551 — power curve card on the finished-ride page (`88a492d6`)
- **brand**: StatsBiker app icon — laptop + Android launcher (`cc61df6f`)
- **domain,ipc**: single-ride best-effort power curve in the ride-detail contract (DATA-15, #551) (`271abbe3`)

### Fixes

- **brand**: render the app icons RGBA so the Tauri shell accepts them (`0ccc589c`)
- **ui**: issue 550 — devices & sync as one ride-log section (`98eca280`)
- **ui**: the heart-rate zone block rendered like the power-zone block (issue 548) (`4409f58d`)
- **ui**: move the interval (laps) table to the bottom of the ride page (#552) (`c70fda8c`)
- **ui**: remove the snapshot line and the ANA-10 rule from the ride page (#549) (`801fec7c`)
- **rc**: HR-zone bands carry share per-mille for the zone-table parity (Q35 = b, #548) (`d533875c`)
- **ui**: compact footer bar fills to the viewport bottom incl. the Android gesture band (#546) (`a80bc7fd`)
- **ui**: one blue for the ride-graph power trace and the wide table band (#547) (`7dc61336`)
- **android**: enable R8 minify/obfuscation in the release build (kotlin:S7204) (`f5875300`)
- **ui**: remove the "not connected — 1 more step" lines from Home (#555) (`c9b22cc3`)
- **ui**: number the contention hint once per page on Devices, Home and pre-ride check (Bluetooth 1, #553) (`5d55f04b`)
- **ui**: align the Retention dialog option rows and destructive row (F4, #545) (`0db5ebe1`)
- **ui**: one boot budget per start read, above the core's own bound (#543, F2) (`23eac555`)
- UI — cluster pairing: defined reason per outcome, titled error dialog incl. unknown (F1, #542) (`2d973e9d`)
- **devices**: controllable trainer takes the Control role when no device holds it; named role-refusal reasons (#554) (`792ac06f`)
- **cluster**: defined pairing failure reasons on every path (CLU-02, #542) (`0d3e6937`)
- **ui**: cluster — refused rows get Forget and Pair…, pairing refusal stays a note (CLU-02, #544) (`b3114458`)
- **cluster**: one code entry pairs both sides; a refusal never demotes a pairing (CLU-02, #544) (`5e482087`)
- **android**: complete the Gradle dependency verification metadata and drop the temporary workflow steps (text:S8569) (`980f6599`)
- **android**: commit Gradle dependency verification metadata (text:S8569) (`dc0ca6ff`)

### Refactoring

- **be**: extract the sync runtime into sync_runtime.rs; clear rust:S1612 in sb-shell-core (`62002804`)
- clear the remaining CRITICAL/BLOCKER Sonar findings (`0a6543ae`)

### Documentation

- **ui**: spell the Sync issue reference as 'issue 455' outside line comments (`470f085e`)

### Tests

- **shell**: stabilise the shell-sim timing flakes (`3dd9b1ab`)

### Build and CI

- **sonar**: wait for the SonarQube Cloud quality gate and fail the scan job when it is not OK (`d125d7bb`)
- import the Rust and UI lcov reports into the SonarCloud scan (`9d28bd98`)
- **android**: drop committed metadata before the metadata generation build (temporary) (`bb3d78cc`)
- **android**: regenerate verification metadata with --rerun-tasks (temporary) (`76d813c1`)
- **android**: exclude rust build tasks when writing verification metadata (temporary) (`6c46c7f4`)
- **android**: temporarily write Gradle dependency verification metadata (text:S8569) (`a3e158a6`)

### Other changes

- Record a failed cold start as an error report with boot phase timings (PLT-25, #543 follow-up) (`0fc4e48b`)
- Fix UI: Change role sheet offers every role per the DEV-04 rule + named refusal copy (issue 554) (`088e8e7f`)
## v0.1.25 — 2026-12-28

### Features

- **ui**: start surface with the app logo (#508, F1.1) (`53963b2b`)

### Fixes

- **sonar**: fix the 2 bugs + 2 vulnerabilities on main, exclude migrations and vendored Android Java (`900653e2`)
- **ble,app**: remembered device identity survives a changed platform address (F5) (`960884a8`)
- **ui**: pair failure is a titled error dialog with the named reason and a bounded wait (F3) (`0a60d02e`)
- **ble,app,ipc**: name the adapter's connection limit instead of another program (F4) (`4cace78d`)
- **ble,app,shell**: forget is per device — disconnect only the forgotten link (F6) (`3ad3e346`)
- **ui**: connecting state on Devices, pre-ride check and rail foot from one shared status model (F2) (`b742a223`)
- **ports**: a capability refusal (no radio, no OS settings route) answers no pair reason word (F3) (`9b121ef7`)
- **ble**: name the connect/pair failure reason and keep the OS text out of the DTO (F3) (`43f3439c`)
- **devices**: release the port before answering a lane connect and refresh the read cache (F1) (`5ec72c53`)
- **devices**: forgetting a reconnecting device leaves the live link up (F1) (`31a9f91e`)
- **devices**: start auto-connect — one connect owner, retry at rest, no dropped links (F1) (`8eddecb1`)
- **store**: write transactions take the write lock up front (BEGIN IMMEDIATE) (#518) (`b224ee52`)
- **ui**: cluster copy names the local network (issue 516) (`396ce8c1`)
- **shell**: name and bound session-lane calls, run blocking sync HTTP on a sync engine (#518) (`0f252837`)
- **ui**: F8 — pairing progress (bus ring + word) and the failure reason in the dialog (#515) (`15a55b2d`)
- **cluster**: carry the pairing outcome in the contract (#515, F8) (`efebe1d9`)
- **cluster**: state the TTL invariants in a const block (clippy assertions_on_constants) (`2077fc79`)
- **cluster**: hang the peer TTL on the advertised record (#514) (`a3ff742e`)
- **ui**: cluster row action sits on the row instead of a second line (issue 513) (`bfbfcf78`)
- **ui**: cluster scanning line in the row rhythm (issue 512) (`f4d5fa95`)
- **ui**: ride-start card buttons span the card content width (#511) (`e12eb0eb`)
- **ui**: Settings back is the route table's static home (issue 510, F3) (`559b3e1b`)
- **cluster**: keep the discovery scan always on, renew the look every 5 s (#509, F2) (`75b9e23f`)
- **ui**: boot deadline ends a start that hangs on „Starting…" (#507, F1) (`f86462f7`)

### Documentation

- regenerate the OpenProject work-packages export after the DEV-07/DEV-11 amendment (`af5ab55f`)

### Tests

- **shell**: read session_lane_job after the lane reset in the sync-pass test (#518) (`d71db74b`)
- **apps**: wait for a finished runner attempt in three_tap (#518) (`6f4b674c`)
- **shell**: wait for the due cadence GET of a runner pass before counting requests (#518) (`33717751`)
- **ui**: cover the pure DTO helpers' fallback arms (coverage headroom for the boot deadline PR) (`af2c6f8a`)

### Chores

- **docs**: regenerate the OpenProject work-packages CSV after the requirement amendments (F3) (`963f147c`)
- **repo**: refresh the coverage check after the Coveralls re-run (`2b15225a`)
- **repo**: drop committed LLVM coverage profiles and ignore them (`5f054f63`)
- **ui**: spell issue 507 without the hash in source comments (token lint reads #507 as a hex colour) (`cdaa830c`)

### Style

- cargo fmt (`540ba73a`)
## v0.1.24 — 2026-12-28

### Features

- **cluster**: show the scanning state in NEARBY with the shared busy ring (#499) (`062e2c4b`)
- **cluster**: carry the discovery state in snapshot, view and DTO (#499) (`0311bd4b`)
- **ui**: Settings hub in five sections with pref rows (#497) (`5048b426`)
- **ui**: label the localNetwork capability row in Diagnostics (#494) (`21af4f03`)
- **diagnostics**: add the localNetwork capability row for the cluster's LAN discovery (#494) (`5058b059`)

### Fixes

- **ui**: stack the phone header subtitle under the title (issue 495) (`e1bb37fe`)
- **ui**: write the issue number without a hash in UI comments (token lint) (`3ae87f3c`)
- **cluster**: offer the permission jump on the cluster error screen (#493) (`a53d1c3b`)
- **cluster**: reopen the cluster service at runtime after a failed start (#492) (`e64074d6`)

### Tests

- **ui**: cover the Settings hub edge paths for the coverage gate (#497) (`d87f67e5`)
- **shell**: the fresh sim probe reports localNetwork allowed (#494) (`0bff9452`)
## v0.1.23 — 2026-12-27

### Features

- **cluster**: Cluster-Sync replication core — full copy and convergence over the trust channel (CLU-20, CLU-21, CLU-22, PLT-06) (`fe86d322`)
- **ui**: unfinished ride visible at top of Home and gated start paths (#462) (`05a70ef9`)
- **ui**: Settings Sync card shows one line per destination (#456) (`133cb29c`)
- **sync**: per-provider sections with own key/token, options and Disconnect (#455) (`0734623c`)
- **sync**: per-destination credentials, probe and disconnect (#455) (`15a5a2cb`)

### Fixes

- **ui**: the cluster fixture transport carries the replication object on a newly paired peer (`db2ecfe4`)
- **android**: look up discoverServices' API 34 Executor overload by name (#459) (`cc4feacb`)
- **android**: cluster NSD confirms the registration and names the failing step (#459) (`1fb1108e`)
- **android**: safe-area bridge reads decor-view insets through a JS pull (#457) (`d01f70e0`)
- **ui**: error screen Close action and Android back clears the error (#463) (`271667de`)
- **ui**: Workouts compact mounts the phone tab bar as its footer (#458) (`8338ab33`)
- **ui**: setup numbers apply on input, drop the Set cells (issue 460) (`680d67c1`)
- **be**: save_settings writes the FTP without a selected workout (issue 461) (`0bc3f741`)
- **shell**: submit the repriced FTP target from the session lane to the I/O lane; snapshot literal in ipc test (`a5ef6cc3`)
- **flow**: pump before tick and record failovers only to a ready source (#467) (`82247427`)
- **ble**: recover the reconnect ladder, notification pump and radio cache (#467) (`12398a5a`)
- **ui**: live ride graph — y scales follow the scene, HR axis fixed 60–200 bpm (#466) (`d303f839`)
- **sync**: keep issue refs out of generated IPC comments (token lint) (`8e74b6cb`)

### Refactoring

- **domain**: a switch while the link reconnects is accepted at once; the port write follows the reconnect (`3505fafe`)

### Documentation

- repo maintenance — README, style guide, arc42 architecture (`e3c83fac`)
- Cluster-Sync Replikation — Plan und Fragen Q58-Q61 (`d8ac05c9`)

### Tests

- **domain**: mode switch rule — WKT-17/18, DEV-08 and the operator answers 2026-12-27 in the domain (`ffd3959d`)
- **cluster**: raise the replication coverage — store edges, engine failures, format-3 restore, seed rule for re-created templates (`0d3ac607`)
- **ui**: the cluster refusal checks expect the protocol-2 and schema-36 words of the fixtures (`106949f0`)
- **shell**: the rewind helpers of the rehearsal and the library upgrade drop the migration-36 tables (`eaac3947`)
- **domain**: pin notice resolution, words, actionability, reopen and phase rules (`1d8314b9`)
- **domain**: pin connection-log round-trip, record snapshot, ride and gap rules (`36cdda10`)
- **domain**: plan validation, plan content hash and block time (`5702378d`)
- **sb-domain**: cover the setpoint reconnect/resolve corners and the fault clearance branches (`5ef040fa`)
- **ui**: cover the laptop-shell paths ride (SIM/ERG) → settings → rail → devices and back (`9ed533ba`)
- **sb-domain**: simplify matrix assertion for clippy (`a4dbc148`)
- **sb-domain**: cover the DEV-05 state matrix, source priority and signal word (`e79d16b7`)
- **domain**: settings rules in the domain; FTP/max-HR act on the running ride at once (`6f47dfae`)
- **domain**: SIM gear rules — remembered gear, selection target and the watt-learning ledger (WKT-26) (`cc18fd16`)
- **reconnect**: cover the detached failure paths and Next while reconnecting (#467) (`7f4345fc`)
- **ui**: guard-arm cases on the ride instruments (#466) (`4c07ea6a`)
- **e2e**: the free ride's heart-rate marker reads the fixed 60–200 axis (#466) (`c3ce9dea`)
- **sync**: cover the per-provider fallbacks and drop dead harness branches (#455) (`b5801f69`)
- **sync**: cover Strava/Garmin probe failure branches (#455) (`866b231a`)

### Build and CI

- **domain**: domain tests only — 95 % line-coverage gate for crates/sb-domain (`0734eee2`)

### Chores

- drop the local ui/node_modules symlink from the tree (`89fa6bd3`)

### Style

- **domain**: rustfmt sim.rs (`8d323c8a`)
## v0.1.22 — 2026-12-27

### Features

- **cluster**: wire the seven cluster commands and the Android NSD bridge (`6dc5e24`)
- **ui**: cluster device management screen with pairing code and trust list (`ff2a362`)
- **cluster**: Cluster-Sync-MVP core — identity, mDNS discovery, pairing/trust, LAN connection (`7319b9b`)
- **sync**: BE-87 — the v0.4 Linux rehearsal in the e2e job (DATA-10, PLT-09, WKT-25, SYNC-01…SYNC-09, SYNC-13, SYNC-16, NFR-64) (`a8f7556`)

### Fixes

- **android**: resolve NSD services through the API 34 Executor overload (`50128db`)
- **cluster**: keep ClusterDiscovery for R8 and teach the APK launch gate T9 (`2e20e24`)
- **cluster**: log a sent frame before writing it; cover more core branches (`efd65b7`)
- **cluster**: correct the roll remainder expectation in the pairing-view unit test (`e303f31`)
- **cluster**: record refusals before the wire answer; raise coverage of the core (`0315809`)
- **cluster**: gate the LAN smoke test off Android; raise coverage of the transport and discovery adapters (`ae06eaa`)
- **cluster**: bump the Linux rehearsal's schema-version constant to 35 (`06c705c`)

### Documentation

- **cluster**: Cluster-Sync-MVP plan — LAN device management (discovery, pairing, connection) spec + contract (`a8db1e7`)

### Tests

- **cluster**: cover the cluster runtime paths and the lane shutdown grace (`70627c4`)
- **ui**: tighten cluster branch coverage and fixture session guards (`ec02d5e`)
- **cluster**: cover the cancelled-mid-pairing refusals and the poisoned fake locks (`b9de3ee`)
- **cluster**: close the remaining coverage gaps in the core (`bbd001e`)
- **cluster**: cover the malformed-pairing, scripted-peer and keepalive branches (`61db198`)

### Style

- **cluster**: name the scripted-reply type in the pairing failure test (`12e321c`)
## v0.1.21 — 2026-12-27

### Features

- **ui**: UI-50 — imported templates in the library: source, source removed, the refused count (SYNC-17) (`3bd75f7`)
- **sync**: BE-86 — the Intervals.icu workout import behind the template/library switch and the source-removed state (SYNC-17) (`4bacee8`)
- **sync**: BE-85 — structured-workout import matched by source id, updated in place, refused constructs counted (`421d3b8`)

### Fixes

- **ui**: Workouts kompakt — ganze Kachel tippbar, ein Graph, Choose in der Kachel (#439) (`f934094`)
- **ui**: pin every compact footer bar to the screen bottom (ISSUE-438) (`6022285`)
- **android**: the system back walks the shell's back edges instead of closing the app (#437) (`a2fcc22`)
- **ui**: keep the issue number out of the token lint's colour pattern (issue 434) (`d75b01d`)
- **android**: "Open settings" reaches Kotlin in the release APK, and a refusal says why (#434) (`fecd7e7`)
- **ui**: Setup YOUR NUMBERS as one editable stepper — typed FTP and max HR (#432, #433) (`110691c`)
- **ui**: issue 431 — the denied setup row is one box with its Open settings / Retry inside (`a8846e6`)
- **android**: issue 430 — the WindowInsets bridge writes --sb-inset-top/--sb-inset-bottom into the WebView (part 2) (`bef9192`)
- **ui**: reserve the Android system-bar insets in the app shell (issue 430) (`7e551d0`)
- **android**: name tauri-plugin-dialog in the phone root so DialogPlugin lands in the APK (`fca967a`)

### Tests

- **ui**: cover ExportFlow, Summary, Settings, Home, ZoneProgressBar and WorkoutProfile guards (`15e503a`)
- **ui**: cover the shell's edge paths and the remaining screen guards (`bd09e46`)
- **ui**: cover the remaining safe-area and prop-getter paths (issue 430) (`67d58dd`)
- **sync**: BE-86 — cover the empty shapes of the workout document (SYNC-17) (`0b8242b`)
- **sync**: BE-86 — cover the read's transport failure, the pace target, the store's empty fingerprint and the ports' request redaction (SYNC-17) (`a74aab5`)
- **sync**: BE-86 — cover the workout-doc parser's refusal shapes and the store's import port errors (SYNC-17) (`5e8d693`)
## v0.1.20 — 2026-12-26

### Features

- **platform**: PLT-25 Error reports — capture crashes, a screen that shows them, diagnostics errors section (`89843a2`)

### Fixes

- **android**: T7 accepts the aapt2-resolved qualified SbApplication name in the packaged manifest (`a8ab3b5`)
- **android**: Os.sysconf(OsConstants._SC_PAGESIZE) — the Os API takes the OsConstants int (`2cb904f`)
- **android**: read the page size through Os.sysconf("SC_PAGESIZE") — OsConstants has no SC_PAGESIZE field (`fb772f6`)
- **ui**: keep the diagnostics log-row selector intact; the Error reports entry row carries its own class (`7576b2d`)

### Tests

- raise PLT-25 coverage — hook integration test, error-store failure paths, UI error branches (`8f0457a`)
## v0.1.19 — 2026-12-26

### Features

- **sync**: UI-49 — the ATHLETE VALUES control, the proposal dialog and the Garmin destination tile (SYNC-15, SYNC-10, NFR-45) (`b3475c0`)
- **sync**: BE-84 — athlete-value sync: a remote FTP arrives as a proposal, accept is a confirmed FTP write, direction per destination (SYNC-15, NFR-45) (`cd8b416`)
- **sync**: BE-83 — the Garmin Connect client (pull-only, JSON and FIT) and the import run with de-duplication (SYNC-10, DATA-11, DATA-07) (`5a93612`)
- **sync**: BE-82 — a Garmin activity becomes the native ride record — one conversion, provenance kept (SYNC-10, DATA-11) (`05aa88b`)
- **ui**: the Strava destination row and the Field mapping sheet (UI-48, SYNC-11, SYNC-12) (`681de0a`)
- **sync**: BE-81 — the per-destination field mapping — name, description, privacy, sport type (SYNC-12) (`1d856f9`)
- **sync**: BE-80 — the Strava ride upload destination behind the same queue (SYNC-11) (`b250e8f`)

### Fixes

- **android**: 16 KB page-size link flag, apk_launch_test.py as the launch gate (`d0b9b58`)

### Tests

- **ui**: UI-49 — cover the athlete-value edges and the dropped late answers (SYNC-15, SYNC-10) (`01d001f`)
- **sync**: BE-84 — cover the athlete-value failure curves, the parse edges and the restore round trip (SYNC-15, NFR-45) (`1157439`)
- **sync**: BE-83 — the failure curves of the Garmin client and the import run's refusal paths (SYNC-10) (`7570b98`)
- **store**: BE-82 — the diagnostics tests' schema version constant is 32 (SYNC-10, DATA-11) (`83c436a`)
- **sync**: BE-81 — the restore of the field mapping and the corrupt-source branches (SYNC-12) (`360cdd9`)
- **sync**: BE-80 — the per-destination wiring, the Intervals destination guard and the Strava helper branches (SYNC-11) (`f3e3b25`)
## v0.1.18 — 2026-12-26

### Features

- **phone**: BE-104 — the suspended-radio statement: the shell notes the OS suspension, the core raises a standing notice (PLT-22, DEV-06, PLT-12, PLT-21) (`ad2d508`)
- **phone**: BE-103 — reopen into the same ride with an app_restart gap after a system-initiated kill (DATA-01, DEV-06, PLT-22, CAP-07 AC5) (`9ba7d9d`)
- **ui**: BE-102 — the workout screen holds the display awake while it is visible (set_screen_awake, PLT-22) (`c6e99d5`)
- **android**: BE-101 — set_screen_awake keeps the workout screen awake (FLAG_KEEP_SCREEN_ON on the activity window, PLT-22, D-APK-12 (4)) (`2ed8e17`)
- **android**: BE-100 — the recording foreground service: start on the ride, ride-state notification, partial wake lock, stop on finish (PLT-22, PLT-21, PLT-12, §8.11) (`6e8fb03`)
- **android**: BE-99 — the recording foreground service's manifest and build surface: POST_NOTIFICATIONS, FOREGROUND_SERVICE(_CONNECTED_DEVICE), WAKE_LOCK and the .RideRecordingService element (PLT-22, PLT-12, D-APK-12) (`c3a809e`)
- **store**: BE-98 — the release android job ships statsbiker-<v>-android-arm64-v8a.apk + .sha256 as a release asset (PLT-01, CAP-07 AC1, D-APK-8) (`4c1f84b`)
- **store**: BE-97 — release signing from GitHub Secrets, the signing config and the signer assertion (PLT-01, D-APK-8, Q53 = a) (`40f743f`)
- **store**: BE-96 — the Android credential store behind SecretPort (SYNC-09, Q41 = a, Q57 = b, D-APK-7) (`615f0fc`)
- **android**: BE-95 — ble on Android: btleplug's Java/JNI part in the app, init from the activity, the radio APK (PLT-01, PLT-12, D-APK-6) (`5a53c09`)
- **ui**: UI-51 — the setup screen's denied row offers Open settings (open_permission_settings) (`1dfe8b1`)
- **android**: BE-94 — sb-adapter-android: the Android host probe, the permission rows and ask_permission (PLT-21, PLT-12) (`734047f`)
- **android**: BE-93 — the manifest declares the Bluetooth and location permissions, the optional BLE feature and btleplug's ProGuard keep rules (`358e84d`)
- **android**: BE-92 — gen/android committed from the job's artifact; the job asserts the committed tree and stops generating (`945e9ca`)
- **shell**: BE-90 — sb-shell-phone: the phone app root, tauri.conf.json and the Android cross-compile check (PLT-01, D-APK-2, D-APK-3, D-APK-5, Q55 = c) (`d4b10f3`)
- **shell**: BE-89 — commands.rs and run(context) move into sb-shell-core; the laptop root keeps main.rs and its run() entry point (`f7ff028`)
- **shell**: BE-88 — sb-shell-core, the shared shell library at layer 4; the laptop app root moves to layer 5 (`3fe4243`)
- **ui**: the setup screen — 08 Setup / L06 Setup (UI-47, PLT-21, PLT-15) (`96b5ccb`)
- **setup**: BE-79 — the first-run step and the athlete-values capture (PLT-21) (`7af8c8b`)
- **setup**: RC-13 — the setup contract (PLT-21, DSN-08) (`e9d6645`)
- **ui**: state capability rows from the one capability read (UI-46, PLT-12) (`d3efece`)
- **ui**: diagnostics screen — phone and laptop (UI-45, PLT-10, PLT-12, DSN-09) (`d27a7af`)
- **diagnostics**: BE-78 — the diagnostics read and the capability matrix (PLT-10, PLT-12, DEV-10) (`03ed59c`)
- **diagnostics**: RC-12 — storage_dto and capability_row_dto constructors for BE-78 (`a182c54`)
- **diagnostics**: RC-12 — the diagnostics and capability contract (`049cdb6`)
- **ui**: UI-44 — the backup and restore flow (DATA-10) (`cefefa7`)
- **ui**: UI-42 — Settings Backup & restore entry and Restore starter workouts (DATA-10, WKT-25) (`58d655f`)
- **app**: BE-70 — schema status and pre-migration rollback commands (PLT-09) (`701a46a`)
- **store**: BE-69 — schema version, a pre-migration backup and the documented rollback (PLT-09, NFR-24) (`b36125f`)

### Fixes

- **android**: BE-100 — AndroidRecording holds a Send + Sync bridge so the shell can share the port (PLT-22) (`5353ebb`)
- **android**: BE-99 — aapt2 dump xmltree prints the namespace URI, the merged class name and numeric false/flag values; assert those (PLT-22) (`d17cd0d`)
- **android**: BE-93 — aapt2 dump badging indents uses-feature lines under feature-group; allow leading whitespace (`92339e1`)
- **android**: BE-91 — aapt2 dump badging prints minSdkVersion, not sdkVersion (the APK built and the version assertions passed) (`4edac57`)
- **shell**: BE-89 — the two dialog commands take AppHandle<R> so the shared run<R> compiles for any runtime (NFR-56) (`7ebf424`)
- **shell**: BE-89 — Builder::<R>::new(); with wry on, Default exists only for Builder<Wry> (NFR-56) (`f68f8f4`)
- **shell**: BE-89 — Builder::<R>::default() so run(context) stays generic over the runtime (NFR-56) (`9be3dc4`)
- **sync**: probe the connection after a saved key and show the BLE/ANT+ tones and spinner (V17-3, V17-4) (`88d1885`)
- **sync**: put Sync now in the laptop footer and never render key characters (V17-1, V17-2) (`410e9fb`)
- **sync**: the ride's sync row carries the ride's own word once the destination is configured (V17-5) (`0b37fb4`)
- **diagnostics**: BE-78 — gate the free-space read off Windows (PLT-10) (`e339d7a`)

### Documentation

- **planning**: BE-105 — the PLT-22 device acceptance checklist: the screen-off ride, the notification, the suspended radio and the reopen after a kill (PLT-22, CAP-07 AC5) (`4029dc9`)
- **planning**: BE-103 keeps the plan's text to the code card — the Task Manager Stop case is BE-105's checklist (`f8d2322`)
- **planning**: Q53–Q57 answered 2026-12-25 — identifier de.xy8000.statsbiker, PLT-22 as Phase E (BE-99 … BE-105) (`861ec97`)
- **planning**: the Android/APK slice — phone shell, Android build in Actions, APK as a release asset (PLT-01) (`56ceebd`)
- **planning**: Q39 — DSN-08 and DSN-09 approved, priority Export/Import → App → Cluster → Strava (`23d6357`)

### Tests

- **phone**: BE-91 — run the default-build phone binary so main.rs is covered (Coveralls diff gate on the new app root, PLT-01) (`73c2987`)
- **ui**: the e2e key-save flow closes the dialog and shows the probe's answer (V17-3) (`c9d5f85`)
- **ui**: cover the component property getters so the reported ratio holds (V17-5) (`95c3679`)
- **setup**: cover the probe defaults, the log double and the loud shell errors (BE-79, PLT-21) (`b968886`)
- **sb-ipc**: cover the live-row and session projections so the reported ratio holds (RC-13, PLT-21) (`4705a6b`)
- **diagnostics**: BE-78 — cover the sync queue entries, the malformed report lines and the missing database (PLT-10, DEV-10) (`9e8ba10`)
- **diagnostics**: RC-12 — exercise Debug, Clone and PartialEq on the diagnostics DTOs (`4cfcb4d`)
- **ui**: UI-44 — cover the out-of-range clock refusal of backup_preview (DATA-10) (`51e4826`)
- **shell**: BE-76 — e2e: no third-party call by default (PLT-11, PLT-05, NFR-22) (`0f9b835`)

### Build and CI

- **android**: BE-91 — the android (apk, aarch64) job builds the unsigned sim APK, asserts it with aapt2 and uploads it (PLT-01, D-APK-4, D-APK-5) (`9e0da53`)
## v0.1.17 — 2026-12-24

### Features

- **app**: BE-73 — backup to a chosen path and restore into a fresh data directory (`ffb5cfc`)
- **store**: BE-72 — restore the full-store document into a fresh instance (`eadb676`)
- **store**: BE-71 — full-store export document v2 with the sync sections (`4933373`)

### Fixes

- **testkit**: move the panicking-double unit tests below the items (CI clippy items_after_test_module) (`a74a0d1`)
- **store**: BE-72 — verify every finalisation row and the restore error paths (`8312830`)

### Tests

- **shell**: BE-77 — e2e: three taps with sync on and the destination unreachable (PLT-15, PLT-05) (`ad3e484`)
- **shell**: BE-75 — the ride's own sync word on history and the offline proof (PLT-05, SYNC-07) (`5470904`)
- **app**: BE-73 — cover the backup scanner and the restore error paths (`a75219e`)
## v0.1.16 — 2026-12-24

### Fixes

- **ui**: shared 40 px accent header band for the wide interval table (#347) (`700743b`)
- **shell**: hold the device lane's wake mutex in submit (missed wakeup, coverage flake) (`bfc0343`)
- **ui**: hide the SIM gear stepper's label line, 44 px like the watt stepper (#349) (`8e6c453`)
- **store**: release the test borrow before dropping the connection (#348 CI) (`36b920c`)
- **store**: retry the migration lock across the migration-run budget (#348 CI) (`f8d651b`)
- **workout,core**: free ride renders the workout composition without plan/target (#348) (`1ed81e1`)
- **workout**: planned ride in SIM shows and writes the SIM gear 0..=9 (#346) (`b0fe4fd`)
- **core**: clippy-clean record-only round-trip helper and refresh OpenProject mirror (#345) (`4d1a730`)
- **core**: record-only SIM→ERG on planned rides without a trainer (#345) (`3b37d8a`)
- **ui**: Settings Sync card as the entry into the Sync screen (issue 344) (`2841d0f`)

### Refactoring

- **core,ui**: share intent, pump and reconnect helpers, drop dead bindings (`98c9ed9`)

### Documentation

- **penpot**: issue 347 screenshots of the summary tables (1440x900, 390x844) (`ff15f0f`)
- **penpot**: issue 346 screenshots of the planned ride in SIM (390x844, 1440x900) (`0da63ce`)

### Tests

- **shell**: stabilise the blocked-lane timing windows (#347 CI) (`659d5fd`)
- **shell**: let the device-lane sink count the handled completion (#349 CI) (`22415f4`)
- **store**: use match instead of err().expect() to satisfy clippy (#348 CI) (`af42427`)
- **store**: cover the expired migration-lock budget branch (#348 CI) (`e096449`)
## v0.1.15 — 2026-12-23

### Features

- **ui**: the Disconnect sheet — queue counts and the fate of the data (UI-41) (`ef19baa`)
- **ui**: the conflict sheet and the upload-failed retry-and-repair sheet (UI-40) (`23b5e26`)
- **ui**: audit log view and the ride's sync state on History and the detail (UI-39) (`09b7e3b`)
- **ui**: credential entry and the credential-rejected state (UI-38) (`c130667`)
- **ui**: UI-37 — the Sync screen (L10 Sync / 12 Sync): destination, the Ride upload switch, the queue and Sync now (`1033565`)
- **ui**: UI-36 — sync ipc surface, fixtures and the sync route (`6f45f12`)
- **sync-core**: BE-65 follow-up — wire the remote-check cadence into the shell's sync run and sync_now (`d638b5b`)
- **sync-core**: BE-68 — e2e: the sync core rehearsal (finish → queue → fake Intervals.icu → restart → ladder → 401 → replace key → repair → duplicate → conflict → delete) (`871f343`)
- **sync-core**: BE-67 — app/store: deletions propagate as tombstones (`0fadbc0`)
- **sync-core**: BE-66 — app/shell: conflict resolution — keep local, keep remote metadata, detach (`a35b494`)
- **sync-core**: BE-65 — store/ports/app: the remote check and the conflict record (migration 0023) (`44ad3e8`)
- **sync-core**: BE-64 — app/shell: manual re-sync and repair per ride and destination (`43b5670`)
- **sync-core**: BE-63 — app/store: duplicate suppression before upload (already synced, same content hash) (`5e83293`)
- **sync-core**: Disconnect (Q42 = a) — sync_disconnect, Shell::disconnect and the disconnect command (`cd6883c`)
- **sync-core**: BE-62 — shell: sync runner thread, commands and the ride's upload facts (`37aa248`)
- **sync-core**: BE-61 — app/store: the credential record and rotation (reference plus last four, never the key, migration 0022) (`5310f5b`)
- **sync-core**: BE-60 — app: the sync run (enqueue on finish, due run, ladder and Retry-After, auth stop) (`9fd3b4f`)
- **sync-core**: BE-59 — SecretPort and the keystore adapter (sb-adapter-secret, keyring) (`5e171a1`)
- **store**: BE-58 — the sync queue, per-ride sync state and the audit log (migration 0021) (`9a8b030`)
- **sync-core**: RC-11 — the sync queue, per-ride state, audit log and credential contract (`e176c0c`)
- **store**: BE-74 — restore starter workouts by starter identity, never overwrite an edit (`5b14248`)
- **sync**: BE-57 — the shell upload seam — one stored ride uploads to the local fake server (`e05e030`)
- **sync**: BE-56 — the one-shot ride upload — switch enforced, stable external_id, outcome mapped (`2dbc1f1`)
- **sync**: BE-55 — the Intervals.icu activity upload client behind the upload port (ureq + rustls) (`9e8b3c8`)
- **sync**: BE-54 — sb-testkit: a local fake Intervals.icu HTTP server for the sync tests (`65dd9f0`)
- **sync**: BE-53 — the four sync switches as stored settings, all off at first run (migration 0020) (`1eebd0b`)
- **sync**: RC-10 — the sync switch and ride-upload sb-ipc contract (`95422b9`)

### Fixes

- **store**: seed starters by identity so Norwegian lands on upgrade (`fb92b1f`)
- **sim**: a missing sensor connect must not drop the linked trainer state (issue 334) (`0da129b`)
- **ui**: keep rail foot and L08 Devices current from the registry (issue 334) (`bb1e808`)
- **core,ui**: SIM gears 0..9, learned watts per gear and the ERG→SIM selection (#331) (`31fa886`)
- **ui,core**: the live graph extends past the plan end with the core's plan clock (#332) (`d9e08fe`)
- **ui**: breathing room above the ride graph, one step less bottom padding (#327) (`7aecb18`)
- **#325**: standing sensor-stale notice and per-device background reconnect (`a7ae3f5`)
- **#324**: ramp endpoints in profile, plan fill and ride target labels (`48591ad`)
- **#323**: HR trace as a historical line in the ride graph (`b68d1c0`)
- **sync-core**: BE-65 — count a conflict only while the ride is in the conflict state (`415478e`)
- keep the ride mounted through refused commands and failed polls (`c5edd30`)

### Documentation

- regenerate the OpenProject mirror for the WKT-24 amendment (`e81e99f`)
- **#325**: HR-stale screenshots for the PR body (1440x900, 390x844) (`9536414`)
- **#324**: ramp screenshots for the PR body (1440x900, 390x844) (`28a0b24`)
- **planning**: record answers Q39, Q42, Q44, Q46–Q52 and the DSN-07 sign-off (`238b54a`)
- **architecture**: ADR-0023 — the sync tables are not ride tables (amends ADR-0004) (`37f41d6`)
- **planning**: v0.4 Connect — Linux slice plan, the Q37–Q45 answers and the new questions Q48–Q52 (`42a154f`)

### Tests

- **ui**: cover remaining Devices live-cell and value-cell lines for coverage (issue 334) (`7b2419c`)
- **ui**: cover rail visibility refresh and state poll rejection paths (issue 334) (`62112af`)
- **core,ble**: cover the free-ride notice gear switch and the 0x2AD6 range read (#331) (`6633db3`)
- **ui**: cover the ride graph guard arms so the aggregate coverage holds (#332) (`d772ff3`)
- **ui**: cover the untouched edge paths so the coverage ratio stays above the base (#327) (`fd9dde6`)
- **#325**: the strap link loss now reads reconnecting on the next ride tick (`d629748`)
- **#324**: cover the overview's unresolvable-block watt fallback (`4b78149`)
- **ports**: cover the PortError retry-advice display lines (`280a8a1`)

### Style

- **shell**: rustfmt the UI-37 earlier-rides seam and its test (`a459a80`)
## v0.1.14 — 2026-12-22

### Features

- **#285**: Norwegian 4 × 4 as the fifth starter session (`222a034`)

### Fixes

- **#292**: fresh-store startup test waits generously for Ready (`bc80ee3`)
- **#284**: Scan-sources divider starts at the card content edge (`21b0bee`)
- **#283**: Playwright-Timeouts straffen (15 s Test, 3 s expect, 5 s Action/Navigation, 15 s webServer) (`44e9be1`)
- **#281,#282,#286**: start window first, multi-instance store, honest BLE contention note (`d19e09b`)

### Documentation

- **openproject**: regenerate the mirror after the DEV-11 wording change (`93aec96`)

### Tests

- **#281**: pin the grace/detach branches that made service.rs coverage flap (`ccee011`)

### Other changes

- Cover the default-build shell surface and the lane/detached trainers (`a7e09ff`)
- Fix Tauri async command Result rule for the five read commands (`616c190`)
- Refresh OpenProject export after the §8.9 refusal-rule docs update (`165a9f2`)
- Fix #280: async commands, one session owner, no I/O under state, no dropped scale tap (`567e732`)
## v0.1.13 — 2026-12-21

### Fixes

- **graph**: one chart token source, continuous/stale traces, plan clock, playhead markers (`f45fbbf`)
- **shell**: page gutter for every page, Workouts Choose footer, Ready-to-ride GO footer (`ad623b9`)
- **pair**: scan spinner in the source row, async pairing with busy tile/sheet, always-on Connected (`46e5a92`)

### Tests

- **graph**: freeze the e2e clock before Next so a poll cannot revert it (`19548bd`)
- **pair**: cover the new busy/connected branches, delayed-pair fixture and two-hop sheet spinner sync (`5c63006`)
## v0.1.12 — 2026-12-21

### Fixes

- **ui**: table inline padding, accent header band, error Details toggle (v0.1.12) (`c8e4056`)
- **shell**: Wide Ride-start card clipped left — shell bleed mode instead of negative margin (ISSUE-257) (`05d47a9`)
- **shell**: wide footer is the Workout bottom bar (ISSUE-258) (`84a06b8`)
- **shell**: flush wide header bar, content keeps its 24 px inset (ISSUE-262) (`cfeeee2`)
- **pair**: scanning animation on the Scan sources rows (ISSUE-255) (`ab45b99`)
- **ble**: keep the peripheral cache, rediscover stale characteristics (ISSUE-256) (`08e9d75`)

### Documentation

- **ui**: README section for findings A (ISSUES 255 / 257 / 258 / 262) (`40c7e57`)

### Tests

- **coverage**: cover defensive arms the findings A rewrite touched or beside it (`5781f2f`)
## v0.1.11 — 2026-12-21

### Fixes

- **ui**: ISSUE-249 wide footer action bar, no ⋯, per-source scan status (`0358d27`)
- **ble**: live watts are the newest sample, no sample backlog (#250) (`d36e2a7`)
- **ble**: scan_devices async, shell lock dropped over the scan window (#247) (`c5ff141`)
## v0.1.10 — 2026-12-21

### Features

- **ui**: live values per device, value-type overview and live poll on L08 (#238) (`e89311e`)
- **ble**: device readings read — live values per device and five value types (#238) (`24a486e`)
- **ui**: HR-Tracker sensor panel, Connect pair flow, strap guidance (#236) (`8d2006d`)
- **ble**: Garmin HR strap path — sensor facts, link sync, ready flag, HR hygiene (#236) (`10aaada`)

### Fixes

- **ipc**: drop issue number from generated TS doc comments (#236) (`ddfc9b6`)
- **ui**: truthful rail-foot devices, Not connected at rest, Devices UI/UX pass (#234) (`1ffdb88`)
- **ble,pair**: scan lists only advertising devices, animated scan progress, real Stop scan (#235) (`c9d2f6b`)

### Tests

- **ui**: click the remaining controls and assert their effects — L1-L9 (#237) (`0367c9d`)
- **shell**: BE-52 — BLE flow e2e over sim (remembered devices, three taps, scan/pair/priority/forget, log export) (`dfa2598`)
## v0.1.9 — 2026-12-20

### Features

- **ui**: UI-35 Settings — Devices card and Connection log export (`ccf9f41`)
- **ui**: UI-34 L08 Devices — table, detail panel, roles, priority, resolved source, read-only and Forget (`cbd3f29`)
- **ui**: UI-33 pair device — capability state, scan, nearby list and the 3 + 1 entry (`6e96213`)
- **ui**: UI-32 device routes, nav wiring and the device ipc surface (`406168a`)
- **ble**: BE-51 connection-log export to a chosen path (`12deabf`)
- **ble**: BE-50 the devices read — roles, per-metric priority, resolved source (`1007ca3`)
- **ble**: BE-49 forget a paired device (`a8cf880`)
- **ble**: BE-48 scan and pair the device the operator picked (`095f6b5`)

### Fixes

- **ui**: Settings zone lists keep a 44 px row pitch, no stretching (v0.1.8) (`5228664`)
- **ui**: v0.1.8 laptop shell is window-high; NavRail foot stays inside the window (`51b96fb`)
- **ui**: v0.1.8 resume lead-in shows the countdown figure 5 ... 1 (`441ea36`)
- **ui**: v0.1.8 mode switch SIM -> ERG is never dropped silently (`6ead793`)
- **ui**: FTP stepper — ERG/SIM cell typography and the value centred between the ± pairs (`6676e23`)
- **ui**: workout overview — repeats and duration in one row, drop the caption (`b994b1b`)
- **ui**: v0.1.8 free ride — ELAPSED in both modes, playhead from 0:00, no stepper bounds (`9453064`)
- **ui**: v0.1.8 ride-start + free-ride-start edge to edge, centred countdown (`96d456c`)

### Documentation

- regenerate OpenProject mirror after WKT-26/LIVE-02 amendment (`1ee92d7`)

### Tests

- **ui**: cover the row components' display getters (Coveralls top-up) (`773d685`)
- **ble**: cover the BE-49 forget shell paths in the default build (`14a74a4`)
- **ble**: cover the device pairing shell paths in the default build (`a434753`)
## v0.1.8 — 2026-12-20

### Features

- **free-ride**: live watt graph, ERG target and shared controls (`119b857`)
- **free-ride**: switch to ERG and set a manual watt target (`18f7bbb`)
- **settings**: ANA-11 power zones and Sweet Spot band in the athlete-settings DTO (`551303d`)
- **settings**: athlete name option and NavRail athlete line (operator request 2026-12-20) (`5c5c847`)
- **ble**: RC-09 — the connection-log export sb-ipc contract (`d4b0fcc`)
- **devices**: RC-08 — the device and pairing sb-ipc contract (`953d060`)
- **ble**: BE-47 — the host capability probe: BLE available on this device (`ad7fdc9`)

### Fixes

- **ui**: ride-start choice cards and one shared lead-in countdown (`8dbddf3`)
- **ui**: show a refused mode switch as a hint instead of crashing (`a8751da`)
- **settings**: power zones beside heart-rate zones and shared FTP stepper (`afe50f9`)
- **ui**: v0.1.7 FTP range 150-400 W internal; drop bounds and effective-FTP lines (`ee108e5`)
- **ui**: v0.1.7 profile graph — app font sizes at any width, watts only, FTP mark, interval rules (`2491b3d`)
- **ui**: v0.1.7 workouts — no pre-select highlight, repeat stepper in the segmented-control look (`2c13e86`)

### Tests

- **free-ride**: exercise the shell default build and paused retry paths (`b7a4863`)
- **free-ride**: cover the free-wrapper and record-only ERG switch lines (`351c1f3`)
- **ui**: cover the shared FTP stepper bounds and dialog guards (`442ede8`)
- **ui**: cover PreRideCheck module-update and malformed-action guards (`5f16a43`)
- **ui**: cover the profile width resize paths; simplify fullMetrics (`5499fe8`)

### Chores

- **docs**: regenerate OpenProject mirror after the PLT-15 amendment (`793376c`)
## v0.1.7 — 2026-12-20

### Features

- **ble**: BE-46 — the discovery vocabulary: device kind and link signal (`25ef94e`)
- **ble**: BE-45 — the radio seam: the adapter's own logic over a fake radio (`ef9ff74`)

### Fixes

- **nav**: „Xy8000“ aus dem NavRail-Fuß entfernen (`6763931`)
- **ride**: ERG→SIM mitten im Workout ohne Trainer erlauben (WKT-18) (`c650041`)
- **ride**: Resume-Lead-in endet exakt 5 s nach Continue, nicht bis zu 6 s (`7a8ff39`)
- **freeride**: Start-Button und 5-Sekunden-Countdown vor dem Free-ride-Start (`4552021`)
- **preride**: every new ride starts at 100 %, FTP steps ±1 W and ±5 W (`43c3b92`)
- **ui**: v0.1.6 workouts — full-width preview, quieter profile graph, 25 % FTP axis, no repeat bounds (`b77e8ae`)
- **ui**: v0.1.6 live ride — window switch, 30 s look-back, bare playhead, Next at the last block, footer, overview labels (`f83a7e7`)

### Documentation

- **planning**: Bluetooth integration plan — v0.3 cards, phases and stop points (`79881d6`)
- **planning**: PO prioritisation for the Bluetooth integration (`1e08c86`)

### Tests

- **ride**: Lead-in-Tick im Default-Build testen (Coverage des Shell-Timings) (`4d2d68d`)
- **ride**: Lead-in-Echtzeittest phasenstabil und mit Runner-Jitter-Schranke (`f748376`)
## v0.1.6 — 2026-12-20

### Fixes

- **ui**: History rows highlight only on hover or focus (v0.1.6) (`6580753`)
- **ui**: Settings as read-only cards of one height with dialogs (v0.1.6) (`93b87d5`)
- **ui**: ride-start screen behind the Ride nav item (v0.1.6) (`110e386`)
- **ui**: live ride — `Full workout` switch, no chart labels, forward 10-minute window, footer scale (`1471c1d`)
## v0.1.5 — 2026-12-19

### Fixes

- **ui**: Ride nav item opens the chooser instead of starting a free ride (`c5940ab`)
- **ui**: graph border-as-fill, stronger colours, one workout clock for playhead + overview, working skip (`d44631b`)

### Tests

- **ui**: cover the wide poll stability, the free-ride switch and the helper guards (Coveralls) (`b46649b`)
- **ui**: cover the workout clock and next-block fixture branches (Coveralls) (`dde2c97`)
## v0.1.4 — 2026-12-19

### Fixes

- **ui**: more height per workout row so the L01 thumbnails render (v0.1.3) (`6293e4a`)
- **ui**: one ride screen — Ride complete is Ride details (v0.1.3) (`3e2e000`)
- **ui**: redesign Settings with cards, edit-in-place FTP and version footer (`d81bc2d`)
- **ui**: live ride screen fills the window, playhead, target line gone, workout-derived window and minute scale (`deb45fe`)

### Tests

- **ui**: cover the FTP editor's closed and error-state guards (`24dec1f`)
## v0.1.3 — 2026-12-19

### Features

- **shell**: RC-07 data-action forwarders and a backend retention delete (`4d1544f`)
- **ui**: UI-31 — Settings: retention policy and delete-old-rides confirmation (`60036ee`)
- **ui**: UI-30 — Settings: athlete block, max HR and heart-rate zones (`5667e50`)
- **ui**: UI-29 — export flow: choice, written/failed states, Cancel/Retry (`4a74b29`)
- **ui**: UI-28 — 05 Summary as a past ride and the phone export entry (`52afb55`)
- **ui**: UI-27 — L11 Ride details: graph, facts, snapshot line, Export and Delete (`86d874b`)
- **ui**: UI-26 — L12 History: laptop table, filter row, sort and merged row (`63ec7f9`)
- **ui**: UI-25 — 13 History: phone list, filters, empty states and delete (`98ad72a`)
- **ui**: UI-24 — routes, phone tab bar and nav wiring for History, ride detail and Settings (`f05c41d`)
- **store**: BE-43 — read-only full-store dump in one documented JSON format (`1fadf2a`)
- **store**: BE-42 — retention policy, eligible-ride preview and explicit delete (`8432512`)
- **store**: BE-41 — duplicate detection and merge without discarding either raw log (`fe78c68`)
- **app**: BE-40 — athlete settings read, max HR save/estimate commands and snapshot fields (`ee82ea0`)
- **store**: BE-39 — max HR athlete value, ride-header source and HR-zone times (migration 16) (`c652876`)
- **app**: BE-38 — export commands, preview, render and write a file (`cb1d0b9`)
- **export**: BE-37 — FIT writer with threshold_power, lap targets, gap events and failover developer fields (`8278ee7`)
- **app**: BE-35 — history and ride-detail queries and commands (`e70661c`)

### Fixes

- **sb-ipc**: drop the audio-category fields from the v0.2 AthleteSettingsDto (`7f6211b`)
- **shell**: enable withGlobalTauri so the UI bridge resolves (`82275db`)

### Documentation

- **plan**: RC-07 — narrow the UI-consumption criterion to the retention and delete types (`8d30254`)
- **openproject**: regenerate the DSN-06 mirror row (`0ce0506`)
- **penpot**: record the v0.2 design gaps closed in V01.1 (`3466f51`)

### Tests

- **sb-ipc**: pin the setpoint state words the status strip prints (`e4dd5d0`)
- **shell**: BE-44 — e2e two rides -> restart -> history -> detail -> three exports over sim (`4e20245`)
- **ui**: cover the UI-31 state re-read failure and the fixture policy fallback (`a0cebe1`)
- **ui**: cover the no-rides, retry, update and resize paths (`b2d76e0`)
- **ui**: UI-27 — cover the Ride detail edge paths and the new shell chrome (`2d716d5`)
- **ui**: UI-25 follow-up — cover the History interaction edges, tidy the placeholder (`b5ac507`)
- **app**: cover the BE-38 export commands in the default build (`ee49954`)
- **app**: cover the BE-35 history and ride-detail service paths (`f0d210e`)
- **app**: cover the BE-35 history and ride-detail service paths (`f50f4b0`)

### Build and CI

- **release**: version job opens a signed release PR instead of pushing main (`a5932f2`)
## v0.1.2 — 2026-12-19

### Features

- **export**: BE-36 — TCX and CSV writers over the export model (`c1a1e80`)
- **store**: BE-34 — ride history query over the finalisation index (`94da2b9`)
- **app**: BE-33 — the plan written at Start, the stored record as the summary source (`0c10d07`)
- **store**: BE-32 — executed plan record and finalisation index (migration 15) (`967b55e`)
- **domain**: BE-31 — export model: one resolved series per metric, gaps, source switches and laps (`c769464`)
- **domain**: BE-30 — heart-rate zones from max HR, the age estimate and the source word (ANA-12) (`fe38613`)
- **domain**: BE-29 — the executed plan snapshot stored with the ride and the summary computed from it (`61571dd`)
- **ipc**: RC-07 — sb-ipc data actions contract (duplicates, retention, delete) (`4d7e710`)
- **ipc**: RC-06 — sb-ipc athlete max HR and heart-rate zone contract (`4dbd017`)
- **ipc**: RC-05 — sb-ipc ride detail and export contract (`a47ddeb`)
- **openproject**: sync feature status from the board (§4 coverage + kanban DB) (`73353d2`)
- **history**: RC-04 — sb-ipc history read contract (`978a3f5`)
- **recovery**: persist the executed plan so Resume continues the planned intervals (`edf120a`)

### Fixes

- **openproject**: Subject skips the bold migration note (ANA-10/11/12) (`e35a545`)

### Documentation

- **readme**: document the main branch-protection gate (`b06f272`)
- **readme**: add Coveralls coverage and SonarCloud quality gate badges (`6102d4e`)

### Build and CI

- **release**: build the Linux release on ubuntu-22.04 so the AppImage needs glibc 2.35, not 2.43 (`c009baf`)
- **platforms**: install Android NDK r27d for the aarch64 check (`362aac0`)
- **coverage**: report the gated lcov files to Coveralls after the 80 % gate (`ecfdcab`)
- **coverage**: 80 % line coverage gate inside GitHub Actions (`d3fb667`)
## v0.1.1 — 2026-12-19

### Features

- **release**: bundle a Linux AppImage with the Tauri v2 bundler (`b6cbe17`)

### Fixes

- **release**: pass tauri custom-protocol so the tarball embeds ui/dist (`e26f331`)

### Documentation

- **planning**: record the Q27–Q36 answers and update the v0.2 cards (`71ea04c`)
## v0.1.0 — 2026-12-19

Initial release.
