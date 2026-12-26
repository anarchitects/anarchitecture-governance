# Release agov or the Python dbt host

Use [Publish a Governance host](../.github/workflows/publish-host.yml) on
protected `main`. Each dispatch selects one host. The two releases can run
in parallel. Both test with the published dbt adapter 0.0.1. The Python
wheel embeds the Rust runtime and runs independently of the CLI.

## Trusted publishers

After the workflow is reviewed and merged, the registry owner can authorize
a GitHub Actions publisher on each existing package. Enter owner
`anarchitects`, repository `anarchitecture-governance` and workflow filename
`publish-host.yml`. Require the exact environment below.

| Input    | Existing package                                                                         | Environment     | Signed tag                   |
| -------- | ---------------------------------------------------------------------------------------- | --------------- | ---------------------------- |
| `agov`   | [anarchitects-governance-cli](https://crates.io/crates/anarchitects-governance-cli)      | `cargo-release` | `governance-cli-rust@0.0.2`  |
| `python` | [anarchitecture-dbt-governance](https://pypi.org/project/anarchitecture-dbt-governance/) | `pypi-release`  | `governance-host-dbt@0.0.11` |

Follow [crates.io](https://crates.io/docs/trusted-publishing) and
[PyPI](https://docs.pypi.org/trusted-publishers/adding-a-publisher/) for enrollment.
Both environments require Johan's review and allow only `main`. Only the
upload job requests OIDC. Keep registry tokens out of the workflow.

Before enabling the Python publisher, coordinate the authorized transfer
with Community. Check active release selections, publisher bindings and
other upload credentials. Stop Community publication for this package and
confirm a single active publisher. Preserve the existing package, consumers,
history and rollback. Community shipped 0.0.10 and prepared 0.0.11 in source.
Stop if the registry or tag history has changed.

## Run one release

1. Confirm the independent Nx version and changelog in the reviewed change.
   Check the merged SHA and successful CI and compatibility runs.
   Dispatch with `publish` off for a rehearsal. For a release, select
   `publish` on the initial dispatch. The upload waits for environment review.
2. Review that run's summary and archives. Check the packed README, links,
   license and notices, and run the [CLI](../packages/governance/cli/README.md)
   or [Python](../packages/governance/host-dbt/README.md) examples from a
   fresh installation. The CLI produces one crate. Python produces an sdist
   and six CPython stable ABI wheels. Download the files within seven days.
3. Obtain Johan's authorization for the exact tag, commit, file hashes and
   upload. Include the run URL, registry, approval and the summary's exact
   `Distribution SHA-256 <digest>` line in the signed annotated tag message.
   The digest covers the sorted output of `LC_ALL=C sha256sum -- *` in the
   distribution directory. Use an authorized creation exception for that
   tag only. Restore the freeze immediately and verify the tag and protections.
   Keep update and deletion protection active throughout.
4. Approve only that run's environment after verifying the publisher and
   signed tag. The job checks the reviewed files, current main SHA, tag
   signature and version availability. Cargo reproduces the crate without
   running build scripts. PyPI receives the reviewed files directly.
5. Check the registry receipt, rendered README and a fresh registry install.
   Repeat the examples and record results and limitations in
   [#58](https://github.com/anarchitects/anarchitecture-governance/issues/58)
   and [#37](https://github.com/anarchitects/anarchitecture-governance/issues/37).
   Retain the signed record, file hashes and receipt for support and recovery.

If the run fails after signing or a registry receives only some files, stop
and reconcile the exact files before requesting a recovery decision. Never
move a tag, overwrite a version or blindly repeat the upload. Keep existing
[consumer paths and rollback](dbt-migration.md) available.
