# RAVEL Release Runbook

## Purpose and current boundary

This runbook governs promotion from a development build to a supportable
release candidate. The repository contains deterministic release-policy
contracts (`crates/release-engineering`) and a Release Center snapshot. It does
**not** by itself sign, notarise, publish, or update artifacts. Those actions
require authenticated CI/release runners and platform tooling.

A build must never be described as signed, notarised, or released from a local
policy test. The Release Center correctly reports `unavailable` when no
verified artifact record or gate evidence is attached.

## Inputs that must be pinned

- Rust toolchain recorded in CI and `rustup` configuration.
- `Cargo.lock` and `frontend/package-lock.json` committed for the candidate.
- Frontend production build from the same commit as the Rust shell.
- Platform runner images pinned by the CI configuration.
- Signing identities, timestamps, and notarisation credentials held only in
  the release environment; never in the repository or support bundles.

For reproducible-build work, record `SOURCE_DATE_EPOCH`, compiler versions,
dependency locks, build paths policy, and artifact hashes in the release
evidence. Do not claim byte-for-byte reproducibility until two independent
clean builds produce identical hashes.

## Channels

| Channel | Audience | Artifact rule |
|---|---|---|
| `nightly` | Developers and CI consumers | Unsigned artifacts may be listed for testing; they are not stable promotions. |
| `beta` | Opt-in testers | Verified signatures and mandatory gates required, unless a valid waiver is attached. |
| `stable` | Normal users | Verified signatures, all mandatory gates passed or validly waived, signed update metadata, and rollback artifact required. |

No silent forced updates. Update checks and installation remain explicit user
actions.

## Artifact record

Every candidate artifact needs:

- stable artifact id;
- semantic version (`major.minor.patch`);
- channel and target platform;
- lowercase SHA-256 digest;
- size in bytes;
- signature state from a real verifier;
- redacted provenance locator.

Artifact bytes, signing keys, passwords, tokens, and host credentials are
never stored in release-policy records or support bundles.

## Gate policy

Mandatory gates include the platform matrix, security audit, signer
verification, differential accuracy, and install/upgrade/uninstall checks.

- `passed` requires attached evidence from an executed probe.
- `failed` and `unavailable` block mandatory promotion.
- `waived` requires actor, reason/compensating control, and expiry time.
- Expired or incomplete waivers block promotion.
- Beta/stable artifacts with missing, invalid, or unassessed signatures block
  promotion.

Update selection must be monotonic within the selected channel/platform: a
lower version, wrong channel, wrong platform, or unsigned beta/stable record
is never selected.

## Platform handoff

The desktop matrix is modelled by `TargetPlatform::ALL_DESKTOP` and checked by
the `desktop-core-targets` CI job:

- Windows: `i686-pc-windows-msvc`, `x86_64-pc-windows-msvc`,
  `aarch64-pc-windows-msvc`
- Linux: `i686-unknown-linux-gnu`, `x86_64-unknown-linux-gnu`,
  `aarch64-unknown-linux-gnu`
- macOS: `x86_64-apple-darwin`, `aarch64-apple-darwin`

A core `cargo check` proves compile compatibility for the non-shell workspace
only. It does not prove that the Tauri shell linked, packaged, installed, or
upgraded on that target.

### Linux

CI must build and test the `.deb` (where the distro floor applies) and portable
AppImage candidates, install each on a clean runner for the relevant
architecture, upgrade from the previous retained artifact, and verify rollback.
Record distro, glibc, and WebKitGTK versions with the evidence. Publish hashes
and package metadata with the candidate.

### Windows

CI must build the 32-bit and 64-bit installers (plus AArch64 where the runner
supports it), apply the configured code-signing credential, verify the
signature with platform tooling, and execute install/upgrade/uninstall checks.
Record whether WebView2 Evergreen was preinstalled or bootstrapped.

### macOS

CI must build Intel and Apple Silicon DMG/app bundles, sign them, submit them
for notarisation when the release policy requires it, staple/verify the result
as applicable, and retain the notary response identifier as redacted
provenance. A universal binary may be added only after both slices are built
and verified.

None of these steps is considered complete from a successful local
`cargo test`, core target check, or frontend build.

## Rollback

1. Identify the bad version, affected channel/platform, and evidence locator.
2. Select the newest previously verified artifact below the bad version.
3. Create a rollback record with actor, reason, from/to versions, and time.
4. Publish rollback metadata through the same signed channel mechanism.
5. Verify affected users can return to the prior version without project data
   loss.
6. Keep the bad artifact revoked/quarantined in the release ledger; do not
   silently replace bytes under the same version.

## Support bundle

A support bundle is a bounded manifest of explicitly supplied diagnostic
records. Before sharing:

- apply secret/path redaction;
- enforce entry-count and byte limits;
- verify the deterministic digest;
- review the manifest for binaries, credentials, host paths, and personal
  data;
- disclose truncation when present.

The support manifest contract does not authorize automatic upload. Sharing is
an explicit analyst action.

## Release-candidate checklist

- [ ] Candidate commit and dependency locks recorded.
- [ ] Rust workspace tests, boundary check, shell compile, frontend
      typecheck/build, licence/advisory checks green in CI.
- [ ] Benchmark and differential evidence attached with corpus/profile names.
- [ ] Platform install/upgrade/uninstall evidence attached.
- [ ] Signatures verified by an independent verifier.
- [ ] Mandatory gates passed or validly waived with expiry.
- [ ] Rollback artifact verified.
- [ ] Release notes match supported tiers and unavailable backends.
- [ ] Artifact hashes and SBOM/checksum publication prepared.

If any mandatory item is missing, the candidate remains unavailable or failed;
it is not relabelled as ready.
