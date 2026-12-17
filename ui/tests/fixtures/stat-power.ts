// Fixture for the StatPower DOM test (UI-12). Every text differs from the
// master samples (206 / W / +3 W · effective FTP 225 W) so the props under
// test are proven to win over the defaults.
export const statPowerFixture = {
  label: "POWER · 3 s AVG",
  value: "214",
  unit: "W",
  delta: "+11 W · effective FTP 225 W",
  stale: true
};
