// cmp / list-tile DOM tests (UI-05): the row renders the status dot, title,
// meta and trailing status in fixed order, hides the collapsed regions, is
// keyboard-activatable as a button when it carries an action (role="button",
// tabindex 0; click, Enter and Space emit one `sb-action`) and is an inert row
// otherwise; the stylesheet resolves from tokens.

import { afterEach, describe, expect, it } from "vitest";
import {
  colourLiterals,
  readCss,
  stripComments,
  unresolvedVars
} from "../../tests/css-contract";
import { listTileFixture } from "../../tests/fixtures/list-tile";
import { t } from "../copy/strings";
import { ListTile } from "./ListTile";

const css = stripComments(readCss("src/components/ListTile.css"));

const flush = async (): Promise<void> => {
  await Promise.resolve();
};

interface ActionDetail {
  name: string;
}

function create(props: Record<string, unknown> = {}): ListTile {
  const el = document.createElement("sb-list-tile") as ListTile;
  el.applyProps(props);
  document.body.appendChild(el);
  return el;
}

function listen(el: Element): {
  events: Array<{ detail: ActionDetail; bubbles: boolean; target: EventTarget | null }>;
} {
  const events: Array<{
    detail: ActionDetail;
    bubbles: boolean;
    target: EventTarget | null;
  }> = [];
  el.addEventListener("sb-action", (event) => {
    const custom = event as CustomEvent<ActionDetail>;
    events.push({ detail: custom.detail, bubbles: custom.bubbles, target: custom.target });
  });
  return { events };
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("ListTile rendering", () => {
  it("renders the dot, title, meta and trailing status in fixed order", async () => {
    const el = create(listTileFixture);
    await flush();

    expect(el.classList.contains("sb-list-tile")).toBe(true);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-list-tile__dot",
      "sb-list-tile__title",
      "sb-list-tile__meta",
      "sb-list-tile__status"
    ]);
    expect(el.querySelector(".sb-list-tile__title")?.textContent).toBe(
      listTileFixture.title
    );
    expect(el.querySelector(".sb-list-tile__meta")?.textContent).toBe(
      listTileFixture.meta
    );
    expect(el.querySelector(".sb-list-tile__status")?.textContent).toBe(
      listTileFixture.status
    );
    expect(el.querySelector(".sb-list-tile__dot")?.getAttribute("aria-hidden")).toBe(
      "true"
    );
  });

  it("renders title, meta and trailing from the catalogue samples by default", async () => {
    const el = create();
    await flush();

    expect(el.querySelector(".sb-list-tile__title")?.textContent).toBe(
      t("components.listTile.title")
    );
    expect(el.querySelector(".sb-list-tile__meta")?.textContent).toBe(
      t("components.listTile.meta")
    );
    expect(el.querySelector(".sb-list-tile__status")?.textContent).toBe(
      t("components.listTile.status")
    );
    expect(el.title).toBe(t("components.listTile.title"));
    expect(el.meta).toBe(t("components.listTile.meta"));
    expect(el.status).toBe(t("components.listTile.status"));
  });

  it("reflects props into attributes and attributes back into props", async () => {
    const el = create({ title: "Kickr", meta: "Trainer", status: "Ready", action: "open" });
    await flush();
    expect(el.getAttribute("title")).toBe("Kickr");
    expect(el.getAttribute("meta")).toBe("Trainer");
    expect(el.getAttribute("status")).toBe("Ready");
    expect(el.getAttribute("action")).toBe("open");

    el.setAttribute("title", "From markup");
    el.setAttribute("status", "Synced");
    await flush();
    expect(el.title).toBe("From markup");
    expect(el.querySelector(".sb-list-tile__title")?.textContent).toBe("From markup");
    expect(el.querySelector(".sb-list-tile__status")?.textContent).toBe("Synced");
  });

  it("draws the shared busy ring beside the status word while status-busy is set (device report F2)", async () => {
    const el = create({ title: "Kickr", meta: "Trainer", status: "Connecting", statusBusy: true });
    await flush();

    expect(el.statusBusy).toBe(true);
    expect(el.getAttribute("status-busy")).toBe("");
    const ring = el.querySelector(".sb-list-tile__status .sb-spinner");
    expect(ring?.className).toBe("sb-spinner sb-device-status__ring");
    expect(ring?.getAttribute("aria-hidden")).toBe("true");
    expect(el.querySelector(".sb-list-tile__status")?.textContent).toBe("Connecting");

    el.statusBusy = false;
    await flush();
    expect(el.hasAttribute("status-busy")).toBe(false);
    expect(el.querySelector(".sb-list-tile__status .sb-spinner")).toBeNull();
    expect(el.querySelector(".sb-list-tile__status")?.textContent).toBe("Connecting");

    el.setAttribute("status-busy", "");
    await flush();
    expect(el.statusBusy).toBe(true);
    expect(el.querySelector(".sb-list-tile__status .sb-spinner")).not.toBeNull();
  });

  it("hides the meta line and the status pair when their props are empty", async () => {
    const el = create(listTileFixture);
    await flush();
    const meta = el.querySelector<HTMLSpanElement>(".sb-list-tile__meta");
    const status = el.querySelector<HTMLSpanElement>(".sb-list-tile__status");
    const dot = el.querySelector<HTMLSpanElement>(".sb-list-tile__dot");
    expect(meta?.hidden).toBe(false);
    expect(status?.hidden).toBe(false);
    expect(dot?.hidden).toBe(false);

    el.meta = "";
    el.status = "";
    await flush();
    expect(meta?.hidden).toBe(true);
    expect(status?.hidden).toBe(true);
    // A status is a dot plus a word: the dot goes with the word.
    expect(dot?.hidden).toBe(true);

    el.meta = t("components.listTile.meta");
    el.status = t("components.statusChip.label");
    await flush();
    expect(meta?.hidden).toBe(false);
    expect(status?.hidden).toBe(false);
    expect(dot?.hidden).toBe(false);
  });

  it("keeps the regions in place and does not re-create them on a prop change", async () => {
    const el = create(listTileFixture);
    await flush();
    const before = [...el.children];

    el.title = "Other";
    el.status = "Pending";
    await flush();

    expect([...el.children]).toEqual(before);
    expect([...el.children].map((child) => child.className)).toEqual([
      "sb-list-tile__dot",
      "sb-list-tile__title",
      "sb-list-tile__meta",
      "sb-list-tile__status"
    ]);
  });
});

