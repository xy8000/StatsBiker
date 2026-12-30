// issue 660 — the start picture of the delivered document is a static picture,
// pinned to its sources. `ui/index.html` sits outside
// `scripts/check-token-usage.py` (which walks `ui/src` only), so these pins are
// the guard for the inline document: the plate is the brand icon master, the
// status word is the catalogue string, the picture's rules carry tokens only
// and the laptop window's own background colour is the canvas token.
//
// Issue 563 relationship: this is a picture, not a gate. Nothing in the
// document waits for it and `mount()` removes it in the same statement that
// appends `<sb-app-shell>` (see `src/main.test.ts` and `src/app-boot.test.ts`).

import { describe, expect, it } from "vitest";
import { t } from "../src/copy/strings";
import { stripComments, readCss } from "./css-contract";

const normalise = (markup: string): string => markup.replace(/\s+/g, " ").trim();

const html = readCss("index.html");
const picture = /<div class="sb-start-picture">([\s\S]*?)<\/div>/.exec(html)?.[1] ?? "";
const svg = /<svg ([^>]*)>([\s\S]*?)<\/svg>/.exec(picture);
const master = readCss("../docs/brand/statsbiker-icon.svg");
const masterInner = /<svg [^>]*>([\s\S]*?)<\/svg>/.exec(master)?.[1] ?? "";

describe("issue 660 the start picture in the delivered document", () => {
  it("is one column inside #app, in front of the module script", () => {
    expect(picture).not.toBe("");
    const pictureAt = html.indexOf('class="sb-start-picture"');
    expect(pictureAt).toBeGreaterThan(html.indexOf('<div id="app">'));
    expect(pictureAt).toBeLessThan(html.indexOf('<script type="module"'));
  });

  it("carries the brand icon master inline, unchanged, as a 96 px plate", () => {
    // The attributes hold the resolved 96 px (= 1.5 × space.8) so the dev
    // server's unstyled gap still shows the plate; the app.css rule sizes it
    // from the token arithmetic — a presentation attribute cannot read a
    // custom property.
    expect(svg?.[1]).toContain('viewBox="0 0 512 512"');
    expect(svg?.[1]).toContain('width="96"');
    expect(svg?.[1]).toContain('height="96"');
    expect(svg?.[1]).toContain('aria-hidden="true"');
    // Rounded-square background and both mark paths: the master as it is
    // (issue 684 — the rx=116 tile that fills the slot; issue 655's circle is gone).
    expect(normalise(svg?.[2] ?? "")).toBe(normalise(masterInner));
    expect(svg?.[2]).toContain('fill="#0E1116"');
    expect(svg?.[2]?.match(/stroke="#1F5EFF"/g)).toHaveLength(2);
  });

  it("shows the app name and the catalogue's Starting… word — no other string", () => {
    expect(picture).toContain(`<p class="sb-start-picture__name">${t("app.name")}</p>`);
    const status = /<p class="sb-start-picture__status" role="status">([\s\S]*?)<\/p>/.exec(
      picture
    );
    expect(status).not.toBeNull();
    expect(status?.[0]).toContain('role="status"');
    // The ring is the shared busy ring, hidden from assistive tech; the word
    // beside it carries the state (style-guide §11 rule 4). The word is its
    // own span (the #508 shape): the turning ring's transformed box is
    // scrollable overflow of the flex line, so the line itself holds no text
    // node — a text-holding flex line reads as clipped text in the NFR-63
    // gate (2 px against its 18 px line box).
    expect(status?.[1]).toContain(
      '<span class="sb-spinner sb-start-picture__ring" aria-hidden="true"></span>' +
        `<span class="sb-start-picture__word">${t("app.boot.starting")}</span>`
    );
    expect((status?.[1] ?? "").replace(/<[^>]+>/g, "").trim()).toBe(t("app.boot.starting"));
    expect(t("app.boot.starting")).toBe("Starting…");
  });

  it("offers nothing to press and nothing to focus", () => {
    for (const marker of ["<button", "<a ", "<input", "<select", "<textarea", "tabindex", "href"]) {
      expect(picture).not.toContain(marker);
    }
  });
});

