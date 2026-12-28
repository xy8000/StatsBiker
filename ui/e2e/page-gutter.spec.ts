// ISSUE-267 — the page gutter is binding for every page (style-guide §4).
//
// The page gutter `G` is `--grid-margin`: space.4 (16 px) below 600 px, space.5
// (24 px) at 600 px and above. Compact / medium pages own G themselves
// (`padding-inline: var(--grid-margin)` on header and body); a wide page
// (>= 1200 px) keeps it once, in the LaptopShell content slot (24 px), and a
// screen inside the shell adds no inline inset of its own. A wide screen may
// cap and centre its column (1152 px, R2) — that never reduces the gutter.
//
// One table over every route, measured in the BUILT ui/dist through the
// `?route=…&fixture=default` harness at the six NFR-63 widths (390 / 600 /
// 768 / 1200 / 1440 / 1920): the body's content box starts and ends exactly on
// the gutter line (capped column centred), the header content box starts and
// ends on it too, and no screen element outside the full-width chrome bars
// crosses it — so no page touches the rail or the window edge any more.
//
// The harness sits outside ui/src, so the token lint does not scan it — it
// still carries no colour literal and no custom-property reference.

import { expect, test, type Page } from "@playwright/test";
import { collectLayoutViolations, formatViolations, SIX_WIDTHS } from "./layout";

const VIEWPORT_HEIGHT = 900;
/** The wide page gutter and the medium/large one (space.5). */
const GUTTER_WIDE_PX = 24;
/** The compact page gutter (space.4, below 600 px). */
const GUTTER_COMPACT_PX = 16;
/** The R2 wide content-column cap (preRide, summary, history, settings, pair, devices). */
const R2_CAP_PX = 1152;

/** Full-width chrome bars: they span the main column and carry G themselves. */
const CHROME_SELECTORS = [
  "sb-screen-header-phone",
  "sb-tab-bar",
  "sb-ride-topbar",
  ".sb-screen-workout__wide-bar",
  ".sb-screen-summary__header",
  ".sb-screen-summary__footer",
  ".sb-screen-pre-ride-check__footer",
  ".sb-screen-workout__actions",
  ".sb-screen-pair__footer"
];

interface RouteCase {
  route: string;
  /** The screen element on the compact/medium composition. */
  compactScreen: string;
  /** The screen element on the wide composition (>= 1200 px). */
  wideScreen: string;
  /** The body element that owns the page content, compact/medium. */
  compactBody: string;
  /** The body element that owns the page content, wide. */
  wideBody: string;
  /** Wide content-column cap in px, 0 when the column fills the slot. */
  wideCap: number;
  /** True for L03 Ride: the wide ride owns the whole canvas (no shell). */
  fullBleed?: boolean;
}

