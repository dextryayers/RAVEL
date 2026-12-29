# RAVEL Support and Maintenance Policy

## Support model

RAVEL is maintained as a local-first desktop application. Support is
best-effort through the project issue tracker and private vulnerability
reporting channel. There is no implicit service-level agreement, hosted
workspace, or automatic telemetry upload.

Maintainers may ask for:

- RAVEL, Rust/toolchain, operating-system, and WebView versions;
- exact reproduction steps with licence-clean fixtures;
- bounded, redacted logs or a support-bundle manifest;
- hashes and parser/error details for malformed inputs;
- screenshots that contain no secrets, private paths, or third-party data.

Never attach credentials, signing material, private binaries, customer data,
or unredacted host paths unless a maintainer explicitly requests a secure
transfer mechanism.

## Channels and maintenance windows

| Channel | Support expectation |
|---|---|
| Stable | Security fixes are backported for one subsequent minor train. |
| Beta | Used to validate fixes before stable; best-effort support. |
| Nightly | CI/development artifacts; best-effort support and no stability promise. |

A release is supportable only when its artifacts are signed by the release
pipeline and mandatory gates are passed or validly waived. Local development
builds do not acquire support status from passing unit tests alone.

## Security reports

Report suspected vulnerabilities through the repository's private security
channel. Include affected component, impact, reproduction fixture, logs with
secrets removed, and whether exploitation requires local access, a crafted
file, a malicious plugin, an MCP client, or another precondition.

Do not publish exploit details before maintainers have had a reasonable
opportunity to triage and prepare a fix. Security fixes may be released out of
sequence and backported within the policy above.

## Privacy and diagnostics

RAVEL is local-first:

- projects and evidence stay on the analyst's machine unless explicitly
  exported;
- support bundles contain only explicitly supplied diagnostic records;
- secret/path redaction and size/count limits are applied before a manifest
  is considered shareable;
- truncation is disclosed rather than silently omitted;
- no support bundle is uploaded automatically.

Review every manifest before sharing. Redaction is a safety net, not proof
that a diagnostic is free of sensitive data.

## End of life

When a minor train reaches end of life, its release notes and this policy will
state the successor supported train and migration boundary. Project database
and case-bundle schema changes require compatibility handling or a clear
migration path; unsupported schemas fail closed instead of being silently
downgraded.

## Acceptable use

RAVEL is for authorised analysis, including security research,
interoperability, education, and defence. Users are responsible for rights,
policies, and laws governing the binaries and systems they inspect. Product
support does not adjudicate ownership or permission.

## Versioning

- The application uses semantic versioning.
- `plugin-api` compatibility is versioned separately; incompatible changes
  bump its major version and old plugins fail validation.
- MCP and IPC wire contracts carry explicit versions.
- Case-bundle exports carry a schema revision and integrity digest.
