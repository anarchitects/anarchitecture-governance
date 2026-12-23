"""Use Community's host implementation and its own version-pinned runtime manifest."""

import json
from pathlib import Path
import sys
import tomllib

host = Path(sys.argv[1]).resolve()
sys.path[:0] = [str(host / "src"), str(Path("host").resolve())]
from anarchitecture_dbt_governance.compatibility import load_runtime_manifest
from anarchitecture_dbt_governance.dbt_project import resolve_dbt_path_hints
from anarchitecture_dbt_governance.runtime_invocation import (
    ResolvedRuntimeExecutable, invoke_runtime_handoff,
)

version = tomllib.loads((host / "pyproject.toml").read_text())["project"]["version"]
pin = load_runtime_manifest()
project = resolve_dbt_path_hints(project_dir="dbt")
if not project.supported or pin.contract_version != "1.0.0":
    raise ValueError((project.diagnostics, pin))
runtime = ResolvedRuntimeExecutable(
    pin.runtime_package, pin.runtime_version, pin.contract_version,
    Path("node_modules/.bin/dbt-governance-runtime").resolve(),
)
result = invoke_runtime_handoff(project.context, runtime, host_version=version, request_id="parity")
if not result.supported or not result.runtime_result["ok"]:
    raise ValueError((result.diagnostics, result.stderr))
print(json.dumps({"host": version, "output": result.runtime_result}))
