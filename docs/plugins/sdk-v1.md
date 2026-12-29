# RAVEL Plugin SDK v1 Policy

## Scope

RAVEL plugins are untrusted extensions unless a user explicitly approves the
`native-trusted` runtime. The stable contract is `plugin-api` major version 1.
The policy host is implemented in `plugin-runtime`; execution engines are
injected through `PluginExecutor` and are not implicitly launched by the core.

## Manifest contract

Required fields:

- reverse-domain lowercase `plugin.id`
- non-empty `plugin.version`
- `plugin.kind`, `plugin.runtime`, `plugin.entry`
- `plugin.ravel_api = "1"` or `"1.x"`
- `plugin.licence`

Wasm components must use an entry ending in `.wasm`. Native plugins must set
`native_trusted_acknowledged = true`, but that flag is not approval by itself.

## Capability lifecycle

1. The host validates the manifest and package path.
2. The package is staged without execution.
3. The analyst grants a capability set.
4. Effective capabilities are the intersection of requested and granted values.
5. Native-trusted execution additionally requires an explicit native approval.
6. The plugin may be enabled and passed to an injected executor.
7. Fuel, memory, wall-clock, completion, disable, and failure states are
   recorded as lifecycle audit events.

Filesystem, network, graph mutation, and native execution are deny-by-default.
A disabled or failed plugin requires a fresh approval decision before it can
be enabled again.

## Executor boundary

`PluginExecutor::run(manifest, effective_capabilities)` is the only execution
seam. A Wasmtime or native implementation must:

- consume the host-provided limits;
- return measured fuel, memory, elapsed time, and completion status;
- never receive capabilities outside the effective intersection;
- propagate failure so the policy host enters `failed`;
- retain audit context without leaking secrets.

The current repository slice supplies deterministic fixture executors and the
policy host. It does not claim that Wasmtime or native code execution is
bundled or available on every platform.

## Versioning

The `plugin-api` major version changes only for incompatible manifest or host
capability changes. New optional manifest fields are additive. Runtime
implementations must publish their tested engine/platform matrix before a
capability is displayed as supported.
