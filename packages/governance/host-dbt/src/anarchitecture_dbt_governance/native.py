"""Adapt the embedded Rust runtime to the Python host contract."""

from __future__ import annotations

import json
import os
import signal
import threading
from datetime import datetime, timezone
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import Any

import yaml

from .dbt_project import HostDiagnostic
from .runtime_invocation import RuntimeHandoffResult

PACKAGE = "anarchitects-governance-runtime"
PROTOCOL = "agov.integration/1"
CONTRACT = "1.0.0"


def legacy_selected() -> bool:
    return os.environ.get("DBT_GOVERNANCE_RUNTIME") == "node"


def executable() -> Path:
    """Only operator settings can select programs. Ignore relative PATH entries."""
    if os.environ.get("DBT_GOVERNANCE_RUNTIME", "native") != "native":
        raise ValueError("DBT_GOVERNANCE_RUNTIME must be native or node.")
    value = os.environ.get("AGOV_ADAPTER_DBT")
    if not value or not Path(value).is_absolute() or not Path(value).is_file():
        raise FileNotFoundError("Set AGOV_ADAPTER_DBT to an absolute executable path.")
    return Path(value)


def _merge(base: dict, inline: dict) -> dict:
    # Preserve the host's document-over-file precedence, including nested rules.
    for key, value in inline.items():
        if isinstance(value, dict) and isinstance(base.get(key), dict):
            _merge(base[key], value)
        else:
            base[key] = value
    return base


def _profile(profile: dict) -> dict:
    document = {}
    if "path" in profile:
        text = Path(profile["path"]).read_text(encoding="utf-8")
        document = (
            yaml.safe_load(text) if profile["format"] == "yaml" else json.loads(text)
        )
        if not isinstance(document, dict):
            raise ValueError("Expected a governance profile object.")
    return _merge(document, profile.get("document", {}))


def _failure(code: str, message: str, **details: Any) -> RuntimeHandoffResult:
    diagnostic = HostDiagnostic(
        code=f"governance.host_dbt.{code}", message=message, details=details
    )
    return RuntimeHandoffResult(supported=False, diagnostics=[diagnostic])


def _runtime_error(error: dict, identity: dict, runtime: dict) -> RuntimeHandoffResult:
    code, message = error["code"], error["message"]
    if not isinstance(code, str) or not isinstance(message, str):
        raise ValueError("Invalid runtime error.")
    if code == "invalid_adapter_response":
        return _failure("incompatible_runtime_metadata", message, error=error)
    result = _failure("runtime_returned_error", message, error=error)
    if code != "workspace_load_failed":
        return result
    details = error.get("details")
    diagnostics = details.get("diagnostics") if isinstance(details, dict) else None
    if not isinstance(diagnostics, list):
        return result
    return RuntimeHandoffResult(
        supported=False,
        diagnostics=result.diagnostics,
        runtime_result={
            "ok": False,
            "runtime": identity,
            "metadata": {"runtime": runtime},
            "capabilities": [],
            "diagnostics": diagnostics,
            "error": {
                "code": "governance.runtime.adapter_failed",
                "stage": "adapter",
                "message": message,
                "details": details,
            },
        },
    )


def _invalid_constant(value: str) -> None:
    raise ValueError(f"Invalid JSON number {value}")