const ROUTES: readonly RouteCase[] = [
  {
    route: "home",
    compactScreen: "sb-screen-home",
    wideScreen: "sb-screen-choose-workout",
    compactBody: ".sb-screen-home__body",
    wideBody: ".sb-screen-choose-workout__wide-layout",
    wideCap: 0
  },
  {
    route: "choose",
    compactScreen: "sb-screen-choose-workout",
    wideScreen: "sb-screen-choose-workout",
    compactBody: ".sb-screen-choose-workout__body",
    wideBody: ".sb-screen-choose-workout__wide-layout",
    wideCap: 0
  },
  {
    route: "preRide",
    compactScreen: "sb-screen-pre-ride-check",
    wideScreen: "sb-screen-pre-ride-check",
    compactBody: ".sb-screen-pre-ride-check__body",
    wideBody: ".sb-screen-pre-ride-check__wide-layout",
    wideCap: R2_CAP_PX
  },
  {
    route: "workout",
    compactScreen: "sb-screen-workout",
    wideScreen: "sb-screen-workout",
    // Compact 04 Workout has no separate body: the screen root owns the inset.
    compactBody: "sb-screen-workout",
    wideBody: ".sb-screen-workout__wide-body",
    wideCap: 0,
    fullBleed: true
  },
  {
    route: "summary",
    compactScreen: "sb-screen-summary",
    wideScreen: "sb-screen-summary",
    compactBody: ".sb-screen-summary__body",
    wideBody: ".sb-screen-summary__wide-layout",
    wideCap: R2_CAP_PX
  },
  {
    route: "history",
    compactScreen: "sb-screen-history",
    wideScreen: "sb-screen-history",
    compactBody: ".sb-screen-history__body",
    wideBody: ".sb-screen-history__wide-layout",
    wideCap: R2_CAP_PX
  },
  {
    route: "settings",
    compactScreen: "sb-screen-settings",
    wideScreen: "sb-screen-settings",
    compactBody: ".sb-screen-settings__body",
    wideBody: ".sb-screen-settings__body",
    wideCap: R2_CAP_PX
  },
  {
    route: "rideStart",
    compactScreen: "sb-screen-ride-start",
    wideScreen: "sb-screen-ride-start",
    compactBody: ".sb-screen-ride-start__body",
    wideBody: ".sb-screen-ride-start__body",
    wideCap: 0
  },
  {
    route: "freeRideStart",
    compactScreen: "sb-screen-free-ride-start",
    wideScreen: "sb-screen-free-ride-start",
    compactBody: ".sb-screen-free-ride-start__body",
    wideBody: ".sb-screen-free-ride-start__body",
    wideCap: 0
  },
  {
    route: "pair",
    compactScreen: "sb-screen-pair",
    wideScreen: "sb-screen-pair",
    compactBody: ".sb-screen-pair__body",
    wideBody: ".sb-screen-pair__body",
    wideCap: R2_CAP_PX
  },
  {
    route: "devices",
    // Below 1200 px the devices route mounts the compact Pair surface (ISSUE-234).
    compactScreen: "sb-screen-pair",
    wideScreen: "sb-screen-devices",
    compactBody: ".sb-screen-pair__body",
    wideBody: ".sb-screen-devices__body",
    wideCap: R2_CAP_PX
  },
  {
    // Issue 495: the Cluster header carries the gutter on its own `__header`
    // class (the fix card added it), so the route joins the header-gutter table.
    route: "cluster",
    compactScreen: "sb-screen-cluster",
    wideScreen: "sb-screen-cluster",
    compactBody: ".sb-screen-cluster__body",
    wideBody: ".sb-screen-cluster__body",
    wideCap: R2_CAP_PX
  }
];

interface GutterMeasurement {
  gutter: number;
  availLeft: number;
  availRight: number;
  expectedLeft: number;
  expectedRight: number;
  body: { left: number; right: number; tag: string } | null;
  header: { left: number; right: number; tag: string } | null;
  overflow: string[];
  bleedAttributes: number;
  shellBleedAttribute: boolean;
}

