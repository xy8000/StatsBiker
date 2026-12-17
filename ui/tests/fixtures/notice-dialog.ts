// Fixture for the NoticeDialog DOM test (UI-14, `cmp / notice-dialog`). Every
// prop differs from the master's sample/default (Tone=warning, the master
// title/body, `actionable`, 8 s countdown, `pause`/`sim` action names) so the
// props under test are proven to win over the defaults.
export const noticeDialogFixture = {
  tone: "success",
  title: "Trainer came back",
  body: "The trainer answered again and holds the target.",
  actionability: "recoverable",
  pauseName: "holdTarget",
  simName: "switchSim",
  countdownMs: 3000,
  cooldownMs: 9000
};
