# Changelog

All notable changes to the StatsBiker laptop app, newest first. Each entry is
written by `.github/workflows/release.yml` from the conventional commits since
the previous release tag (`scripts/release-notes.py`), for the version in the
root `Cargo.toml` — the one version source the tag `vX.Y.Z` and the app's
footer also name.

<!-- Entries are prepended below this line by the release workflow. -->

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
