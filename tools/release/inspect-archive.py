"""Inspect signed archive bytes in memory. Never unpack or execute a candidate."""
import json
from pathlib import PurePosixPath
import sys
import tarfile
import tomllib


def require(condition, message):
    if not condition:
        raise ValueError(message)


def inspect(line, name, version, commit, repository, source):
    npm = line == "npm"
    prefix = "package" if npm else f"{name}-{version}"
    metadata = {"package.json"} if npm else {"Cargo.toml", "Cargo.toml.orig", ".cargo_vcs_info.json"}
    required = metadata | {"LICENSE", "NOTICE", "README.md"}
    addon = "bindings/napi/dist/native/governance-core.node"
    cli = name == "@anarchitects/governance-cli"
    if npm:
        required.update({"dist/index.js", "dist/index.d.ts"})
        required.update({"dist/bin/agov.js"} if cli else {
            "host/index.mjs", "host/binding.mjs", "host/architecture.mjs", "dist/architecture.d.ts", addon,
            "host/anarchitects_governance_core_napi.js",
            "host/anarchitects_governance_core_napi_bg.wasm",
        })
    else:
        required.update({"Cargo.lock", "src/lib.rs", "CHANGELOG.md"})
    files, seen = {}, set()
    with tarfile.open(fileobj=sys.stdin.buffer, mode="r|gz") as archive:
        for member in archive:
            root, _, path = member.name.partition("/")
            require(root == prefix and member.isfile() and path and path not in seen
                    and "\\" not in path and not path.startswith("/")
                    and path == str(PurePosixPath(path)) and ".." not in path.split("/"),
                    "Unexpected or duplicate archive entry")
            seen.add(path)
            if path in required:
                require(member.size > 0, "Empty required file")
            if path in metadata:
                files[path] = archive.extractfile(member).read().decode("utf-8")
    require(required <= seen, "Missing package files or Cargo VCS evidence")
    if npm:
        package = json.loads(files["package.json"])
        original = json.loads(source)
        require(original.pop("private") is True and "private" not in package
                and "scripts" not in package and "publishConfig" not in package,
                "Unexpected npm staging")
        # Compare the portable packer's exact changes against the committed manifest.
        original.pop("nx")
        if cli:
            require(package["bin"] == {"agov": "dist/bin/agov.js"}, "Wrong CLI entry")
        else:
            require(name == "@anarchitects/governance-core", "Unexpected npm project")
            original["files"].extend(["host/*.mjs", addon, "NOTICE", "host/*.js", "host/*.wasm"])
            original["exports"]["./architecture"] = {
                "types": "./dist/architecture.d.ts", "node": "./host/architecture.mjs",
            }
            original["exports"]["."] = {
                "types": original["types"], "node": "./host/index.mjs",
                "default": original["main"],
            }
        require(original == package, "Unexpected npm manifest change")
        require(package.get("repository") == {
            "url": f"git+{repository}.git", "type": "git",
            "directory": "packages/governance/" + ("cli-js" if cli else "core")
        }, "Wrong npm repository")
    else:
        original = tomllib.loads(source)["package"]
        package = tomllib.loads(files["Cargo.toml"])["package"]
        # Cargo records a dirty revision if the checkout is edited for transport.
        # The registry restriction must already be part of the reviewed commit.
        require(original["publish"] == package["publish"] == ["crates-io"]
                and package["repository"] == repository, "Wrong Cargo destination")
        paths = {
            "anarchitects-governance-bitol": "packages/governance/bitol",
            "anarchitects-governance-core": "packages/governance/core/rust",
            "anarchitects-governance-dbt": "packages/governance/dbt",
        }
        require(json.loads(files[".cargo_vcs_info.json"]) == {
            "git": {"sha1": commit}, "path_in_vcs": paths[name]
        }, "Wrong or dirty Cargo revision")
        require(files["Cargo.toml.orig"] == source, "Unexpected Cargo staging")
    for manifest in (original, package):
        require((manifest["name"], manifest["version"]) == (name, version),
                "Manifest differs from selected package")
    require(package["license"] == "Apache-2.0", "Unexpected license")


if __name__ == "__main__":
    inspect(*sys.argv[1:])
