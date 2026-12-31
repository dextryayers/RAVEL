#!/usr/bin/env python3
"""Screenshot evidence harness for the RAVEL desktop shell (PLAN-2 P2-00.02).

Launches a built RAVEL binary on the current X11 display, captures named
PNGs of the primary surfaces, and writes a manifest with commit, sizes,
and SHA-256 per capture. View captures beyond the main window are
best-effort: they need python-xlib for synthetic input and are tuned for
a maximized 1920x1080 window. Missing input support degrades to the main
capture plus a manifest note, never to a fabricated image.

Usage:
  python3 scripts/screenshot_harness.py --binary /path/to/ravel
  python3 scripts/screenshot_harness.py --binary /path/to/ravel \\
      --project /home/you/Project/RV --out screenshots/
  python3 scripts/screenshot_harness.py --check --out screenshots/

Captures (best effort after the first):
  01-main.png              shell at launch (no project)
  02-settings.png          central Settings via command palette
  03-overview-project.png  live project home after opening --project
  04-assembly-live.png     Assembly after Open live + Run analysis
"""
import argparse
import hashlib
import json
import pathlib
import subprocess
import sys
import time

REPO = pathlib.Path(__file__).resolve().parent.parent


def git_commit() -> str:
    try:
        out = subprocess.run(
            ["git", "rev-parse", "HEAD"], cwd=REPO, capture_output=True, text=True, timeout=10
        )
        return out.stdout.strip() or "unknown"
    except Exception:
        return "unknown"


def capture(path: pathlib.Path) -> bool:
    path.parent.mkdir(parents=True, exist_ok=True)
    for cmd in (
        ["gnome-screenshot", "-f", str(path)],
        ["import", "-window", "root", str(path)],
    ):
        try:
            done = subprocess.run(cmd, capture_output=True, timeout=20)
        except Exception:
            continue
        if done.returncode == 0 and path.is_file() and path.stat().st_size > 0:
            return True
    return False


class X11:
    """Minimal synthetic input over Xlib; disables itself when unavailable."""

    def __init__(self):
        self.ok = False
        self.d = None
        try:
            from Xlib import X, display
            from Xlib.ext import xtest

            self.X = X
            self.xtest = xtest
            self.d = display.Display()
            self.ok = True
        except Exception:
            self.ok = False

    def ravel_window(self):
        found = []

        def walk(win):
            try:
                name = win.get_wm_name()
            except Exception:
                name = None
            if name and "RAVEL" in name:
                found.append(win)
            try:
                children = win.query_tree().children
            except Exception:
                return
            for child in children:
                walk(child)

        walk(self.d.screen().root)
        return found[-1] if found else None

    def focus_maximize(self) -> bool:
        if not self.ok:
            return False
        win = self.ravel_window()
        if win is None:
            return False
        try:
            scr = self.d.screen()
            if scr.width_in_pixels >= 1920 and scr.height_in_pixels >= 1080:
                win.configure(x=0, y=32, width=1920, height=1008)
            win.set_input_focus(self.X.RevertToParent, self.X.CurrentTime)
            win.configure(stack_mode=self.X.Above)
            self.d.sync()
            time.sleep(0.6)
            return True
        except Exception:
            return False

    def _type_text(self, text: str) -> None:
        shift = self.d.keysym_to_keycode(0xFFE1)
        for ch in text:
            needs_shift = ch.isupper() or ch == "_"
            base = ch.lower() if ch.isupper() else ("-" if ch == "_" else ch)
            kc = self.d.keysym_to_keycode(0x20 if base == " " else ord(base))
            if needs_shift:
                self.xtest.fake_input(self.d, self.X.KeyPress, shift)
                self.d.sync()
            self.xtest.fake_input(self.d, self.X.KeyPress, kc)
            self.d.sync()
            time.sleep(0.05)
            self.xtest.fake_input(self.d, self.X.KeyRelease, kc)
            if needs_shift:
                self.xtest.fake_input(self.d, self.X.KeyRelease, shift)
            self.d.sync()
            time.sleep(0.05)

    def click_rel(self, fx: float, fy: float, mode: str = "click", text: str = "") -> bool:
        if not self.ok:
            return False
        win = self.ravel_window()
        if win is None:
            return False
        try:
            win.set_input_focus(self.X.RevertToParent, self.X.CurrentTime)
            win.configure(stack_mode=self.X.Above)
            self.d.sync()
            time.sleep(0.3)
        except Exception:
            pass
        geom = win.get_geometry()
        x = int(geom.x + fx * geom.width)
        y = int(geom.y + fy * geom.height)
        self.xtest.fake_input(self.d, self.X.MotionNotify, x=x, y=y)
        self.d.sync()
        time.sleep(0.25)
        if mode == "ctrlk":
            ctrl = self.d.keysym_to_keycode(0xFFE3)
            kc = self.d.keysym_to_keycode(ord("k"))
            self.xtest.fake_input(self.d, self.X.KeyPress, ctrl)
            self.d.sync()
            self.xtest.fake_input(self.d, self.X.KeyPress, kc)
            self.d.sync()
            time.sleep(0.1)
            self.xtest.fake_input(self.d, self.X.KeyRelease, kc)
            self.xtest.fake_input(self.d, self.X.KeyRelease, ctrl)
            self.d.sync()
            time.sleep(0.8)
            self._type_text(text)
            time.sleep(0.3)
            ret = self.d.keysym_to_keycode(0xFF0D)
            self.xtest.fake_input(self.d, self.X.KeyPress, ret)
            self.d.sync()
            time.sleep(0.08)
            self.xtest.fake_input(self.d, self.X.KeyRelease, ret)
            self.d.sync()
        else:
            self.xtest.fake_input(self.d, self.X.ButtonPress, 1)
            self.d.sync()
            time.sleep(0.12)
            self.xtest.fake_input(self.d, self.X.ButtonRelease, 1)
            self.d.sync()
            if mode == "type":
                time.sleep(0.4)
                self._type_text(text)
        time.sleep(0.4)
        return True


