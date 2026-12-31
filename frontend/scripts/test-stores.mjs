/**
 * Store contract tests (PLAN-1 PHASE-10.02/10.04).
 *
 * Compiles the DOM-free stores with the repo TypeScript and asserts their
 * corruption/clamp/cap contracts in Node. Run: `npm run test:stores`.
 */
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const tscBin = path.join(root, "node_modules", "typescript", "bin", "tsc");
if (!existsSync(tscBin)) {
  console.error("typescript not installed; run `npm ci` first");
  process.exit(2);
}

const outDir = mkdtempSync(path.join(tmpdir(), "ravel-stores-test-"));
try {
  execFileSync(
    process.execPath,
    [
      tscBin,
      "src/stores/workspace-store.ts",
      "src/stores/ui-store.ts",
      "--outDir",
      outDir,
      "--module",
      "esnext",
      "--moduleResolution",
      "bundler",
      "--target",
      "es2022",
      "--strict",
      "--skipLibCheck",
    ],
    { cwd: root, stdio: "inherit" },
  );

  const { WorkspaceStore } = await import(path.join(outDir, "workspace-store.js"));
  const { UiStore } = await import(path.join(outDir, "ui-store.js"));

  // --- WorkspaceStore: tabs, bookmarks, layout corruption fallbacks ---
  const ws = new WorkspaceStore();
  assert.equal(ws.getState().activeView, "overview");
  assert.equal(ws.getState().tabs.length, 1);

  ws.openView("assembly");
  assert.equal(ws.getState().activeView, "assembly");
  assert.equal(ws.getState().tabs.length, 2);
  ws.closeView("assembly");
  assert.equal(ws.getState().activeView, "overview");
  ws.closeView("overview"); // non-closable: must be a no-op
  assert.equal(ws.getState().tabs.length, 1);

  ws.toggleBookmark("0x1000");
  assert.equal(ws.isBookmarked("0x1000"), true);
  ws.toggleBookmark("0x1000");
  assert.equal(ws.isBookmarked("0x1000"), false);

  ws.selectAddress("0x100");
  ws.selectAddress("0x200");
  assert.equal(ws.getState().selectedRva, "0x200");
  assert.equal(ws.canGoBack(), true);
  ws.goBack();
  assert.equal(ws.getState().selectedRva, "0x100");
  assert.equal(ws.canGoForward(), true);
  ws.goForward();
  assert.equal(ws.getState().selectedRva, "0x200");
  ws.goBack();
  ws.selectAddress("0x300");
  assert.equal(ws.canGoForward(), false, "new selection truncates forward history");
  assert.equal(ws.getState().selectedRva, "0x300");

  ws.setPanelWidths(1, 99999);
  assert.equal(ws.getState().leftWidth, 200);
  assert.equal(ws.getState().rightWidth, 560);

  ws.setRightTab("ai");
  assert.equal(ws.getState().rightTab, "ai");
  assert.equal(ws.getState().inspectorOpen, true, "right tab selection opens the panel");
  ws.setRightTab("live");
  assert.equal(ws.getState().rightTab, "live");

  ws.openView("settings");
  assert.equal(ws.getState().activeView, "settings");
  assert.equal(ws.getState().tabs.length, 2);
  ws.closeView("settings");
  assert.equal(ws.getState().activeView, "overview");
  assert.equal(ws.getState().tabs.length, 1);

  ws.setBottomHeight(99999);
  assert.equal(ws.getState().bottomHeight, 520);
  ws.setBottomHeight(1);
  assert.equal(ws.getState().bottomHeight, 110);
  ws.setPanelWidths(300.6, 300.4);
  assert.equal(ws.getState().leftWidth, 301, "fractional widths round at the store boundary");
  assert.equal(ws.getState().rightWidth, 300, "fractional widths round at the store boundary");
  ws.setBottomHeight(150.5);
  assert.equal(ws.getState().bottomHeight, 151, "fractional bottom height rounds");

  assert.equal(ws.applyLayout("not-an-object"), false);
  assert.equal(
    ws.applyLayout({
      activeView: "nope-not-a-view",
      leftWidth: 99999,
      rightWidth: -5,
      bottomHeight: 250,
      bookmarks: [
        { rva: 42, label: "bad rva type" },
        { rva: "0x2000", label: "valid" },
        "junk",
      ],
    }),
    true,
  );
  const restored = ws.getState();
  assert.equal(restored.activeView, "overview", "unknown view falls back to overview");
  assert.equal(restored.leftWidth, 520, "left width clamped to max");
  assert.equal(restored.rightWidth, 260, "right width clamped to min");
  assert.equal(restored.bottomHeight, 250, "bottom height restored from layout");
  assert.deepEqual(restored.bookmarks, [{ rva: "0x2000", label: "valid" }]);

  // --- UiStore: bounded session log + state transitions ---
  const ui = new UiStore();
  for (let i = 0; i < 250; i += 1) ui.log("test.action", "info", `line ${i}`);
  const lines = ui.getState().logLines;
  assert.equal(lines.length, 200, "session log stays bounded at 200 lines");
  assert.equal(lines[lines.length - 1].detail, "line 249");
  ui.setDensity("compact");
  assert.equal(ui.getState().density, "compact");
  ui.setFontScale("large");
  assert.equal(ui.getState().fontScale, "large");

  console.log("store contract tests OK");
} finally {
  rmSync(outDir, { recursive: true, force: true });
}
