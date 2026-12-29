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
python3 "$rvb" blocker --node "$NODE26" --output "$out/blocker.json"
```

`compiler` runs the same frozen Core, CLI and dbt tests with the pinned Rust/Cargo
pair and an explicitly supplied pair in a second bin directory. It compares test
names and counts. Each side uses a fresh target directory with incremental builds
and wrappers disabled. No candidate becomes the default.

[Plugins #791](https://github.com/anarchitects/anarchitecture-plugins/issues/791)
tracks combined Node-API and WASM inference on one Cargo member. `blocker` copies
the Git index into disposable directories using the immutable workspace install.
Each Node runtime must first discover the real WASM target. The unchanged
regression then registers both bindings and requests the same Nx graph.
The published nx-rust 0.0.4 rejects this with `use separate members for wasm and nodeApi.`
A reproduced failure deliberately exits nonzero. Keep the explicit native producer.
The candidate here is Node 26. No newer plugin was available at the initial check.
When one appears, review its integrity and dependency closure before extending the
candidate install in isolation. Keep the old control and both assertions.
A different error, missing control or timeout is inconclusive. A pass requires
technical review before any change to the workaround or upstream issue.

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
  The watch never installs packages, executes candidates or dispatches jobs.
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

The [selector and JSON writer](../tools/parity/rvb/baseline.py) connect technology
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

## Execution limits

The daily watch uses one read-only Ubuntu 24.04 job with a two-minute timeout
and seven-day JSON retention. At 31 scheduled runs this caps scheduled work
at 62 runner-minutes per month. Manual runs are additional. Only the three
[public feeds](../tools/parity/rvb/watch.py) are queried for release metadata.

**Candidate checks remain manual.** An initial estimate for one standard Linux job is
2–5 minutes for npm or graph checks and 5–15 minutes for compilation or hosts,
with a 20-minute job limit. A pilot capped at five jobs per month would use
at most 100 runner-minutes with seven-day JSON retention.
Expected incremental runner fees are $0 on [standard public runners](https://docs.github.com/en/billing/concepts/product-billing/github-actions).
Check artifact storage separately. Stop if runner availability or billing differs. Before automatic
execution the owner must authorize the expiring scope under RVB-05, including
proofs, versions, runner and isolation, acquisition/security and age checks,
credentials, egress, synthetic data, cost, retention, reporting, executor and
backup, review, stop and renewal conditions. No authority for upgrades, releases
or blocker closure follows from a result.