def _decode(text: str, context: dict) -> RuntimeHandoffResult:
    try:
        data = json.loads(text, parse_constant=_invalid_constant)
        if not isinstance(data, dict) or type(data.get("ok")) is not bool:
            raise ValueError("Expected one native runtime result.")
        if data["ok"] and "error" in data:
            raise ValueError("Unexpected error in successful response.")
        identity = data.get("runtime")
        if (
            not isinstance(identity, dict)
            or identity.get("protocol") != PROTOCOL
            or identity.get("adapter") != "dbt"
            or identity.get("contractVersion") != CONTRACT
            or identity.get("packageName") != PACKAGE
            or not isinstance(identity.get("version"), str)
            or not identity["version"].strip()
        ):
            return _failure(
                "incompatible_runtime_metadata",
                f"Expected {PACKAGE} with the dbt integration on {PROTOCOL}.",
            )
        # Correlate checks and failed extractions with the originating host
        # invocation. Runtime identity always comes from the embedded binding.
        runtime = {
            **identity,
            "generatedAt": datetime.now(timezone.utc)
            .isoformat(timespec="milliseconds")
            .replace("+00:00", "Z"),
        }
        if context:
            runtime.update(
                requestId=context["requestId"],
                invocationId=context["requestId"],
                workingDirectory=context["workingDirectory"],
                metadata=context["metadata"],
            )
        if not data["ok"]:
            return _runtime_error(data["error"], identity, runtime)
        assessment = data["assessment"]
        workspace = assessment["workspace"]
        for group, keys in (
            (workspace, ("nodes", "relations")),
            (assessment, ("signals", "measurements", "violations", "recommendations")),
            (data, ("capabilities", "diagnostics", "extensionDiagnostics")),
        ):
            for key in keys:
                if not isinstance(group[key], list) or not all(
                    isinstance(row, dict) for row in group[key]
                ):
                    raise ValueError(f"Invalid {key} in runtime response.")
        if (
            not isinstance(assessment.get("metadata"), dict)
            or not isinstance(assessment["health"], dict)
            or type(assessment["health"].get("score")) not in (int, float)
            or not isinstance(assessment["profile"], str)
            or not isinstance(workspace.get("name"), str)
            or data["workspace"] != workspace
        ):
            raise ValueError("Invalid assessment summary.")
        for row in assessment["violations"]:
            if row.get("severity") not in ("error", "warning", "info"):
                raise ValueError("Invalid violation severity.")
    except (ValueError, TypeError, KeyError, AttributeError) as error:
        return _failure(
            "runtime_invalid_json_output", f"Invalid runtime result: {error}"
        )

    assessment["metadata"]["runtime"] = runtime
    result = {
        "ok": True,
        "runtime": identity,
        "metadata": {
            "runtime": runtime,
            "profile": {"name": assessment["profile"]},
            "adapter": workspace.get("metadata", {}),
        },
        "assessment": assessment,
        "workspace": workspace,
        "extensionRegistrationDiagnostics": [],
        **{key: assessment[key] for key in ("signals", "violations", "measurements")},
        **{
            key: data[key]
            for key in ("diagnostics", "extensionDiagnostics", "capabilities")
        },
    }
    return RuntimeHandoffResult(supported=True, diagnostics=[], runtime_result=result)


def invoke(payload: dict) -> RuntimeHandoffResult:
    """Use only the packaged binding and the operator's registered integration."""
    try:
        executable()
        from . import _native

        adapter = payload["adapter"]
        request = json.dumps(
            {
                "root": adapter["paths"]["projectDir"],
                "profile": _profile(payload["profile"]),
                "adapterOptions": {
                    "dbt": {**adapter["options"], "paths": adapter["paths"]}
                },
                "extensionOptions": {"dbt": payload["extension"]["options"]},
            },
            allow_nan=False,
        )
        # PyO3 polls Python signals while the worker is running. Give SIGTERM
        # the same cleanup path as Ctrl-C without replacing custom handlers.
        handle_term = (
            threading.current_thread() is threading.main_thread()
            and signal.getsignal(signal.SIGTERM) == signal.SIG_DFL
        )
        if handle_term:
            signal.signal(signal.SIGTERM, signal.default_int_handler)
        try:
            return _decode(_native.check(request), payload.get("runtime", {}))
        finally:
            if handle_term:
                signal.signal(signal.SIGTERM, signal.SIG_DFL)
    except (ImportError, OSError, ValueError, TypeError, yaml.YAMLError) as error:
        return _failure("runtime_process_failed", str(error))


def probe() -> RuntimeHandoffResult:
    """Exercise the actual contract without running dbt or touching user files."""
    with TemporaryDirectory(prefix="agov-probe-") as directory:
        root = Path(directory)
        (root / "dbt_project.yml").write_text("name: probe\n", encoding="utf-8")
        (root / "target").mkdir()
        manifest = {
            "metadata": {
                "dbt_schema_version": "https://schemas.getdbt.com/dbt/manifest/v12.json",
                "project_name": "probe",
            },
            "nodes": {},
        }
        (root / "target/manifest.json").write_text(
            json.dumps(manifest), encoding="utf-8"
        )
        return invoke(
            {
                "profile": {},
                "adapter": {"paths": {"projectDir": str(root)}, "options": {}},
                "extension": {"options": {}},
            }
        )
