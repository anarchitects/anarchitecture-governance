"""Shared public metadata reads and isolated package acquisition."""

import os
import re
import urllib.request
from pathlib import Path

from baseline import RUST, package, read, release_ref, require, run, sha

NODE_INDEX = "https://nodejs.org/dist/index.json"


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def fetch(url):
    with urllib.request.build_opener(NoRedirect).open(url, timeout=12) as response:
        body = response.read(2_000_001)
    require(0 < len(body) <= 2_000_000, "Unexpected metadata size")
    return body.decode("utf-8")


def version(value):
    require(
        isinstance(value, str) and re.fullmatch(r"[0-9]{1,6}(\.[0-9]{1,6}){2}", value),
        "Expected stable version",
    )
    return tuple(map(int, value.split(".")))


def isolated_env(work):
    env = {
        k: v
        for k, v in os.environ.items()
        if k in ("PATH", "SystemRoot", "TMPDIR", "TMP", "TEMP", "LANG", "LC_ALL", "RUSTUP_HOME")
    }
    env.update(
        HOME=str(work),
        CARGO_HOME=str(work / "cargo"),
        UV_NO_CACHE="1",
        npm_config_cache=str(work / "npm"),
        PYTHONNOUSERSITE="1",
    )
    env["RUSTUP_TOOLCHAIN"] = RUST
    env["RUSTUP_HOME"] = os.environ.get("RUSTUP_HOME", str(Path.home() / ".rustup"))
    return env


def npm_install(row, work):
    env = isolated_env(work)
    (work / "package.json").write_text('{"private":true}')
    packages = [package(f) for f in ("core", "cli-js")]
    row["npm"] = run(row, work, "npm", "--version", env=env)
    run(
        row,
        work,
        "npm",
        "install",
        "--no-audit",
        "--no-fund",
        "--ignore-scripts",
        "--registry=https://registry.npmjs.org",
        "--save-exact",
        *(p["name"] + "@" + p["version"] for p in packages),
        env=env,
    )
    lock = read(work / "package-lock.json")["packages"]
    for p in packages:
        entry = lock["node_modules/" + p["name"]]
        require(
            entry["version"] == p["version"]
            and entry["resolved"].startswith("https://registry.npmjs.org/")
            and entry["integrity"].startswith("sha512-")
            and not entry.get("link"),
            "Expected exact registry tarball",
        )
    row["artifacts"] = {name: [entry["version"], entry["integrity"]] for name, entry in lock.items() if name}
    row["lock"] = sha(work / "package-lock.json")
    row["releases"] = [release_ref(p["name"].split("/")[1], p["version"]) for p in packages]