describe("issue 660 the start picture's stylesheet rules", () => {
  const css = stripComments(readCss("src/app.css"));

  it("fills the viewport with the canvas token and centres one column", () => {
    const layer = /\.sb-start-picture\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
    expect(layer).toContain("position: fixed");
    expect(layer).toContain("inset: 0");
    expect(layer).toContain("overflow: hidden");
    expect(layer).toContain("padding-inline: var(--grid-margin)");
    expect(layer).toContain("background-color: var(--color-bg-canvas)");
    expect(layer).toContain("color: var(--color-text-primary)");
    expect(layer).toContain("align-items: center");
    expect(layer).toContain("justify-content: center");
    // One fade only; the ring turns from the shared sheet (lib/spinner.css).
    expect(layer).toContain("animation: sb-start-in var(--motion-fast) var(--easing-decelerate) 1 both");
    // No stacking order: the picture is out of the DOM before boot() paints,
    // it never overlays the route screen or the failed-start error state.
    expect(css).not.toContain("z-index");
  });

  it("sizes the plate from the space.8 token arithmetic and sets no radius or shadow", () => {
    const plate = /\.sb-start-picture > svg\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
    expect(plate).toContain("inline-size: calc(var(--space-8) * 1.5)");
    expect(plate).toContain("block-size: calc(var(--space-8) * 1.5)");
    for (const banned of ["border-radius", "box-shadow", "filter"]) {
      expect(plate).not.toContain(banned);
    }
  });

  it("lays out the 184 px column: plate, space.6, name, space.2, status line", () => {
    const name = /\.sb-start-picture__name\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
    expect(name).toContain("margin-block-start: var(--space-6)");
    expect(name).toContain("font-size: var(--type-title-screen)");
    expect(name).toContain("font-weight: 600");
    expect(name).toContain("line-height: 1.25");
    expect(name).toContain("color: var(--color-text-primary)");

    const status = /\.sb-start-picture__status\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
    expect(status).toContain("margin-block-start: var(--space-2)");
    expect(status).toContain("gap: var(--space-2)");
    expect(status).toContain("font-size: var(--type-small)");
    expect(status).toContain("line-height: var(--type-body-small-line-height)");
    expect(status).toContain("color: var(--color-text-secondary)");

    const ring = /\.sb-start-picture__ring\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
    expect(ring).toContain("flex: none");
  });

  it("declares exactly one keyframe — the opacity fade of #508 — and no ring copy", () => {
    expect(css.match(/@keyframes/g) ?? []).toHaveLength(1);
    const keyframes = /@keyframes sb-start-in\s*\{[\s\S]*?\n\}/.exec(css)?.[0] ?? "";
    expect(keyframes).toContain("opacity: 0");
    expect(keyframes).toContain("opacity: 1");
    expect(keyframes).not.toContain("transform");
    // The ring turn stays in ui/src/lib/spinner.css (style-guide §11 rule 6).
    expect(css).not.toContain("sb-spin");
    // Reduced motion comes from the global theme/base.css rule (§11 rule 4).
    expect(css).not.toContain("@media");
  });
});

describe("issue 660 the laptop window paints the canvas colour, not white", () => {
  const tokens = JSON.parse(readCss("../docs/design-system/tokens.json")) as {
    resolved: { Dark: Record<string, string> };
  };
  const laptop = JSON.parse(readCss("../apps/laptop/src-tauri/tauri.conf.json")) as {
    app: { windows: Array<Record<string, unknown>> };
  };

  it("pins app.windows[0].backgroundColor to the dark canvas token", () => {
    const window = laptop.app.windows[0] ?? {};
    expect(laptop.app.windows).toHaveLength(1);
    expect(window.backgroundColor).toBe(tokens.resolved.Dark["color.bg.canvas"]);
    expect(window.backgroundColor).toBe("#0E1116");
    // #563's ordering still holds: the window is built by the setup hook.
    expect(window.create).toBe(false);
  });
});
