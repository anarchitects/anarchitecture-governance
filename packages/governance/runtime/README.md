# Governance runtime

This Rust library shares integration handling between the [agov CLI](../cli)
and the [Python dbt host](../host-dbt). Both link the runtime directly.
Users install their chosen host and a trusted integration.

The host passes a selected ID, explicit paths and options to
`Integration::resolve`. The runtime reads the operator registration, exchanges
[versioned JSON](../../../docs/agov-compatibility.md#executable-integration-contract)
with the integration and calls the public Core API for normalization,
policy and scoring. Hosts retain command parsing, artifact handling,
rendering and exit policy. The runtime has no dbt dependency.

Run `NX_NO_CLOUD=true yarn nx run governance-runtime-rust:test` from the
repository root. This workspace library is unpublished.
