// Fixture for the OverviewStrip DOM test (UI-12). The blocks differ from the
// master's seven labels (WU / SS / EC ...) so the DTO-driven labels are
// proven to win, and the progress sits past the mid-point.
export const overviewStripFixture = {
  blocks: [
    { label: "WARM", zone: "z2", durationS: 300 },
    { label: "WORK", zone: "z3", durationS: 600 },
    { label: "REC", zone: "z1", durationS: 120 }
  ],
  progressPermille: 625
};