async function measureGutter(
  page: Page,
  routeCase: RouteCase,
  width: number
): Promise<GutterMeasurement> {
  await page.setViewportSize({ width, height: VIEWPORT_HEIGHT });
  await page.goto(`/?route=${encodeURIComponent(routeCase.route)}&fixture=default`);
  const wide = width >= 1200;
  const screenSelector = wide ? routeCase.wideScreen : routeCase.compactScreen;
  await page.locator(screenSelector).first().waitFor({ state: "visible" });
  // Let the screen's own read settle (the body is built from the fixture DTO).
  await page
    .locator(wide ? routeCase.wideBody : routeCase.compactBody)
    .first()
    .waitFor({ state: "visible" });

  return page.evaluate(
    (options: {
      wide: boolean;
      compactBody: string;
      wideBody: string;
      cap: number;
      fullBleed: boolean;
      chrome: string[];
    }): GutterMeasurement => {
      const gutter = window.innerWidth < 600 ? 16 : 24;
      const slot = document.querySelector("sb-laptop-shell .sb-laptop-shell__content");
      let availLeft = gutter;
      let availRight = window.innerWidth - gutter;
      if (options.wide && !options.fullBleed && slot !== null) {
        const rect = slot.getBoundingClientRect();
        availLeft = rect.x + gutter;
        availRight = rect.right - gutter;
      }
      const availWidth = availRight - availLeft;
      const columnWidth = options.cap > 0 ? Math.min(options.cap, availWidth) : availWidth;
      const expectedLeft = availLeft + (availWidth - columnWidth) / 2;
      const expectedRight = expectedLeft + columnWidth;

      const round = (value: number): number => Math.round(value * 10) / 10;
      const contentBox = (element: Element): { left: number; right: number; tag: string } => {
        const rect = element.getBoundingClientRect();
        const style = getComputedStyle(element);
        return {
          left: round(rect.left + parseFloat(style.paddingLeft || "0")),
          right: round(rect.right - parseFloat(style.paddingRight || "0")),
          tag: element.tagName.toLowerCase()
        };
      };

      const bodySelector = options.wide ? options.wideBody : options.compactBody;
      const bodyEl = [...document.querySelectorAll(bodySelector)].find(
        (el) => el.getBoundingClientRect().width > 0
      );
      const body = bodyEl ? contentBox(bodyEl) : null;

      const headerEl = options.wide
        ? document.querySelector("sb-laptop-shell sb-screen-header")
        : document.querySelector("sb-screen-header-phone, .sb-screen-summary__header");
      const header = headerEl ? contentBox(headerEl) : null;

      const overflow: string[] = [];
      if (bodyEl) {
        const isChrome = (el: Element): boolean =>
          options.chrome.some((selector) => el.closest(selector) !== null);
        for (const el of bodyEl.querySelectorAll("*")) {
          const style = getComputedStyle(el);
          if (style.display === "none" || style.visibility === "hidden") continue;
          const rect = el.getBoundingClientRect();
          if (rect.width <= 0 || rect.height <= 0) continue;
          if (isChrome(el)) continue;
          if (rect.left < expectedLeft - 1 || rect.right > expectedRight + 1) {
            overflow.push(
              `${el.tagName.toLowerCase()}.${(el.getAttribute("class") ?? "").split(" ")[0]} ` +
                `[${round(rect.left)} .. ${round(rect.right)}]`
            );
          }
        }
      }

      const shell = document.querySelector("sb-laptop-shell");
      return {
        gutter,
        availLeft: round(availLeft),
        availRight: round(availRight),
        expectedLeft: round(expectedLeft),
        expectedRight: round(expectedRight),
        body,
        header,
        overflow,
        bleedAttributes: document.querySelectorAll("[data-bleed]").length,
        shellBleedAttribute: shell !== null && shell.hasAttribute("bleed")
      };
    },
    {
      wide,
      compactBody: routeCase.compactBody,
      wideBody: routeCase.wideBody,
      cap: routeCase.wideCap,
      fullBleed: routeCase.fullBleed === true,
      chrome: CHROME_SELECTORS
    }
  );
}

for (const routeCase of ROUTES) {
  test(`${routeCase.route}: the body and header keep the page gutter at all six widths (ISSUE-267)`, async ({
    page
  }) => {
    for (const width of SIX_WIDTHS) {
      const measured = await measureGutter(page, routeCase, width);
      const label = `${routeCase.route} at ${width} px`;

      expect(measured.gutter, `${label}: gutter`).toBe(
        width < 600 ? GUTTER_COMPACT_PX : GUTTER_WIDE_PX
      );
      expect(measured.body, `${label}: body element present`).not.toBeNull();
      if (measured.body === null) continue;

      // The body's content box starts and ends exactly on the gutter line
      // (a capped 1152 column is centred inside it).
      expect(measured.body.left, `${label}: body left edge (${measured.body.tag})`).toBeCloseTo(
        measured.expectedLeft,
        0
      );
      expect(measured.body.right, `${label}: body right edge (${measured.body.tag})`).toBeCloseTo(
        measured.expectedRight,
        0
      );

      // No content element outside the full-width chrome bars crosses it.
      expect(measured.overflow, `${label}: elements outside the gutter`).toEqual([]);

      // The header content lines up with the page: its content starts and
      // ends on the gutter line itself (not on a capped column).
      if (measured.header !== null) {
        expect(
          measured.header.left,
          `${label}: header left edge (${measured.header.tag})`
        ).toBeCloseTo(measured.availLeft, 0);
        expect(
          measured.header.right,
          `${label}: header right edge (${measured.header.tag})`
        ).toBeCloseTo(measured.availRight, 0);
      }

      // No bleed mode survives: the shell carries no bleed switch and no
      // element sets data-bleed any more.
      expect(measured.bleedAttributes, `${label}: [data-bleed] elements`).toBe(0);
      expect(measured.shellBleedAttribute, `${label}: shell bleed attribute`).toBe(false);

      const violations = await collectLayoutViolations(page);
      expect(violations, formatViolations(label, violations)).toEqual([]);
    }
  });
}
