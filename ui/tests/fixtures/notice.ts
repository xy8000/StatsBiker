// Fixture for the Notice DOM test (UI-14, `cmp / notice-row`). The tone, label,
// cause and action all differ from the master's defaults (Tone=warning, sample
// `Stale · 18 s` / `last sample 18 s ago`, action `notice`) so the props under
// test are proven to win over the defaults.
export const noticeFixture = {
  tone: "danger",
  label: "Trainer not responding",
  cause: "no sample for 18 s",
  action: "reopenNotice"
};
