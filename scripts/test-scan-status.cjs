const assert = require("node:assert/strict");
(async () => {
  const { scanMessage } = await import("../frontend/src/controls/scan-messages.js");
  const notice = scanMessage({
    paused: true, sourceAvailable: false, usage: { errors: 2, conflicting_sessions: 1 },
  });
  assert.match(notice, /paused/);
  assert.match(notice, /unavailable/);
  assert.match(notice, /2 source read/);
  assert.match(notice, /1 conflicting/);
  assert.equal(scanMessage({
    paused: false, sourceAvailable: true, usage: { errors: 0, conflicting_sessions: 0 },
  }), "");
  console.log("Scan status checks passed.");
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
