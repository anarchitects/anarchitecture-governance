# Ownership

Johan owns Governance, including Core compatibility, acceptance and release
authorization. He also maintains this repository and verifies technical readiness.
PWG owns ecosystem architecture and the SDLC.

The [central register](https://github.com/anarchitects/anarchitecture-meta/blob/main/docs/ownership.md#governance-foundation-registration)
records these assignments. [ADR-0023](https://github.com/anarchitects/anarchitecture-meta/blob/main/adr/0023-independent-modeling-foundation.md#governance-core-placement-amendment)
sets the placement conditions. [Community retired its Core implementation](https://github.com/anarchitects/anarchitecture-community/pull/850).
Johan’s [handoff decision](docs/core-cutover.md) assigns Core development and
future releases solely to Governance effective 24 December 2026.
Governance develops the [native CLI](packages/governance/cli/README.md) under
[#33](https://github.com/anarchitects/anarchitecture-governance/issues/33).
Community retains the npm CLI, its JavaScript API and non-Nx integrations.
Plugins retains Nx integration.
Core publication remains disabled under [#25](https://github.com/anarchitects/anarchitecture-governance/issues/25).
The native CLI targets crates.io only. Johan must authorize its first
publication separately from the release tag.
