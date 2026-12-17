// Fixture for the ZoneRow DOM test (UI-15, `cmp / zone-row`). Every prop
// differs from the master's samples (zone z1, `Z1 Active recovery`,
// `05:00`, `10 %`, 100 per-mille) so the props under test are proven to win
// over the defaults.
export const zoneRowFixture = {
  zone: "z4",
  name: "Z4 Threshold",
  time: "12:30",
  pct: "42 %",
  sharePermille: 420
};
