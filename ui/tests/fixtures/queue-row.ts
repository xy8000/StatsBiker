// Fixture for the QueueRow DOM test (UI-37). Every copy prop differs from the
// master samples (label, meta, chip state) so each prop is proven to win over
// its default; the action name is one the screen would answer.
export const queueRowFixture = {
  label: "Sweet Spot 60",
  meta: "2 Dec · 08:12 · 1 attempt",
  state: "failed",
  action: "openRow"
};
