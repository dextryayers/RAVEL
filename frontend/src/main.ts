/**
 * Frontend entrypoint: loads design tokens, registers the shell, mounts
 * `ravel-app`, and performs the first real backend connect (ping → current
 * project). In a plain browser this honestly lands in the disconnected
 * state - no mock backend is ever substituted.
 */

import "./styles/tokens.css";
import "./styles/base.css";
import "./shell/ravel-app.js";
import { projectStore } from "./stores/project-store.js";
import { uiStore } from "./stores/ui-store.js";

const root = document.getElementById("app");
if (root === null) {
  throw new Error("missing #app mount point");
}
root.append(document.createElement("ravel-app"));

void projectStore.connect().then((result) => {
  if (result.ok) {
    uiStore.log(
      "backend.connect",
      "ok",
      `api v${result.value.api_version} · app ${result.value.app_version}`,
    );
  } else {
    uiStore.log("backend.connect", "error", result.error.message);
  }
});
