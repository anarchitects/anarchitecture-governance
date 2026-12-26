# dbt adapter fixtures

These local examples come from the [Community adapter fixtures](https://github.com/anarchitects/anarchitecture-community/tree/1e2e29ba7e5283fff1a0ceb30391b436e1075d93/packages/governance/adapter-dbt/tests/fixtures/artifacts).
Each manifest is stored next to its project file to exercise explicit artifact
paths. Tests create the default `target/manifest.json` layout and invalid
inputs in temporary directories. No warehouse, dbt installation or Node host
is required.

The adapter produces the Core workspace input and dbt expansion version
`1`. Its tests check discovery, source metadata, lineage and diagnostics.
Evaluation and CLI routing are separate steps.

The extension tests pass these inputs through the public Core workspace and
assessment functions. The expected identifiers, severities and health results
come from the [Community baseline](https://github.com/anarchitects/anarchitecture-governance/issues/34)
with the default profile from `@anarchitects/governance-runtime-dbt` 0.1.8.
Run both suites with `NX_NO_CLOUD=true yarn nx run governance-dbt-rust:test`.
