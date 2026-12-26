# dbt adapter fixtures

These local examples come from the [Community adapter fixtures](https://github.com/anarchitects/anarchitecture-community/tree/1e2e29ba7e5283fff1a0ceb30391b436e1075d93/packages/governance/adapter-dbt/tests/fixtures/artifacts).
Each manifest is stored next to its project file to exercise explicit artifact
paths. Tests create the default `target/manifest.json` layout and invalid
inputs in temporary directories. No warehouse, dbt installation or Node host
is required.

The adapter produces the Core workspace input and dbt expansion version
`1`. Its tests check discovery, source metadata, lineage and diagnostics.
Evaluation and CLI routing are separate steps.
