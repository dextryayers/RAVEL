#!/usr/bin/env bash
# Dry-run install matrix for locally built packages (PLAN-2 P2-12.002 lite).
#
# Verifies package structure without root: extracts payloads to a temp
# dir, checks the binary, desktop entry, and icon, and validates
# SHA256SUMS.txt when present. This is not a substitute for clean-runner
# install/launch/uninstall transcripts, which remain release-workflow
# work on native runners (Windows and macOS formats cannot be built or
# exercised on a Linux host).
#
# Usage: scripts/install_matrix.sh [artifacts-dir]   (default: installers/)
set -euo pipefail

DIR="${1:-installers}"
failures=0

note() { echo "[matrix] $*"; }
fail() { echo "[matrix] FAIL: $*" >&2; failures=$((failures + 1)); }

if [ ! -d "$DIR" ]; then
  echo "artifacts directory not found: $DIR" >&2
  exit 1
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

deb="$(find "$DIR" -maxdepth 1 -name '*.deb' | head -n 1)"
if [ -n "$deb" ]; then
  note "checking deb: $deb"
  mkdir -p "$TMP/deb"
  if dpkg-deb -x "$deb" "$TMP/deb" 2>/dev/null; then
    [ -x "$TMP/deb/usr/bin/ravel" ] || fail "deb missing executable usr/bin/ravel"
    grep -rq "^Exec=" "$TMP/deb/usr/share/applications/" \
      || fail "deb desktop entry missing Exec="
    find "$TMP/deb/usr/share/icons" -name 'ravel.png' | grep -q . \
      || fail "deb missing hicolor ravel.png icon"
  else
    fail "deb extraction failed"
  fi
else
  note "no .deb artifact present (skipped)"
fi

rpm_file="$(find "$DIR" -maxdepth 1 -name '*.rpm' | head -n 1)"
if [ -n "$rpm_file" ]; then
  note "checking rpm: $rpm_file"
  mkdir -p "$TMP/rpm"
  if command -v rpm2cpio >/dev/null && (cd "$TMP/rpm" && rpm2cpio "$OLDPWD/$rpm_file" 2>/dev/null | cpio -idm --quiet 2>/dev/null); then
    [ -x "$TMP/rpm/usr/bin/ravel" ] || fail "rpm missing executable usr/bin/ravel"
  else
    fail "rpm extraction failed (rpm2cpio/cpio unavailable or corrupt package)"
  fi
else
  note "no .rpm artifact present (skipped)"
fi

if [ -f "$DIR/SHA256SUMS.txt" ]; then
  note "verifying checksums"
  (cd "$DIR" && sha256sum -c SHA256SUMS.txt >/dev/null) \
    || fail "SHA256SUMS verification failed"
else
  note "no SHA256SUMS.txt (skipped checksum verification)"
fi

if [ "$failures" -gt 0 ]; then
  echo "[matrix] FAILED with $failures problem(s)" >&2
  exit 1
fi
echo "[matrix] PASS (structure only; clean-runner install transcripts remain P2-12 release work)"
