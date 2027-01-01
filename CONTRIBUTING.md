# Contributing to Governance Foundation

Submit Core, native agov, npm CLI and native dbt changes here and run the [local checks](README.md#verify-the-workspace).
Use `governance-cli` for the JavaScript API and Node.js host.
Use `governance-host-dbt` for the standalone Python host and its private
PyO3 binding. The CLI and Python host share `governance-runtime-rust`.
Keep artifact handling and reports in the hosts and dbt logic in the integration.

Use `@nxlv/python` for uv, Ruff, tests and packaging. Run
`yarn nx run governance-host-dbt:sync` for locked setup. The plugin's
`build` executor stages a copy without the parent Cargo workspace or
sibling crates. Its `run-commands` executor runs `uv build --no-sources`
in the project so Maturin can include path dependencies in the sdist.
See [Plugins #777](https://github.com/anarchitects/anarchitecture-plugins/issues/777#issuecomment-8098874867).

Follow the [ownership boundaries](OWNERSHIP.md) established at cutover.
Community maintains the existing non-Nx integrations during migration. Plugins maintains Nx integration.

Keep each native ecosystem integration in a sibling library under
`packages/governance/`. Its adapter extracts facts and its extension interprets
them. Keep both modules and their fixtures together, as in
[`dbt/`](packages/governance/dbt) for [#34](https://github.com/anarchitects/anarchitecture-governance/issues/34).
The generic CLI composes independently installed integrations through the
[versioned process contract](docs/agov-compatibility.md#executable-integration-contract).
Keep executable selection in the operator environment and integration-specific
logic in the sibling package. Integrations
must work without the CLI, and Core stays technology-neutral. A separate
workspace library does not require independent publication.

Use a Conventional Commit PR title. For repository-wide changes use an unscoped
header such as `build: align the workspace toolchain`. Any scope must match a name
from `yarn nx show projects`. The allowed types and bumps live in `nx.json`.
All current public packages have shipped. Reserve `init` for the history of
unreleased projects. Use `governance-cli-rust` for native CLI changes and
`governance-host-dbt` for the Python host.
CI checks the title
and the resulting main commit. For a history-preserving GitHub merge, keep
the Conventional Commit title in the first paragraph below the generated
merge subject. Run `yarn nx format:write --all` for Oxfmt,
`yarn nx run workspace-checks:lint` for workspace Oxlint checks and the full checks before review.

## CI and caching

CI verifies the checked-out SHA before Nx starts. The workspace checks and
format check always run. PRs also check affected projects
against their base. Main and uncertain comparisons run the full set. Prepare
locked Cargo dependencies before discovery. Keep macOS native production and
packaging on the qualified host. Review actual PR and main attribution, remote
cache access and runner cost with Johan before accepting hosted rollout.
Distribution stays off for this small graph pending measured benefit.

Keep the Nx Cloud workspace default read-only. Store the read-write CI token
only as `NX_CLOUD_ACCESS_TOKEN` in the `nx-cloud-main` GitHub environment,
restricted to the `main` branch. Only the full verification step on a
protected push to `main` uses it. Without the token, checks run with remote
caching disabled. PRs, setup and release builds stay off Nx Cloud. Never
publish PR build outputs. After a cache security notice, clear each persistent
checkout with `NX_NO_CLOUD=true yarn nx reset`.

On the next protected run, match the commit SHA and author in Nx Cloud
to GitHub and confirm a cache write succeeded. Verify reuse on a later
clean runner with a remote hit for the same task hash. A green check
alone does not establish either result.

Nx may cache deterministic compilation, typechecking, lint and tests with
declared inputs. Graph and commit checks, live packaging and isolated qualification
run fresh. Among inferred Cargo tasks, only the two [reviewed Core compile
steps](docs/core-parity.md#nx-rust-007-integration) may use the trusted local
cache on macOS ARM64. Recheck the locked dependencies, features, build scripts
and procedural macros before changing either review digest.

## Public package documentation

Follow [Meta ADR-0024](https://github.com/anarchitects/anarchitecture-meta/blob/main/adr/0024-public-package-documentation.md)
and track each distribution in [#37](https://github.com/anarchitects/anarchitecture-governance/issues/37).
Update the package README with consumer-visible changes. Show a registry install,
prerequisites, a complete example and its expected result. Identify previews
explicitly. Keep checkout and release rehearsal steps in engineering guides.

Before release, inspect the README, links, license and notices in the final
package. Run the example in a fresh consumer, substituting candidate bytes
only in the verification environment. Record the version, command, result and
limitations in the release review. After publication, check the rendered page
and repeat the install from the registry. Apply these checks independently to
each distribution at its next planned release.

## Release boundary

Automatic releases stay disabled. For portable Core and the JavaScript CLI,
follow the [npm release procedure](docs/release-readiness.md#publish-to-npm).
Use the [shared crates.io workflow](docs/release-readiness.md#publish-to-cratesio)
for Rust Core, Runtime, the dbt adapter and [Bitol's first release](docs/release-readiness.md#first-bitol-release).
The [manual host workflow](docs/host-releases.md)
continues to handle agov and Python until they migrate. Each run selects one
package. Workflows never create tags. Keep independent versions, existing
public identities and reachable tags.
Verify the historical changes and a no-op against the current admitted baseline
before enabling release selection. Nx Conventional Commits drive versions
and changelogs. On 0.x, fixes and features bump patch and breaking changes bump minor.
Only the owner can authorize stabilization.

For the independent package profile, preserve existing approvals. Bind checks,
documentation, license and provenance evidence to exact source and artifact digests.
Record Johan's authorization for the candidate, versions, tags and channels before
any mutation. Use isolated trusted publishing, Nx Release for npm and Cargo for
crate packaging. Verify installed artifacts and public documentation afterward.
Retain the record and receipt for the support and recovery period. Stop on
conflicting history or partial publication and obtain a bounded recovery decision.
Never overwrite a version, move a tag or infer authorization from a successful build.
