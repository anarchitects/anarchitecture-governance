"""Collect notices from checksum-verified Cargo inputs to the npm bindings."""

import hashlib
import json
from pathlib import Path
import subprocess
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
NAPI = Path(__file__).with_name("napi-rs.LICENSE")


NAPI_LICENSE_VERSIONS = {
    "napi": "3.17.0", "napi-build": "2.7.0", "napi-derive": "3.8.0",
    "napi-derive-backend": "9.0.0", "napi-sys": "3.4.1",
}


def cargo(*args):
    return subprocess.check_output(["cargo", *args, "--frozen"], cwd=ROOT, text=True)


def notices():
    # Include build dependencies conservatively. Avoid unrelated target platforms.
    tree = cargo("tree", "--prefix", "none", "--target", "aarch64-apple-darwin",
                 "--target", "wasm32-unknown-unknown",
                 "-p", "anarchitects-governance-core-napi", "-e", "normal,build")
    names = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    packages = json.loads(cargo("metadata", "--format-version", "1"))["packages"]
    locks = {(p["name"], p["version"]): p["checksum"]
             for p in tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]
             if "checksum" in p}
    groups = {}
    for package in packages:
        name, version = package["name"], package["version"]
        if (name, "v" + version) not in names:
            continue
        names.remove((name, "v" + version))
        if package["source"] is None:
            if name not in ("anarchitects-governance-core", "anarchitects-governance-core-napi"):
                raise ValueError(f"Unreviewed local input {name}")
            continue
        directory = Path(package["manifest_path"]).parent
        cache = directory.parents[2] / "cache" / directory.parent.name
        archive = cache / f"{name}-{version}.crate"
        if hashlib.sha256(archive.read_bytes()).hexdigest() != locks[name, version]:
            raise ValueError(f"Cargo checksum mismatch for {name}")
        with tarfile.open(archive) as files:
            parts = []
            for item in sorted(files, key=lambda member: member.name):
                path = Path(item.name)
                if (item.isfile() and len(path.parts) == 2 and
                        path.name.lower().startswith(("license", "copying", "copyright", "notice", "unlicense"))):
                    parts.append(files.extractfile(item).read().decode().strip())
        # These crates omit the repository's MIT notices from their archives.
        if (not parts and NAPI_LICENSE_VERSIONS.get(name) == version
                and package["license"] == "MIT"
                and package["repository"] == "https://github.com/napi-rs/napi-rs"):
            if hashlib.sha256(NAPI.read_bytes()).hexdigest() != "3f1ce66533302df3a32edbfdfc0b78f0dd34659e4c1f5817162e5ea3c2297215":
                raise ValueError("Check upstream napi-rs licensing")
            parts.append(NAPI.read_text().strip())
        if not parts or not package["license"]:
            raise ValueError(f"Review missing license for {name}")
        groups.setdefault("\n\n".join(parts), []).append(f"{name} {version} ({package['license']})")
    if names:
        raise ValueError(f"Missing package metadata for {names}")
    print("Third-party notices for the Node-API and WebAssembly bindings and their build inputs")
    for body, packages in sorted(groups.items(), key=lambda entry: sorted(entry[1])):
        print("\n" + "\n".join(sorted(packages)) + "\n\n" + body)


if __name__ == "__main__":
    notices()
