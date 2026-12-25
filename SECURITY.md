# Security

Report vulnerabilities privately to [Johan](mailto:johan@anarchitects.dev).
Include the commit or published package version, platform, impact and a minimal
reproduction with secrets and private data removed. Coordinate sensitive material
and disclosure with the maintainer. Handle fixes for released Core versions
privately in Governance Foundation.

GitHub's organization controls cover dependency alerts and Dependabot security
updates. Renovate handles routine dependency and lockfile updates. Maintainers
review both streams and reconcile overlaps manually. No automerge is configured.
Local configuration alone cannot verify hosted protection or bot activation.

Keep credentials out of source, logs, caches and test archives. Pull requests
use a read-only checkout without persisted Git credentials or Nx Cloud access.
Builds and dependency installation must have no publication credentials. Changes
to hosting, registry trust and release authorization require separate owner decisions.
