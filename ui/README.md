# `ui/` — the web UI

Not a crate: no Cargo manifest, no vocabulary from the core except the DTOs in
`sb-ipc`, reached through Tauri commands. Placeholder at the architecture
baseline; the screens land with W1–W2 against `docs/penpot/` and
`docs/style-guide.md`.

Rules that hold from the first commit:

* no import of `@tauri-apps/api` outside `src/ipc.ts`, so every command call is
  in one file with the DTO types next to it;
* no arithmetic on watts, durations or percentages that the core already
  decides — the 20 % pause step and the 5 s lead-in arrive as values (ADR-0006);
* no dependency direction towards the core beyond `sb-ipc`: the UI cannot make
  an adapter reachable, because it cannot name one.
