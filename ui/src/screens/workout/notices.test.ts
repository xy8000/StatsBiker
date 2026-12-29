// <sb-screen-workout> notice tests (UI-14; NTC-01, NTC-02, NTC-04): the
// badge, the standing row, the 8 s announcement dialog and the helpers.

import { afterEach, describe, expect, it, vi } from "vitest";
import { Notice } from "../../components/Notice";
import { NoticeBadge } from "../../components/NoticeBadge";
import { t } from "../../copy/strings";
import { WORKOUT_ACTIONS } from "../Workout";
import {
  NOTICE_COOLDOWN_MS,
  activeAnnouncement,
  isActiveNotice,
  noticeCooldownMs,
  noticeCountdownSeconds,
  noticeOccurrenceKey,
  noticeRemainingMs,
  noticeSummary,
  noticeTone,
  primaryNotice,
  standingNotice
} from "./notices";
import * as Workout from "../Workout";
import {
  flush,
  fixtureDto,
  withLive,
  notice,
  renderDto,
  click,
  listen,
  listenOwn,
  scrim,
  withNotices,
  noticeShellOf,
  noticeDialogOf,
  standingRowOf
} from "../../../tests/workout-test-support";

describe("04 Workout screen — the notice badge (NTC-02)", () => {
  it("stays hidden while notices is empty or holds only resolved entries", async () => {
    const screen = await renderDto(fixtureDto());
    expect(screen.querySelector<HTMLElement>("sb-notice-badge")?.hidden).toBe(true);

    screen.dto = withLive({ notices: [notice({ state: "resolved", standing: false })] });
    await flush();
    expect(screen.querySelector<HTMLElement>("sb-notice-badge")?.hidden).toBe(true);
  });

  it("shows the badge with the severity tone for a raised notice", async () => {
    const screen = await renderDto(
      withLive({ notices: [notice({ severity: "danger", state: "raised" })] })
    );
    const badge = screen.querySelector("sb-notice-badge") as NoticeBadge;

    expect(badge.hidden).toBe(false);
    expect(badge.getAttribute("data-tone")).toBe("danger");
    expect(badge.count).toBeNull();
  });

  it("keeps the badge up for a standing entry and counts the open notices", async () => {
    const screen = await renderDto(
      withLive({
        notices: [
          notice({ id: "n-1", severity: "warning", state: "acknowledged", standing: true }),
          notice({ id: "n-2", severity: "danger", state: "raised" })
        ]
      })
    );
    const badge = screen.querySelector("sb-notice-badge") as NoticeBadge;

    expect(badge.hidden).toBe(false);
    // A standing notice is the primary one (NTC-01: the standing row stays).
    expect(badge.getAttribute("data-tone")).toBe("warning");
    expect(badge.count).toBe(2);
    expect(badge.querySelector(".sb-notice-badge__count")?.textContent).toBe("2");
    expect(badge.querySelector<HTMLElement>(".sb-notice-badge__count")?.hidden).toBe(false);
  });

  it("emits one notice action when the badge is tapped", async () => {
    const screen = await renderDto(withLive({ notices: [notice()] }));
    const seen = listen(screen);

    click(screen.querySelector("sb-notice-badge button"));
    await flush();

    expect(seen).toEqual([{ name: WORKOUT_ACTIONS.notice }]);
  });
});