def sha256(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="", help="Path to the RAVEL binary")
    parser.add_argument("--project", default="", help="Optional project directory to open")
    parser.add_argument("--out", default=str(REPO / "screenshots"))
    parser.add_argument("--settle", type=float, default=6.0, help="Seconds to wait after launch")
    parser.add_argument("--check", action="store_true", help="Verify an existing manifest")
    args = parser.parse_args()
    out_dir = pathlib.Path(args.out)

    if args.check:
        manifest_path = out_dir / "manifest.json"
        if not manifest_path.is_file():
            print(f"missing manifest: {manifest_path}", file=sys.stderr)
            return 1
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        failures = []
        for entry in manifest.get("files", []):
            path = out_dir / entry["name"]
            if not path.is_file():
                failures.append(f"missing {entry['name']}")
            elif path.stat().st_size != entry["bytes"] or sha256(path) != entry["sha256"]:
                failures.append(f"hash/size mismatch {entry['name']}")
            elif entry["bytes"] < 10_000:
                failures.append(f"suspiciously small capture {entry['name']}")
        if failures:
            print("screenshot check FAILED:", file=sys.stderr)
            for failure in failures:
                print(f"  - {failure}", file=sys.stderr)
            return 1
        print(f"screenshot check OK ({len(manifest.get('files', []))} captures)")
        return 0

    binary = pathlib.Path(args.binary) if args.binary else REPO / "target/release/ravel"
    if not binary.is_file():
        print(f"binary not found: {binary}", file=sys.stderr)
        return 1
    if not (args.project == "" or pathlib.Path(args.project).is_dir()):
        print(f"project directory not found: {args.project}", file=sys.stderr)
        return 1

    out_dir.mkdir(parents=True, exist_ok=True)
    steps: list[str] = []
    proc = subprocess.Popen(
        [str(binary)],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        start_new_session=True,
    )
    files: list[dict] = []

    def snap(name: str) -> None:
        path = out_dir / name
        ok = capture(path)
        if not ok:
            time.sleep(1)
            ok = capture(path)
        if ok:
            files.append({"name": name, "bytes": path.stat().st_size, "sha256": sha256(path)})
            steps.append(f"captured {name}")
        else:
            steps.append(f"FAILED capture {name}")

    try:
        time.sleep(args.settle)
        x11 = X11()
        focused = x11.focus_maximize()
        steps.append("window focus/maximize ok" if focused else "no X11 focus (main capture only)")
        snap("01-main.png")

        if x11.ok and focused:
            if args.project:
                x11.click_rel(0.107, 0.455, "type", args.project)
                x11.click_rel(0.130, 0.489, "click")
                time.sleep(4)
                x11.click_rel(0.224, 0.075, "click")
                time.sleep(2)
                snap("03-overview-project.png")
                x11.click_rel(0.711, 0.525, "click")
                time.sleep(4)
                x11.click_rel(0.805, 0.122, "click")
                time.sleep(7)
                snap("04-assembly-live.png")
            if x11.click_rel(0.5, 0.5, "ctrlk", "Settings"):
                time.sleep(2)
                snap("02-settings.png")
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except Exception:
            proc.kill()

    manifest = {
        "created_at_epoch": int(time.time()),
        "commit": git_commit(),
        "binary": str(binary),
        "project": args.project or None,
        "steps": steps,
        "files": files,
    }
    (out_dir / "manifest.json").write_text(
        json.dumps(manifest, indent=2) + "\n", encoding="utf-8"
    )
    print(f"captured {len(files)} screenshots into {out_dir}")
    for step in steps:
        print(f"  - {step}")
    return 0 if files else 1


if __name__ == "__main__":
    sys.exit(main())
