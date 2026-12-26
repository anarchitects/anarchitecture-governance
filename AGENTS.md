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