describe("04 Workout screen — notices: standing row, dialog and 8 s cooldown (UI-14)", () => {
  // The fixture's ride clock sits at 2 250 000 ms; `notice()` raises at that
  // moment and clears 8 000 ms later (raisedAtMs 2 250 000, clearsAtMs
  // 2 258 000), so the announcement starts with the full 8 s on the clock.

  it("hands the notice's own action slots to the dialog: Pause alone in SIM (NTC-04)", async () => {
    const simNotice = notice({
      id: "erg-link_lost-1",
      title: "Trainer connection lost",
      body: "The trainer connection dropped. Target 203 W · measured no reading · attempt 1. Choose Pause.",
      actions: ["pause"],
      state: "raised"
    });
    const dto = withNotices([simNotice], 2_250_000);
    dto.controlMode = "sim";
    dto.enforcing = false;
    const screen = await renderDto(dto);

    const dialog = noticeDialogOf(screen);
    expect(dialog.body).toBe(
      "The trainer connection dropped. Target 203 W · measured no reading · attempt 1. Choose Pause."
    );
    expect(dialog.actions).toEqual(["pause"]);
    const buttons = [...dialog.querySelectorAll<HTMLButtonElement>(".sb-notice-dialog__slot")];
    expect(buttons.map((button) => button.getAttribute("data-slot"))).toEqual(["pause"]);
    expect(dialog.querySelector('[data-slot="sim"]')).toBeNull();

    // The Pause slot emits the notice action for that notice.
    const first = buttons[0];
    if (first === undefined) throw new Error("missing the Pause slot");
    const own = listenOwn(screen);
    click(first);
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.pause, noticeId: "erg-link_lost-1" }]);
  });

  it("opens the announcement dialog for a running notice with its own copy and 8 s", async () => {
    const raised = notice({
      title: "ERG target not taken",
      body: "The trainer accepted the target but power did not follow for 28 s.",
      severity: "warning",
      state: "raised"
    });
    const screen = await renderDto(withNotices([raised], 2_250_000));

    const shell = noticeShellOf(screen);
    expect(shell.hidden).toBe(false);
    const dialog = noticeDialogOf(screen);
    expect(dialog.tone).toBe("warning");
    expect(dialog.title).toBe("ERG target not taken");
    expect(dialog.body).toBe("The trainer accepted the target but power did not follow for 28 s.");
    expect(dialog.actionability).toBe("actionable");
    expect(dialog.countdownMs).toBe(8000);
    expect(dialog.cooldownMs).toBe(8000);
    expect(dialog.querySelector(".sb-notice-dialog__caption")?.textContent).toBe(
      "Clears itself in 8 s · logs cleared automatically"
    );
    expect(
      dialog.querySelector<HTMLElement>(".sb-notice-dialog__fill")?.style.getPropertyValue("width")
    ).toBe("100.00%");

    // The badge stays up beside the dialog (the announcement's icon, NTC-02).
    const badge = screen.querySelector("sb-notice-badge") as NoticeBadge;
    expect(badge.hidden).toBe(false);
    expect(badge.getAttribute("data-tone")).toBe("warning");
  });

  it("renders exactly two slots in order Pause then Sim, equal size, while actionable", async () => {
    const raised = notice({ actionability: "actionable", actions: ["pause", "sim"] });
    const screen = await renderDto(withNotices([raised], 2_250_000));
    const dialog = noticeDialogOf(screen);

    const buttons = [...dialog.querySelectorAll<HTMLButtonElement>("button")];
    expect(buttons).toHaveLength(2);
    expect(buttons.map((button) => button.getAttribute("data-slot"))).toEqual(["pause", "sim"]);
    expect(buttons.map((button) => button.textContent)).toEqual([
      t("components.noticeDialog.pause"),
      t("components.noticeDialog.sim")
    ]);
    // Equal size: one shared slot class, one grid column each (the stylesheet
    // contract in tests/notice-components-css.test.ts pins the 2-column grid),
    // Pause primary emphasis, Sim secondary — from the theme's action tokens.
    expect(buttons[0]?.classList.contains("sb-notice-dialog__slot")).toBe(true);
    expect(buttons[1]?.classList.contains("sb-notice-dialog__slot")).toBe(true);
    expect(buttons[0]?.classList.contains("sb-notice-dialog__slot-primary")).toBe(true);
    expect(buttons[1]?.classList.contains("sb-notice-dialog__slot-secondary")).toBe(true);
    expect(dialog.querySelector(".sb-notice-dialog__actions")).not.toBeNull();
  });

  it("emits the slot's action at once and steps the dialog aside for that occurrence", async () => {
    const screen = await renderDto(withNotices([notice()], 2_250_000));
    const events = listen(screen);

    click(noticeDialogOf(screen).querySelector('[data-slot="sim"]'));
    await flush();

    // The action reaches the shell with its own name (UI-22 forwards it).
    expect(events.some((detail) => detail.name === WORKOUT_ACTIONS.sim)).toBe(true);
    // NTC-02: an action tapped inside the dialog takes effect immediately and
    // the dialog steps aside — the cooldown keeps running underneath.
    expect(noticeShellOf(screen).hidden).toBe(true);
  });

  it("renders zero action controls while the notice is recoverable (NTC-04)", async () => {
    const recoverable = notice({ actionability: "recoverable", actions: null });
    const screen = await renderDto(withNotices([recoverable], 2_250_000));
    const dialog = noticeDialogOf(screen);

    expect(dialog.actionability).toBe("recoverable");
    expect(dialog.querySelectorAll("button")).toHaveLength(0);
    expect(dialog.querySelector(".sb-notice-dialog__actions")).toBeNull();
    expect(dialog.querySelector("[data-slot]")).toBeNull();
    // The description and the caption stay; the guide's "no action group".
    expect(dialog.title).toBe(recoverable.title);
    expect(dialog.querySelector(".sb-notice-dialog__caption")?.textContent).toBe(
      "Clears itself in 8 s · logs cleared automatically"
    );
  });

  it("counts the 8 s down from clearsAtMs − elapsedMs and closes at 0 with no user action", async () => {
    const raised = notice({ standing: true, state: "raised" });
    const screen = await renderDto(withNotices([raised], 2_250_000));
    const shell = noticeShellOf(screen);
    const dialog = noticeDialogOf(screen);

    expect(shell.hidden).toBe(false);
    expect(dialog.countdownSeconds).toBe(8);

    screen.dto = withNotices([raised], 2_252_500);
    await flush();
    expect(dialog.countdownSeconds).toBe(6);
    expect(dialog.countdownMs).toBe(5500);
    expect(dialog.querySelector<HTMLElement>(".sb-notice-dialog__fill")?.style.getPropertyValue("width")).toBe(
      "68.75%"
    );

    screen.dto = withNotices([raised], 2_257_999);
    await flush();
    expect(dialog.countdownSeconds).toBe(1);

    // The deadline: the announcement is no longer live — no tap closed it.
    screen.dto = withNotices([raised], 2_258_000);
    await flush();
    expect(shell.hidden).toBe(true);

    // The record itself still stands: the status row is there (NTC-01).
    expect(standingRowOf(screen)).not.toBeNull();
    expect(screen.querySelector("sb-notice-badge")).not.toBeNull();
  });

  it("does not restart the cooldown when the dialog is dismissed and reopened", async () => {
    const raised = notice();
    const screen = await renderDto(withNotices([raised], 2_250_000));
    const shell = noticeShellOf(screen);

    // Dismiss by tapping the scrim (style-guide §18 "not now").
    click(shell);
    await flush();
    expect(shell.hidden).toBe(true);

    // Same occurrence on the next poll, clock moved on: still dismissed.
    screen.dto = withNotices([raised], 2_254_000);
    await flush();
    expect(shell.hidden).toBe(true);

    // The badge opens the announcement again — the countdown is still
    // clearsAtMs − elapsedMs (4 s), not a fresh 8 s.
    click(screen.querySelector("sb-notice-badge button"));
    await flush();
    expect(shell.hidden).toBe(false);
    expect(noticeDialogOf(screen).countdownSeconds).toBe(4);
    expect(noticeDialogOf(screen).countdownMs).toBe(4000);
  });

  it("keeps a fresh occurrence closed after its dismissal but opens a re-raised one again", async () => {
    const raised = notice({ standing: true, state: "raised" });
    const screen = await renderDto(withNotices([raised], 2_250_000));
    click(noticeShellOf(screen));
    await flush();
    expect(noticeShellOf(screen).hidden).toBe(true);

    // The same occurrence re-raised at 2 252 000 with its own clearsAtMs.
    const again = notice({
      standing: true,
      state: "raised",
      raisedAtMs: 2_252_000,
      clearsAtMs: 2_260_000
    });
    screen.dto = withNotices([again], 2_252_000);
    await flush();
    expect(noticeShellOf(screen).hidden).toBe(false);
    expect(noticeDialogOf(screen).countdownSeconds).toBe(8);
  });

  it("shows the standing row for a condition that outlasts its announcement, with no action slots", async () => {
    const stale = notice({
      id: "n-stale",
      severity: "warning",
      title: "Stale · 18 s",
      body: "last sample 18 s ago",
      standing: true,
      state: "acknowledged",
      actionability: "recoverable",
      actions: null,
      raisedAtMs: 2_240_000,
      clearsAtMs: 2_248_000
    });
    const screen = await renderDto(withNotices([stale], 2_250_000));

    // The announcement is over (2_248_000 < 2_250_000): no dialog.
    expect(noticeShellOf(screen).hidden).toBe(true);

    const row = standingRowOf(screen);
    expect(row).not.toBeNull();
    expect(row?.parentElement).toBe(
      screen.querySelector(".sb-screen-workout__gauge-region") as HTMLElement
    );
    expect(row?.tone).toBe("warning");
    expect(row?.label).toBe("Stale · 18 s");
    expect(row?.cause).toBe("last sample 18 s ago");
    expect(row?.action).toBe(WORKOUT_ACTIONS.reopen);
    // No action slots in the row: only its own tap target.
    const buttons = [...(row as Notice).querySelectorAll("button")];
    expect(buttons).toHaveLength(1);
    expect(buttons[0]?.className).toBe("sb-notice__button");
    expect(row?.querySelector("[data-slot]")).toBeNull();
    // No cooldown of its own: the row is not a dialog.
    expect(row?.querySelector(".sb-notice-dialog")).toBeNull();
  });

  it("shows a standing-only sensor notice in the status row with no dialog and no action slots", async () => {
    // #325, NTC-01: the standing-only notice has no announcement at all —
    // clearsAtMs == raisedAtMs — so the phone opens no dialog; the row names
    // the source, and a tap asks the core for a fresh occurrence.
    const hrStale = notice({
      id: "source-ble:11:22:33:44:55:66-1",
      title: "Heart rate sensor not sending",
      body: "No heart-rate data from Garmin HRM-Dual. The system is still retrying.",
      actionability: "recoverable",
      actions: null,
      raisedAtMs: 2_250_000,
      clearsAtMs: 2_250_000,
      standing: true,
      state: "raised"
    });
    const screen = await renderDto(withNotices([hrStale], 2_250_000));

    expect(noticeShellOf(screen).hidden).toBe(true);
    const row = standingRowOf(screen);
    expect(row).not.toBeNull();
    expect(row?.tone).toBe("warning");
    expect(row?.label).toBe("Heart rate sensor not sending");
    expect(row?.cause).toBe("No heart-rate data from Garmin HRM-Dual. The system is still retrying.");
    expect(row?.action).toBe(WORKOUT_ACTIONS.reopen);
    expect(row?.querySelector("[data-slot]")).toBeNull();
    expect(row?.querySelector(".sb-notice-dialog")).toBeNull();

    const own = listenOwn(screen);
    click(row?.querySelector("button") ?? null);
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.reopen, noticeId: hrStale.id }]);
  });

  it("keeps the actionable notice's status row in front of a standing source notice", async () => {
    // Two conditions at once (#325): the standing-only HR notice stands
    // beside the actionable ERG fault — the status row shows the actionable
    // one so its Pause/Sim stay reachable; the badge counts both.
    const hrStale = notice({
      id: "source-ble:11:22:33:44:55:66-1",
      title: "Heart rate sensor not sending",
      body: "No heart-rate data from Garmin HRM-Dual. The system is still retrying.",
      actionability: "recoverable",
      actions: null,
      raisedAtMs: 2_250_000,
      clearsAtMs: 2_250_000,
      standing: true,
      state: "raised"
    });
    const erg = notice({
      id: "erg-deviation-2",
      title: "Trainer is not following the target",
      standing: true,
      raisedAtMs: 2_240_000,
      clearsAtMs: 2_248_000
    });
    const screen = await renderDto(withNotices([hrStale, erg], 2_250_000));

    const row = standingRowOf(screen);
    expect(row?.label).toBe("Trainer is not following the target");
    const badge = screen.querySelector("sb-notice-badge") as NoticeBadge;
    expect(badge.count).toBe(2);
  });

  it("removes the standing row when the condition resolves", async () => {
    const standing = notice({ standing: true, state: "acknowledged" });
    const screen = await renderDto(withNotices([standing], 2_250_000));
    expect(standingRowOf(screen)).not.toBeNull();

    screen.dto = withNotices([{ ...standing, state: "resolved", standing: false }], 2_250_000);
    await flush();
    expect(screen.querySelector("sb-notice")).toBeNull();
  });

  it("tapping the standing row emits reopen and a fresh occurrence announces again", async () => {
    const stale = notice({
      id: "n-stale",
      standing: true,
      state: "acknowledged",
      raisedAtMs: 2_240_000,
      clearsAtMs: 2_248_000
    });
    const screen = await renderDto(withNotices([stale], 2_250_000));
    expect(noticeShellOf(screen).hidden).toBe(true);

    const own = listenOwn(screen);
    click(standingRowOf(screen)?.querySelector("button") ?? null);
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.reopen, noticeId: "n-stale" }]);

    // The fixture flow answers the reopen with a fresh occurrence: raised now,
    // clearing 8 s later — its own 8 s (NTC-01).
    const fresh = notice({
      id: "n-stale",
      standing: true,
      state: "raised",
      raisedAtMs: 2_250_000,
      clearsAtMs: 2_258_000
    });
    screen.dto = withNotices([fresh], 2_250_000);
    await flush();

    expect(noticeShellOf(screen).hidden).toBe(false);
    const dialog = noticeDialogOf(screen);
    expect(dialog.countdownSeconds).toBe(8);
    expect(dialog.title).toBe(fresh.title);
  });

  it("asks for a fresh occurrence when the badge is tapped after the announcement cleared", async () => {
    const stale = notice({
      standing: true,
      state: "acknowledged",
      raisedAtMs: 2_240_000,
      clearsAtMs: 2_248_000
    });
    const screen = await renderDto(withNotices([stale], 2_250_000));
    expect(noticeShellOf(screen).hidden).toBe(true);

    const own = listenOwn(screen);
    click(screen.querySelector("sb-notice-badge button"));
    await flush();
    expect(own).toEqual([{ name: WORKOUT_ACTIONS.reopen, noticeId: stale.id }]);
    expect(noticeShellOf(screen).hidden).toBe(true);
  });

  it("leaves the gauge, the progress bar and the value rows box-identical open vs closed (NFR-27)", async () => {
    const raised = notice({ standing: true, state: "raised" });
    const screen = await renderDto(withNotices([raised], 2_250_000));

    const gaugeRegion = screen.querySelector(".sb-screen-workout__gauge-region") as HTMLElement;
    const stats = screen.querySelector(".sb-screen-workout__stats") as HTMLElement;
    const bar = screen.querySelector("sb-zone-progress-bar") as HTMLElement;
    const gauge = screen.querySelector("sb-gauge") as HTMLElement;

    // The dialog is open: snapshot the boxes behind it.
    const open = {
      gauge: gauge.outerHTML,
      gaugeRegion: gaugeRegion.outerHTML,
      bar: bar.outerHTML,
      stats: stats.outerHTML,
      children: [...screen.children].map((child) => child.className),
      screenStyle: screen.getAttribute("style"),
      gaugeClass: gauge.className,
      barClass: bar.className,
      statsClass: stats.className
    };
    expect(noticeShellOf(screen).hidden).toBe(false);
    expect(noticeShellOf(screen).parentElement).toBe(screen);

    // Close it (scrim tap) — nothing behind it is rebuilt, re-classed or
    // re-spaced, and no inline style is written anywhere on the screen.
    click(noticeShellOf(screen));
    await flush();
    expect(noticeShellOf(screen).hidden).toBe(true);

    expect(gauge.outerHTML).toBe(open.gauge);
    expect(gaugeRegion.outerHTML).toBe(open.gaugeRegion);
    expect(bar.outerHTML).toBe(open.bar);
    expect(stats.outerHTML).toBe(open.stats);
    expect([...screen.children].map((child) => child.className)).toEqual(open.children);
    expect(screen.getAttribute("style")).toBe(open.screenStyle);
    expect(gauge.className).toBe(open.gaugeClass);
    expect(bar.className).toBe(open.barClass);
    expect(stats.className).toBe(open.statsClass);

    // And the reverse: reopening it moves nothing either.
    screen.dto = withNotices([raised], 2_251_000);
    await flush();
    screen.dto = withNotices([{ ...raised, raisedAtMs: 2_251_000, clearsAtMs: 2_259_000 }], 2_251_000);
    await flush();
    expect(noticeShellOf(screen).hidden).toBe(false);
    expect(gaugeRegion.outerHTML).toBe(open.gaugeRegion);
    expect(stats.outerHTML).toBe(open.stats);
    expect(bar.outerHTML).toBe(open.bar);
  });

  it("gives the DSN-14 pause card priority over the notice dialog while paused", async () => {
    const raised = notice();
    const paused = withNotices([raised], 2_250_000);
    paused.paused = true;
    const screen = await renderDto(paused);

    expect(scrim(screen).hidden).toBe(false);
    expect(noticeShellOf(screen).hidden).toBe(true);

    // Back to running inside the announcement's 8 s: the dialog returns.
    screen.dto = withNotices([raised], 2_250_000);
    await flush();
    expect(scrim(screen).hidden).toBe(true);
    expect(noticeShellOf(screen).hidden).toBe(false);
  });
});