describe("ListTile as a button", () => {
  it("is role=button and tabbable when it carries an action", async () => {
    const el = create(listTileFixture);
    await flush();

    expect(el.activatable).toBe(true);
    expect(el.getAttribute("role")).toBe("button");
    expect(el.getAttribute("tabindex")).toBe("0");
  });

  it("is an inert row without an action", async () => {
    const el = create({ title: "Kickr", meta: "Trainer", status: "Synced" });
    await flush();

    expect(el.activatable).toBe(false);
    expect(el.getAttribute("role")).toBeNull();
    expect(el.hasAttribute("tabindex")).toBe(false);
    const { events } = listen(el);
    el.click();
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(events).toHaveLength(0);
  });

  it("is keyboard-activatable: Enter and Space emit one bubbling sb-action", async () => {
    const el = create(listTileFixture);
    await flush();
    const { events } = listen(el.parentElement ?? el);

    const enter = new KeyboardEvent("keydown", {
      key: "Enter",
      bubbles: true,
      cancelable: true
    });
    el.dispatchEvent(enter);
    expect(enter.defaultPrevented).toBe(true);

    const space = new KeyboardEvent("keydown", {
      key: " ",
      bubbles: true,
      cancelable: true
    });
    el.dispatchEvent(space);
    expect(space.defaultPrevented).toBe(true);

    expect(events.map((event) => event.detail)).toEqual([
      { name: listTileFixture.action },
      { name: listTileFixture.action }
    ]);
    expect(events[0]?.bubbles).toBe(true);
    expect(events[0]?.target).toBe(el);
  });

  it("emits the action name on a click, including a click on an inner region", async () => {
    const el = create(listTileFixture);
    await flush();
    const { events } = listen(el.parentElement ?? el);

    el.click();
    expect(events.map((event) => event.detail)).toEqual([{ name: "open" }]);

    const title = el.querySelector<HTMLSpanElement>(".sb-list-tile__title");
    title?.click();
    expect(events).toHaveLength(2);
    expect(events[1]?.detail).toEqual({ name: "open" });
  });

  it("ignores key repeat and other keys", async () => {
    const el = create(listTileFixture);
    await flush();
    const { events } = listen(el);

    el.dispatchEvent(new KeyboardEvent("keydown", { key: "a", bubbles: true }));
    el.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", repeat: true, bubbles: true })
    );
    expect(events).toHaveLength(0);
  });

  it("becomes inert again when the action is cleared", async () => {
    const el = create(listTileFixture);
    await flush();
    const { events } = listen(el);

    el.action = "";
    await flush();

    expect(el.hasAttribute("action")).toBe(false);
    expect(el.getAttribute("role")).toBeNull();
    expect(el.hasAttribute("tabindex")).toBe(false);
    el.click();
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(events).toHaveLength(0);
  });
  it("truncates the title only when truncate-title is set (issue 732)", async () => {
    const long = "Garmin HRM-Pro Plus Heart Rate Monitor:1234567890";
    const plain = create({ title: long });
    await flush();
    const plainTitle = plain.querySelector<HTMLElement>(".sb-list-tile__title");
    expect(plainTitle?.classList.contains("sb-name-cell")).toBe(false);
    expect(plainTitle?.getAttribute("title")).toBeNull();
    expect(plain.truncateTitle).toBe(false);

    const truncated = create({ title: long, truncateTitle: true });
    await flush();
    const title = truncated.querySelector<HTMLElement>(".sb-list-tile__title");
    expect(truncated.truncateTitle).toBe(true);
    expect(title?.classList.contains("sb-name-cell")).toBe(true);
    expect(title?.textContent).toBe(long);
    expect(title?.getAttribute("title")).toBe(long);

    truncated.truncateTitle = false;
    await flush();
    expect(title?.classList.contains("sb-name-cell")).toBe(false);
    expect(title?.getAttribute("title")).toBeNull();
    expect(title?.textContent).toBe(long);
  });
});

