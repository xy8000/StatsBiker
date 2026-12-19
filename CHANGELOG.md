# Changelog

All notable changes to the StatsBiker laptop app, newest first. Each entry is
written by `.github/workflows/release.yml` from the conventional commits since
the previous release tag (`scripts/release-notes.py`), for the version in the
root `Cargo.toml` — the one version source the tag `vX.Y.Z` and the app's
footer also name.

<!-- Entries are prepended below this line by the release workflow. -->

## v0.1.1 — 2026-12-19

### Features

- **release**: bundle a Linux AppImage with the Tauri v2 bundler (`b6cbe17`)

### Fixes

- **release**: pass tauri custom-protocol so the tarball embeds ui/dist (`e26f331`)

### Documentation

- **planning**: record the Q27–Q36 answers and update the v0.2 cards (`71ea04c`)
## v0.1.0 — 2026-12-19

Initial release.
