# Ownership

Johan owns Governance, including Core compatibility, acceptance and release
authorization. He also maintains this repository and verifies technical readiness.
PWG owns ecosystem architecture and the SDLC.

The [central register](https://github.com/anarchitects/anarchitecture-meta/blob/main/docs/ownership.md#governance-foundation-registration)
records these assignments. [ADR-0023](https://github.com/anarchitects/anarchitecture-meta/blob/main/adr/0023-independent-modeling-foundation.md#governance-core-placement-amendment)
sets the placement conditions. [Community retired its Core implementation](https://github.com/anarchitects/anarchitecture-community/pull/850).
Johan’s [handoff decision](docs/core-cutover.md) assigns Core development and
future releases solely to Governance effective 24 December 2026.
Under [#33](https://github.com/anarchitects/anarchitecture-governance/issues/33),
Governance maintains both the [native executable](packages/governance/cli/README.md)
and the [npm CLI, JavaScript API and adapter host](packages/governance/cli-js/README.md).
Community retains non-Nx integrations. Plugins retains Nx integration.

Native agov ships on crates.io. The npm handoff preserves the package identity,
existing versions and tags. Publication from this workspace stays disabled for
npm and for Core under [#25](https://github.com/anarchitects/anarchitecture-governance/issues/25).