describe("ListTile stylesheet", () => {
  it("carries no colour or size literal beyond the 6 px status dot", () => {
    expect(colourLiterals(css)).toEqual([]);
    const withoutDotAndTracking = css
      .replace(/(?:inline|block)-size:\s*6px;/g, "")
      .replace(/letter-spacing:\s*[^;]*;/g, "");
    expect(withoutDotAndTracking).not.toMatch(/\b\d+(?:\.\d+)?(?:px|rem|em|ms)\b/);
  });

  it("uses the contract's surface, status and text tokens", () => {
    for (const token of [
      "--color-bg-surface",
      "--color-status-success",
      "--color-text-primary",
      "--color-text-secondary"
    ]) {
      expect(css).toContain(`var(${token})`);
    }
    for (const token of [
      "--type-small",
      "--type-caption",
      "--type-label",
      "--radius-pill",
      "--space-4",
      "--space-8"
    ]) {
      expect(css).toContain(`var(${token})`);
    }
  });

  it("lays the regions out in fixed grid areas and honours [hidden]", () => {
    expect(css).toContain('"dot title status"');
    expect(css).toContain('". meta status"');
    expect(css).toContain(".sb-list-tile [hidden]");
    expect(css).toContain("display: none;");
    expect(unresolvedVars(css)).toEqual([]);
  });
});

describe("ListTile busy ring identity (issue 731)", () => {
  it("keeps the same ring node across a re-render while the status stays busy", async () => {
    const el = create({
      title: "Tile",
      meta: "Meta",
      status: "Syncing",
      statusBusy: true
    });
    await flush();
    const ring = el.querySelector(".sb-spinner");
    expect(ring).not.toBeNull();

    el.title = "Other tile";
    await flush();
    expect(el.querySelector(".sb-spinner")).toBe(ring);
    expect(el.querySelector(".sb-list-tile__title")?.textContent).toBe("Other tile");

    el.statusBusy = false;
    await flush();
    expect(el.querySelector(".sb-spinner")).toBeNull();
    el.statusBusy = true;
    await flush();
    expect(el.querySelector(".sb-spinner")).not.toBeNull();

    el.status = "";
    await flush();
    expect(el.querySelector<HTMLElement>(".sb-list-tile__status")?.hidden).toBe(true);
    expect(el.querySelector(".sb-spinner")).toBeNull();
  });
});
