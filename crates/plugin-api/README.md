# plugin-api

Stable plugin contracts: `PluginManifest` (TOML `plugin.toml`, PLAN App. G.5), deny-by-default
`Capabilities`, host-enforced `PluginLimits`, and validation (API major, entry shape,
native-trusted acknowledgement). The Wasmtime host lands in PHASE-12 (`plugin-runtime`).

**Depends on:** shared-types, serde, toml.