describe("04 Workout screen — helpers", () => {
  it("summarises the active notices: severity tone, actionable first, count", () => {
    expect(noticeTone("danger")).toBe("danger");
    expect(noticeTone("INFO")).toBe("info");
    expect(noticeTone("bogus")).toBe("warning");
    expect(noticeTone(null)).toBe("warning");

    expect(isActiveNotice(notice({ state: "resolved" }))).toBe(false);
    expect(isActiveNotice(notice({ state: "resolved", standing: true }))).toBe(true);
    expect(isActiveNotice(notice({ state: "raised" }))).toBe(true);

    expect(noticeSummary([])).toBeNull();
    expect(noticeSummary(null)).toBeNull();
    expect(noticeSummary([notice({ state: "resolved" })])).toBeNull();
    expect(noticeSummary([notice({ severity: "success", state: "acknowledged" })])).toEqual({
      tone: "success",
      count: 1
    });
    // #325: an actionable notice leads the summary; a standing record only
    // leads when no actionable one is open (NTC-02, NTC-04).
    expect(
      noticeSummary([
        notice({ id: "a", severity: "danger", state: "raised" }),
        notice({ id: "b", severity: "info", state: "raised", standing: true })
      ])
    ).toEqual({ tone: "danger", count: 2 });
    expect(
      noticeSummary([
        notice({ id: "c", severity: "info", state: "raised", standing: true }),
        notice({ id: "d", severity: "success", state: "raised", standing: false })
      ])
    ).toEqual({ tone: "info", count: 2 });
  });

  it("computes the cooldown from clearsAtMs − elapsedMs and never goes negative", () => {
    expect(noticeRemainingMs({ clearsAtMs: 2_258_000 }, 2_250_000)).toBe(8000);
    expect(noticeRemainingMs({ clearsAtMs: 2_258_000 }, 2_257_500)).toBe(500);
    expect(noticeRemainingMs({ clearsAtMs: 2_258_000 }, 2_258_000)).toBe(0);
    expect(noticeRemainingMs({ clearsAtMs: 2_258_000 }, 2_260_000)).toBe(0);
    expect(noticeRemainingMs({ clearsAtMs: 2_258_000 }, null)).toBe(2_258_000);
    expect(noticeRemainingMs(null, 2_250_000)).toBe(0);
    expect(noticeRemainingMs({ clearsAtMs: Number.NaN }, 2_250_000)).toBe(0);

    expect(noticeCooldownMs({ raisedAtMs: 2_250_000, clearsAtMs: 2_258_000 })).toBe(8000);
    expect(noticeCooldownMs({ raisedAtMs: 2_258_000, clearsAtMs: 2_250_000 })).toBe(
      NOTICE_COOLDOWN_MS
    );
    expect(noticeCooldownMs(null)).toBe(NOTICE_COOLDOWN_MS);

    expect(noticeCountdownSeconds(8000)).toBe(8);
    expect(noticeCountdownSeconds(7999)).toBe(8);
    expect(noticeCountdownSeconds(1000)).toBe(1);
    expect(noticeCountdownSeconds(999)).toBe(1);
    expect(noticeCountdownSeconds(0)).toBe(0);
    expect(noticeCountdownSeconds(-5)).toBe(0);
    expect(noticeCountdownSeconds(null)).toBe(0);
  });

  it("picks the running announcement newest first, skipping resolved and cleared notices", () => {
    const first = notice({
      id: "a",
      raisedAtMs: 2_240_000,
      clearsAtMs: 2_248_000
    });
    const second = notice({
      id: "b",
      raisedAtMs: 2_250_000,
      clearsAtMs: 2_258_000
    });

    // Both live at 2_250 000: the newest occurrence is the announcement.
    expect(activeAnnouncement([first, second], 2_250_000)?.id).toBe("b");
    // First cleared (2_248 000), second resolved: nothing is announced.
    expect(activeAnnouncement([first, { ...second, state: "resolved" }], 2_250_000)).toBeNull();
    // A resolved record never announces, even inside its 8 s.
    expect(activeAnnouncement([{ ...second, state: "resolved" }], 2_250_000)).toBeNull();
    // A standing record whose announcement cleared announces nothing.
    expect(activeAnnouncement([{ ...first, standing: true }], 2_255_000)).toBeNull();
    expect(activeAnnouncement([], 2_250_000)).toBeNull();
    expect(activeAnnouncement(null, 2_250_000)).toBeNull();
  });

  it("picks the standing notice (open only) and names one occurrence", () => {
    const standingA = notice({ id: "s", standing: true, raisedAtMs: 1, clearsAtMs: 2 });
    const standingB = notice({ id: "t", standing: true, raisedAtMs: 2, clearsAtMs: 3 });

    expect(standingNotice([notice(), standingA, standingB])?.id).toBe("s");
    expect(standingNotice([{ ...standingA, state: "resolved" }])).toBeNull();
    expect(standingNotice([notice({ state: "raised" })])).toBeNull();
    expect(standingNotice(null)).toBeNull();

    expect(noticeOccurrenceKey(standingA)).toBe("s@1");
    expect(noticeOccurrenceKey({ ...standingA, raisedAtMs: 5 })).toBe("s@5");
  });

  it("puts an actionable notice ahead of a standing source notice when both are open", () => {
    // #325: a standing-only sensor notice (`clearsAtMs == raisedAtMs`,
    // recoverable, no actions) must never push the Pause/Sim slots of an
    // actionable ERG fault notice off the surface (NTC-02, NTC-04).
    const hrStale = notice({
      id: "source-ble:11:22:33:44:55:66-1",
      title: "Heart rate sensor not sending",
      body: "No heart-rate data from Garmin HRM-Dual. The system is still retrying.",
      actionability: "recoverable",
      actions: null,
      raisedAtMs: 2_250_000,
      clearsAtMs: 2_250_000,
      standing: true,
      state: "raised"
    });
    const erg = notice({ id: "erg-deviation-2", standing: true });

    expect(primaryNotice([hrStale, erg])?.id).toBe("erg-deviation-2");
    expect(primaryNotice([hrStale])?.id).toBe(hrStale.id);
    expect(noticeSummary([hrStale, erg])).toEqual({ tone: "warning", count: 2 });
    expect(primaryNotice([{ ...erg, state: "resolved", standing: false }, hrStale])?.id).toBe(
      hrStale.id
    );
    expect(primaryNotice([])).toBeNull();
    expect(primaryNotice(null)).toBeNull();
  });
});

afterEach(() => {
  Workout.unmount();
  document.body.replaceChildren();
  vi.useRealTimers();
});
