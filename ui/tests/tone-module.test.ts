// Source-level contract of the tone module (UI-17; WKT-21, NTC-03, NFR-29):
// `ui/src/lib/tone.ts` is WebAudio synthesis only — no dependency beyond the
// DOM (it imports nothing at all, not even the string catalogue), no audio
// file, no fetch, and no `<audio>` element. The DOM and WebAudio types are the
// only globals it names.
//
// This test reads the module from disk under ui/tests/ (outside ui/src, so the
// token lint does not scan this file).

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const SOURCE = readFileSync(resolve(process.cwd(), "src/lib/tone.ts"), "utf8");

/** The module's code without its comment blocks, so prose cannot trip it. */
function code(): string {
  return SOURCE.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:])\/\/.*$/gm, "$1");
}

describe("tone module — no dependency beyond the DOM", () => {
  it("imports nothing and requires nothing", () => {
    expect(code()).not.toMatch(/^\s*import\s/m);
    expect(code()).not.toMatch(/\brequire\s*\(/);
    expect(code()).not.toMatch(/\bimport\s*\(/);
    expect(code()).not.toMatch(/from\s+["']/);
  });

  it("synthesises its tones: no audio element, no audio file, no network", () => {
    expect(code()).not.toMatch(/\bnew\s+Audio\s*\(/);
    expect(code()).not.toMatch(/createElement\s*\(\s*["']audio["']/);
    expect(code()).not.toMatch(/<audio[\s>]/i);
    expect(code()).not.toMatch(/\.(mp3|wav|ogg|m4a|flac|aac)\b/i);
    expect(code()).not.toMatch(/\bfetch\s*\(/);
    expect(code()).not.toMatch(/XMLHttpRequest|EventSource|WebSocket/);
  });

  it("touches only DOM / WebAudio globals", () => {
    const globals = ["AudioContext", "webkitAudioContext", "localStorage", "globalThis"];
    expect(code()).toContain("createOscillator");
    expect(code()).toContain("createGain");
    for (const name of globals) expect(code()).toContain(name);
    // No node built-ins and no framework surface.
    expect(code()).not.toMatch(/\bprocess\.|\bwindow\.document|\bdocument\.|\bnavigator\./);
    expect(code()).not.toMatch(/solid-js|react|vue|@lit|lit-html/);
  });
});
