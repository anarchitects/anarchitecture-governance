<!-- nx configuration start-->
<!-- Leave the start & end comments to automatically receive updates. -->

# General Guidelines for working with Nx

- For navigating/exploring the workspace, invoke the `nx-workspace` skill first - it has patterns for querying projects, targets, and dependencies
- When running tasks (for example build, lint, test, e2e, etc.), always prefer running the task through `nx` (i.e. `nx run`, `nx run-many`, `nx affected`) instead of using the underlying tooling directly
- Prefix nx commands with the workspace's package manager (e.g., `pnpm nx build`, `npm exec nx test`) - avoids using globally installed CLI
- You have access to the Nx MCP server and its tools, use them to help the user
- For Nx plugin best practices, check `node_modules/@nx/<plugin>/PLUGIN.md`. Not all plugins have this file - proceed without it if unavailable.
- NEVER guess CLI flags - always check nx_docs or `--help` first when unsure

## Scaffolding & Generators

- For scaffolding tasks (creating apps, libs, project structure, setup), ALWAYS invoke the `nx-generate` skill FIRST before exploring or calling MCP tools

## When to use nx_docs

- USE for: advanced config options, unfamiliar flags, migration guides, plugin configuration, edge cases
- DON'T USE for: basic generator syntax (`nx g @nx/react:app`), standard commands, things you already know
- The `nx-generate` skill handles generator discovery internally - don't call nx_docs just to look up generator syntax

<!-- nx configuration end-->

## Governance Foundation

Use compatible Nx plugins for project discovery and tasks. Check the
released plugin against the workspace and its actual build inputs. If a
capability is missing, reuse an existing investigation or open one in
`anarchitects/anarchitecture-plugins` with the reproducible gap. Keep any
necessary explicit targets scoped to that gap.

Use the existing issue or decision to identify the authorized operation,
outcome and evidence sufficient for acceptance. Reuse valid results and
check changed inputs. Routine sequencing, diagnosis, correction and verification
remain delegated. Preserve required fresh checks and reserved owner decisions.
Escalate only unresolved blockers, reserved decisions or material changes that
require new authority. Continue independently authorized work. Once the criteria
are met, present the result for acceptance. Keep optional improvements and
later operations separate unless a binding requirement or concrete material
risk makes them necessary now.

Before changing code, tests, templates or migrations, follow
[Meta ADR-0027](https://github.com/anarchitects/anarchitecture-meta/blob/main/adr/0027-ai-skill-discovery-composition-distribution.md)
and the [delegated execution rules](https://github.com/anarchitects/anarchitecture-meta/blob/main/docs/sdlc.md#proportionate-governance-and-delegated-autonomy).
Use the central `anarchitects-architecture-preflight` skill or the authorized
complete-review procedure. Enumerate and fully read all Meta and affected
repository ADRs across every location and status, then relevant policies,
guides and contracts. Record revisions, scope, applicability, conflicts,
prerequisites and readiness. Recheck changes. Stop dependent work on missing
mandatory evidence or a binding conflict. Selective review is inactive.

Follow [contribution and release controls](CONTRIBUTING.md). Use Yarn, Nx Oxlint,
Oxfmt and the pinned Rust tools. Use exact graph names for commit scopes.
Preserve Core paths, behavior, fallbacks and version history. Keep qualification
local with `NX_NO_CLOUD=true`. No hosted spend, source disclosure, publication
or change of canonical source follows from local verification.

Use the [cutover decision boundaries](docs/core-cutover.md#decision-boundaries)
for Core work. Readiness is accepted. Handoff and production publication have
separate criteria and authority.
