# `ui/` — the web UI

Plain TypeScript and native Web Components, no framework (Q3 = a); `uplot` is
the only runtime dependency (Q4 = a). Not a crate: no Cargo manifest, no
vocabulary from the core except the DTOs in `sb-ipc`, reached through Tauri
commands.

## Toolchain

Vite builds `dist/` and Vitest runs the colocated DOM tests in happy-dom
(Q23 = a); `tsc --noEmit` is the type gate. Node >= 22.12 (CI uses Node 24).

```sh
cd ui
npm ci              # install from package-lock.json
npm run check       # tsc --noEmit (strict, DOM lib, no framework)
npm test            # Vitest + happy-dom, src/**/*.test.ts
npm run build       # type check + vite build -> dist/index.html + hashed assets
npm run dev         # Vite dev server
```

`dist/` is ignored by git and is rebuilt, never committed. The shell loads it
through `frontendDist` in `apps/laptop/src-tauri/tauri.conf.json`. CI runs the
same four commands in the `ui` job.

## Rules that hold from the first commit

* no import of `@tauri-apps/api` outside `src/ipc.ts`, so every command call is
  in one file with the DTO types next to it;
* no arithmetic on watts, durations or percentages that the core already
  decides — the 20 % pause step and the 5 s lead-in arrive as values (ADR-0006);
* no dependency direction towards the core beyond `sb-ipc`: the UI cannot make
  an adapter reachable, because it cannot name one;
* every style value is a token from `src/theme/` — `scripts/check-token-usage.py`
  rejects colour literals and unknown `var(--…)` names anywhere under `src/`;
* DOM tests live beside the module as `src/**/*.test.ts`; fixtures live in
  `ui/tests/fixtures/` (outside `src/`, so the token lint never scans them);
* no framework, no shadow DOM, light DOM only.
