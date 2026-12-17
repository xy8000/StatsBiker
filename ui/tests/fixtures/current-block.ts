// Fixture for the CurrentBlock DOM test (UI-12). Every text, the zone and the
// progress differ from the master samples (SWEET SPOT / 203 W · 90 % FTP /
// 10:00 / z3) so the props under test are proven to win over the defaults.
export const currentBlockFixture = {
  name: "THRESHOLD",
  sub: "246 W · 95 % FTP",
  duration: "08:00",
  zone: "z4",
  progressPermille: 375
};
