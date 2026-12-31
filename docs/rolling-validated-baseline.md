# Rolling Validated Baseline

[Governance #117](https://github.com/anarchitects/anarchitecture-governance/issues/117) applies
[Meta #72](https://github.com/anarchitects/anarchitecture-meta/issues/72) to this repository.
The maintainer reviews each result against the relevant support claim.
[Meta #79](https://github.com/anarchitects/anarchitecture-meta/issues/79) remains a proposal.

## Choose a check

Start with the [workspace setup](../README.md#verify-the-workspace) and Python 3.11+.
The selector and its tests use the standard library. Run from the repository root.
A plan lists proposed checks as `not-run`. Repeated signals select each proof once.

```sh
export NX_NO_CLOUD=true
rvb=tools/parity/rvb/rvb.py
python3 "$rvb" plan --event protocol --changed packages/governance/host-dbt/uv.lock
python3 "$rvb" plan --event security --scope npm
python3 "$rvb" plan --event release --scope cargo
yarn nx run workspace-checks:test-rvb
```

The first command selects `native` and `wheel`. The second selects `node`.
Run one named proof locally or use [Rolling compatibility](../.github/workflows/rvb.yml)
on main with the appropriate execution authority. The workflow offers one job on
Ubuntu 24.04 x64. Its `hosts` choice stages once, then runs both host checks.
Supply only trusted local tool installations and bundles. Never execute commands
or install versions taken directly from an upstream notification.

### Reuse published bytes

Use a fresh output directory and set the variables below to available executable paths.
Omit optional candidate arguments to test only the current consumer.

```sh
out=$(mktemp -d)
python3 "$rvb" node --node "$NODE22" --node "$NODE26" --dogfood --output "$out/node.json"
python3 "$rvb" crates --output "$out/crates.json"
python3 "$rvb" stage --bundle "$out/hosts" --output "$out/build.json"
python3 "$rvb" native --bundle "$out/hosts" --output "$out/native.json"
python3 "$rvb" wheel --bundle "$out/hosts" --python "$PY39" --python "$PY315" --output "$out/wheel.json"
```

- **npm** installs the exact Core and CLI once outside the checkout with lifecycle
  scripts disabled. The lock records npm integrity and resolved transitive versions.
  Each fresh process observes the loaded addon or WASM instance, replays the
  [architecture assertions](../packages/governance/core/tests/conformance/architecture.mjs)
  including invalid input, then checks the CLI API. The alternative runtimes
  exercise the same install, including a forced `--no-addons` pass.
- **Rust** ships source crates. `crates` checks the index, yank state, downloads
  and checksums, then compiles the packaged Core and Runtime examples in clean
  registry consumers. `stage` installs the locked CLI and dbt adapter once per
  target. Carry their binary directories, crates and `bundle.json` together to
  a compatible environment. Keep the Cargo cache out of transfers. `native`
  verifies the hashes, then exercises the [release checks](../tools/release/check-host.py)
  with an empty executable search path. A rebuild starts a new comparison.
- **Python** uses uv and a separate environment per interpreter. One published
  wheel per target is checked against PyPI and reused. Only binary dependencies
  are eligible. Python uses the adapter directly. The CLI executable is unnecessary.
  Both hosts exercise the actual process protocol, valid artifacts, a policy
  violation and missing input. The Python doctor also checks its native binding.

### Compare one changed toolchain

```sh
cargo fetch --locked
python3 "$rvb" compiler --candidate-bin "$RUST_CANDIDATE_BIN" --output "$out/compiler.json"
curl -fsS https://registry.npmjs.org/@anarchitects/nx-rust/-/nx-rust-0.0.4.tgz -o "$out/control.tgz"
python3 "$rvb" blocker --control-archive "$out/control.tgz" --node "$NODE26" --output "$out/blocker.json"
```

`compiler` runs the same frozen Core, CLI and dbt tests with the pinned Rust/Cargo
pair and an explicitly supplied pair in a second bin directory. It compares test
names and counts. Each side uses a fresh target directory with incremental builds
and wrappers disabled. No candidate becomes the default.

[Plugins #791](https://github.com/anarchitects/anarchitecture-plugins/issues/791)
originally reproduced on pinned Node and Node 26 with nx-rust 0.0.4. Keep that
failure as the control. Use Python with `tarfile` data filters (3.11.4+), a
populated Yarn cache and a Git index matching the workspace graph inputs.
`blocker` runs on pinned Node and repeats the pair for each optional `--node`.

Each side gets a fresh copy of the index and an immutable offline install.
Only the control substitutes the SHA-256-verified 0.0.4 archive. Both versions
must have matching dependencies and peers. The paired probe invokes the published plugin directly. It omits
`isolateDiscovery`, `stageBuilds` and native `localCache` on both sides because
0.0.4 predates them. Each side discovers WASM alone, then requests both bindings
on the same member. The historical row must fail with `use separate members for wasm and nodeApi.`
The candidate must expose `node-prepare` and `wasm-prepare`. The command succeeds
only when every pair resolves on matching runtime, Nx and graph inputs.

On 29 December 2026, both Node 24.24.0 and 26.15.1 reproduced the 0.0.4
failure and passed with 0.0.5 on macOS ARM64 and Nx 24.2.1. A separate 0.0.6
comparison reproduced the same historical failure and passed on both Node
versions. This covers graph discovery. See [Core parity](core-parity.md#nx-rust-007-integration)
for the full workspace configuration, restoration and installed behavior.

## Interpret the matrix

The **operational baseline** comes from `.node-version`, `rust-toolchain.toml`,
Cargo workspace manifests and lock, `package.json`, Yarn configuration and lock,
`nx.json`, and the host's pyproject and uv lock. Use immutable Yarn and locked
Cargo/uv resolution. Release-specific pins, including the WASM producer and host
packaging tools, remain in their manifest and release workflows. The CI image,
system SDK, Python patch and uv executable can move. Read their observed versions
alongside the pins. Existing PR checks retain Nx affected selection and the
[six-host source matrix](../.github/workflows/compatibility.yml).

The **consumer baseline** is scoped by distribution. A documented target needs
an actual passing result on the tuple in question. **Candidates** are experiments
with other toolchains, OS images or consumer runtimes. They carry no support change.

| Path                  | Target and limits                                                                                                                           | Evidence                                                                                                                            |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| Rust Core and Runtime | Cargo workspace Rust floor, edition and native linker. No blanket OS claim for libraries.                                                   | Registry examples separately from the compiler pair                                                                                 |
| Native agov           | Linux glibc, macOS and Windows, x64 and ARM64. Existing CI uses Ubuntu 24.04, macOS 15, Windows 2025 x64 and Windows 11 ARM64.              | Source CI plus specific staged binary digests                                                                                       |
| dbt adapter           | Independent executable, `agov.integration/1`, dbt manifest fixtures. Current manifest pins and historical release pairings remain distinct. | Both installed hosts, scores 62/45, exit codes and missing manifest                                                                 |
| npm Core and CLI      | Published addon on macOS ARM64, Node 24.24.0, Node-API 10+, synchronous ESM and addons enabled. WASM otherwise with WebAssembly available.  | Exact pinned example, then Node 22/26 LTS experiments. Source CI's test-only addons do not imply published binaries.                |
| Python dbt            | CPython 3.9 through 3.x, cp39-abi3. Published wheels target glibc 2.28+, macOS 10.12 x64 or 11 ARM64, Windows x64/ARM64. No musl wheel.     | Test floor and recent interpreter independently. Keep [sdist and wheel production](../.github/workflows/publish-host.yml) separate. |
| Nx/Cargo development  | Pinned Node, Yarn, Nx, nx-rust and Rust. GitHub CI records the resolved `ubuntu-latest` image and tools.                                    | Workspace checks, fresh graph regression and frozen Cargo suites                                                                    |

## Operating cycle and evidence

- **Daily** [RVB upstream watch](../.github/workflows/rvb-watch.yml) runs on
  main at 05:17 UTC. Run it on demand in Actions or locally with
  `python3 "$rvb" plan --event daily --watch`. It compares npm's nx-rust
  release, Node's pinned and newest LTS lines and Rust stable with the
  workspace pins. Open the Actions summary for suggested checks. The JSON
  includes stable observation IDs so repeated differences can be recognized.
  A difference means a version differs from a pin, even if seen yesterday.
  An unavailable, malformed or older feed fails the watch as `inconclusive`
  and preserves the other observations. All suggested checks stay `not-run`.
  The watch job only reads metadata. A separate job can run the
  [Node pilot](#node-consumer-pilot) on eligible scheduled observations.
- **On an event** check advisories promptly with Dependabot. Use `--event` for
  image, OS, SDK, libc, linker, ABI, runtime, EOL, security, registry, yank,
  protocol, schema or skew changes. Use `--scope` to narrow a known exposure.
  Unknown impact broadens the plan. No plan dispatches itself.
- **Weekly** use the [Renovate queue](../renovate.json) and `plan --event weekly`.
  Pass changed paths via repeated `--changed` alongside Nx affected results.
  Review peers, transitive locks, package managers, pre-1.0 and breaking changes.
  On 29 December 2026 GitHub reported alerts enabled, automatic security updates
  enabled and unpaused, and zero open alerts. A hosted Renovate dashboard wasn't
  found. The checked-in managers cover npm, Cargo and Actions. Review Python and
  uv updates explicitly until hosted coverage is verified.
- **Monthly** use `plan --event monthly` to review LTS dates, retirement,
  upstream fixes and Native First opportunities. Keep legacy npm previews and
  [Community comparisons](core-parity.md) historical. Retire a row explicitly.
  Add new bindings only with their own distribution, minimum and executable proof.
- **Release** select the affected scope, verify candidate bytes in existing
  [release workflows](release-readiness.md) and rerun the registry consumer
  after publication. An unavailable version never falls back to local source.

The [selector](../tools/parity/rvb/planning.py) and [JSON writer](../tools/parity/rvb/baseline.py) connect technology
versions and digests, implementation revision and locks, and dated test identity
and observations. Link results and original CI runs to [Meta #37](https://github.com/anarchitects/anarchitecture-meta/issues/37)
and [Governance #37](https://github.com/anarchitects/anarchitecture-governance/issues/37).
`passed` applies only to the observed tuple. `failed` records a failed assertion,
`inconclusive` an unavailable input or incomplete comparison, `unsupported` an
excluded tuple and `not-run` an unexecuted check. A missing runner produces no
receipt. Preserve earlier records, compare source, test, artifact, dependency and
environment identities before reuse and rerun affected checks after changes.
A dirty checkout identifies local development evidence only.

Optional `--dogfood` projects the fresh npm proof onto the synthetic reviewed
mapping and required-evidence expectation. Published Core reconciles the actual
claim. Synthetic failures exercise drift and advisory remediation. Missing and
stale observations must remain unverified. No other proof depends on Core being installed.

## Node consumer pilot

The [daily workflow](../.github/workflows/rvb-watch.yml) can compare published
npm packages on Linux x64 when the latest Node LTS changes. The first eligible
release counts as a new observation. Manual watch runs only report metadata.
The [general proof workflow](../.github/workflows/rvb.yml) stays manual.

- **Trigger and budget.** From 30 December 2026 through 26 January 2027 UTC,
  only the first scheduled attempt on Governance main is eligible. The watch
  reads Actions job history to skip versions already tried, older releases and
  skipped days. At most five distinct pairs run for up to five minutes each.
  An incomplete history or unsuccessful pilot stops further selection.
- **Inputs.** Compare Node 24.24.0 with the newest Node 26 LTS from 26.15.1.
  Wait one full day after the end of the release date. Check Linux x64
  archives against Node's official SHA-256 list and the reviewed license
  texts. The initial pair also has fixed archive digests. A change to the
  reviewed Node Security Working Group advisory index requires reassessment.
- **Packages.** Verify npm publication age of at least 24 hours, licenses,
  deprecation, integrity and the public npm advisory response. Install once
  with lifecycle scripts disabled. The exact reviewed closure is Core 0.4.7,
  CLI 0.6.6 and yaml 2.9.1. Reject other versions or integrity values.
- **Isolation.** The standard Ubuntu 24.04 x64 runner acquires public inputs
  from Node.js, npm, GitHub and Docker Hub. The GitHub history token is only
  provided to the watch selector. Each runtime gets a fresh non-root, offline,
  read-only Ubuntu container pinned by digest. It sees the same installation,
  synthetic fixtures and existing architecture assertions. The default and
  forced WASM paths and CLI version must pass. A failed control prevents
  candidate execution. This measures Linux WASM compatibility only.
- **Review.** GitHub Actions executes. Johan reviews and can take over
  manually. Read `rvb-node-1/node.json` in the same run as the watch. Keep
  accepted evidence with the original run before the seven-day artifact
  expires. A pass never adopts a runtime or changes public support.

### Activation and stop

Under [Meta #72](https://github.com/anarchitects/anarchitecture-meta/issues/72),
the owner authorizes a particular scope. Compute its SHA-256 on the reviewed
checkout with `python3 tools/parity/rvb/pilot.py scope`. The repository variable
`RVB_NODE_PILOT` must match that digest. The [pilot](../tools/parity/rvb/pilot.py)
binds its controller, acquisition and evidence helpers, watch workflow,
Node pin, executable assertions, fixture and the published package names and
versions. The controller pins the full npm closure and its integrity hashes.
Changes to Nx targets, manual checks or their unit tests leave authorization
intact. The broader evidence digest still records changes to the proof suite.
The job rechecks the approved inputs and expiry before each runtime.

Read **Node pilot** in the watch summary. **Inactive** explains a missing
or mismatched setting, an ineligible event, expiry or exhausted budget.
**Skipped** means there was no new eligible version or it was too recent.
**Selected** identifies the pair. Check the separate job and its JSON for
the outcome. A green metadata watch alone establishes no compatibility.

To revoke, remove the variable **and cancel queued and active watch runs**.
GitHub can retain variable values for runs already queued. Stop on security,
integrity, authorization, cost or isolation changes. Review failed runs before
resuming. There is no automatic retry or renewal.

The daily watch has a two-minute timeout, at most 62 scheduled minutes per
31-day month. The pilot adds at most 25 runner-minutes across its entire window.
Manual runs are separate. The paid spending limit is $0. Use only
[standard public runners](https://docs.github.com/en/billing/concepts/product-billing/github-actions)
and existing storage. Keep JSON artifacts for seven days. Stop if billing or
runner availability changes.
