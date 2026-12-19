#!/usr/bin/env python3
"""inventory.py -- deterministic inventory of the Smart Foundation trees.

WHAT IT WRITES
    inventory.json in the repository root: the generated registry that
    scripts/foundation_gate.py reads. No count in it is written by hand;
    every number is computed from the filesystem on each run.

SCOPE
    Detailed artifact records cover the five known Smart Foundation trees
    that sit beside this repository: smart-protocol-official (the contract),
    smart-protocol-rs (the bindings), smart-lib-ng (the Linux backends),
    smart-cli-ng (the CLI) and this repository (smart-foundation, whose
    artifact is the conformance suite crate in conformance/).

    The registry views the gate holds laws against -- the summary counts,
    the contract tree list and the duplicate crate name registry -- are
    computed over the whole scan root (the parent directory of this
    repository) using exactly the walk definitions foundation_gate.py
    uses: same skipped directories, same schema directory names, same
    manifest parsing. That is what lets the gate recompute the same
    numbers from disk and compare.

LAWS THIS FILE SERVES
    L6 one truth, one name: smart-protocol-official/schema is recorded as
    the one canonical contract tree; every other contract tree found is
    recorded superseded with it as successor. A crate name declared more
    than once is recorded with its copies outside the five known trees
    marked frozen (successor: the known tree copy when one exists, else
    null). Recording a copy frozen deletes nothing and freezes no tree by
    itself; an actual freeze still needs a receipt (FROZEN.md). The
    record is what the L6 gate checks.
    L4 honesty: the summary block is recomputed from the walk, never
    typed. Conformance status is "unknown" for every artifact because no
    suite run is recorded yet; publish_ready follows the L7 rule
    mechanically (manifest allows publishing AND a test exists AND an
    install path is documented AND conformance is not unknown), so it is
    false today for every artifact.

DETERMINISM
    No wall-clock timestamp and no git HEAD are ever written, in either
    mode. A wall-clock stamp would differ between two runs a second
    apart, and a HEAD stamp would drift the moment this inventory is
    committed. scripts/check-foundation.sh requires byte-identical
    rewrites and a committed file that still matches a fresh generation
    after the commit, so the only honest stamp is none. Default mode
    therefore writes "generated_at": null with a note saying so, and
    --no-timestamp omits both keys. Output is sorted JSON with sorted
    lists throughout, so two runs over an unchanged tree are
    byte-identical.

PATHS IN THE COMMITTED ARTIFACT
    Every path written to inventory.json is relative to the scan root
    (for example "smart-protocol-rs/Cargo.toml"), and "scan_root" itself
    is "." -- the marker meaning this repository's parent directory,
    where the trees live. No absolute machine path is ever written: the
    committed artifact is public and must not name one person's machine.
    scripts/foundation_gate.py resolves these relative paths against
    the scan root before touching the disk, and both scripts mean the
    same thing by ".". A SMART_FOUNDATION_SCAN_ROOT override still
    controls where this generator walks locally; it is never written.

USAGE
    python3 scripts/inventory.py              regenerate inventory.json
    python3 scripts/inventory.py --check      report drift, write nothing
    python3 scripts/inventory.py --no-timestamp
                                              regenerate without the
                                              generated_at keys

    Read-only over every tree it scans. No network.
"""
import argparse
import json
import os
import re
import sys

try:
    import tomllib
except ModuleNotFoundError:  # python < 3.11
    tomllib = None

SCRIPT = os.path.abspath(__file__)
REPO = os.path.dirname(os.path.dirname(SCRIPT))
# Where the Foundation's trees live. Defaults to the repository's parent
# directory; a checkout that arranges the trees elsewhere (CI) points here.
SCAN_ROOT = os.environ.get("SMART_FOUNDATION_SCAN_ROOT") or os.path.dirname(REPO)
OUTPUT = os.path.join(REPO, "inventory.json")

# Same skip set and schema directory names as scripts/foundation_gate.py,
# so the summary counts computed here match the counts the gate recomputes
# from disk. Keep the two in step.
SKIP_DIRS = {".git", "target", ".opencode", "backups", "BACKUPS_NOT_TO_TOUCHED",
             "node_modules", ".venv", "__pycache__", ".kilo", "dist"}
SCHEMA_DIRS = {"schema", "schemas"}
KINDS = ("dependencies", "dev-dependencies", "build-dependencies")


def rel_to_scan_root(path):
    """Path relative to the scan root, for the committed artifact.

    The scan root itself is "."; anything under it is "tree/sub/path".
    Absolute paths are only ever used locally, to walk and to parse.
    """
    relative = os.path.relpath(os.path.abspath(path), os.path.abspath(SCAN_ROOT))
    return relative if relative != "." else "."


CANONICAL_TREE = os.path.join(SCAN_ROOT, "smart-protocol-official", "schema")
CANONICAL_TREE_REL = rel_to_scan_root(CANONICAL_TREE)

# The five known trees: (directory name under the scan root, role,
# artifact subdirectory or None for the tree root).
KNOWN_TREES = (
    ("smart-protocol-official", "contract", None),
    ("smart-protocol-rs", "contract bindings", None),
    ("smart-lib-ng", "implementation backend", None),
    ("smart-cli-ng", "client cli", None),
    ("smart-foundation", "conformance suite", "conformance"),
)

# A tree is PRESENT only when it holds its marker file. A directory that
# exists but is empty is not a tree: a failed checkout leaves exactly that
# behind, and on 19 Dec 2026 that empty directory was reported as "tree
# present" while the gate covered nothing. The marker is the file that proves
# the tree was really fetched.
TREE_MARKERS = {
    "smart-protocol-official": "schema/abi.capnp",
    "smart-protocol-rs": "Cargo.toml",
    "smart-lib-ng": "Cargo.toml",
    "smart-cli-ng": "Cargo.toml",
    "smart-foundation": "scripts/foundation_gate.py",
}


def tree_present(tree_name):
    """True when the tree holds its marker file (not merely a directory)."""
    marker = TREE_MARKERS.get(tree_name)
    if marker is None:
        return os.path.isdir(os.path.join(SCAN_ROOT, tree_name))
    return os.path.isfile(os.path.join(SCAN_ROOT, tree_name, marker))


def parse_manifest(path):
    """Return {name, publish, license, deps[]} for one Cargo.toml."""
    if tomllib is not None:
        with open(path, "rb") as handle:
            data = tomllib.load(handle)
        pkg = data.get("package") or {}
        deps = []
        for kind in KINDS:
            deps.extend((data.get(kind) or {}).keys())
        for target_data in (data.get("target") or {}).values():
            for kind in KINDS:
                deps.extend((target_data.get(kind) or {}).keys())
        return {"name": pkg.get("name"), "publish": pkg.get("publish", True),
                "license": pkg.get("license"), "deps": sorted(set(deps))}
    return _manifest_regex(path)


def _manifest_regex(path):
    """Fallback name/publish/license/deps parse without tomllib."""
    with open(path, encoding="utf-8", errors="replace") as handle:
        text = handle.read()
    pkg_section = re.split(r"(?m)^\[", text, maxsplit=1)[0]
    pkg_body = text.split("[package]", 1)[1].split("[", 1)[0] if "[package]" in text else pkg_section

    def field(key):
        match = re.search(r"(?m)^\s*%s\s*=\s*(.+?)\s*$" % re.escape(key), pkg_body)
        return match.group(1).strip().strip('"').strip("'") if match else None

    publish = field("publish")
    deps = []
    current = None
    for line in text.splitlines():
        match = re.match(r"^\s*\[+([^\]]+)\]+", line)
        if match:
            current = match.group(1).strip()
            continue
        if current and current.split(".")[-1] in KINDS:
            match = re.match(r"^\s*([A-Za-z0-9_.-]+)\s*=", line)
            if match:
                deps.append(match.group(1))
    return {"name": field("name"),
            "publish": False if publish == "false" else True,
            "license": field("license"), "deps": sorted(set(deps))}


def scan_root_tree(root):
    """One walk of the scan root: contract trees and Cargo manifests.

    Mirrors foundation_gate.scan_tree: skipped directories are pruned at
    every level and every list is sorted, so the result is stable.
    """
    trees, manifests = [], []
    known = {name for name, _, _ in KNOWN_TREES}
    for dirpath, dirnames, filenames in os.walk(root):
        if dirpath == root:
            # Only the known Smart Foundation trees are inventoried. The scan
            # root holds other, private trees that this public artifact must
            # never name.
            dirnames[:] = [d for d in sorted(dirnames) if d in known]
        else:
            dirnames[:] = sorted(name for name in dirnames if name not in SKIP_DIRS)
        if os.path.basename(dirpath) in SCHEMA_DIRS:
            schemas = sorted(name for name in filenames if name.endswith(".capnp"))
            if schemas:
                trees.append({"path": rel_to_scan_root(dirpath),
                              "schemas": len(schemas)})
        if "Cargo.toml" in filenames:
            manifests.append(rel_to_scan_root(os.path.join(dirpath, "Cargo.toml")))
    trees.sort(key=lambda tree: tree["path"])
    manifests.sort()
    return trees, manifests


def has_tests(path):
    """True when a tests/ tree holds Rust files or src/ carries #[test]."""
    for dirpath, dirnames, filenames in os.walk(path):
        dirnames[:] = sorted(name for name in dirnames if name not in SKIP_DIRS)
        if os.path.basename(dirpath) == "tests" and any(
                name.endswith(".rs") for name in filenames):
            return True
    src = os.path.join(path, "src")
    if os.path.isdir(src):
        for dirpath, dirnames, filenames in os.walk(src):
            dirnames[:] = sorted(name for name in dirnames if name not in SKIP_DIRS)
            for name in filenames:
                if name.endswith(".rs"):
                    with open(os.path.join(dirpath, name), encoding="utf-8",
                              errors="replace") as handle:
                        if "#[test]" in handle.read():
                            return True
    return False


def artifact_record(tree_name, role, subdir):
    tree_root = os.path.join(SCAN_ROOT, tree_name)
    path = os.path.join(tree_root, subdir) if subdir else tree_root
    manifest_path = os.path.join(path, "Cargo.toml")
    manifest = parse_manifest(manifest_path) if os.path.isfile(manifest_path) else None
    readme = os.path.join(path, "README.md")
    if not os.path.isfile(readme):
        readme = os.path.join(tree_root, "README.md")
    tests = has_tests(path) if os.path.isdir(path) else False
    install_path = readme if os.path.isfile(readme) else None
    conformance = "unknown"
    manifest_publish = manifest["publish"] if manifest else None
    publish_ready = bool(
        manifest_publish is not False and tests and install_path
        and conformance not in ("", "unknown"))
    record = {
        "name": tree_name,
        "path": rel_to_scan_root(path),
        "exists": tree_present(tree_name),
        "role": role,
        "manifest": rel_to_scan_root(manifest_path) if manifest else None,
        "manifest_publish": manifest_publish,
        "license": manifest["license"] if manifest else None,
        "license_file": "LICENSE" if os.path.isfile(
            os.path.join(tree_root, "LICENSE")) else None,
        "dependencies": manifest["deps"] if manifest else [],
        "has_tests": tests,
        "install_path": rel_to_scan_root(install_path) if install_path else None,
        "conformance": conformance,
        "publish_ready": publish_ready,
    }
    if manifest and manifest["name"]:
        record["crate_name"] = manifest["name"]
    return record


def duplicate_registry(packages):
    """Every crate name declared more than once, with frozen copies."""
    by_name = {}
    for package in packages:
        by_name.setdefault(package["name"], []).append(package["path"])
    # Package paths here are scan-root-relative (see scan_root_tree), so
    # the known roots are the bare tree names, not absolute joins.
    known_roots = [name for name, _, _ in KNOWN_TREES]

    def under_known(path):
        return any(path == root or path.startswith(root + os.sep)
                   for root in known_roots)

    records = []
    for name in sorted(by_name):
        paths = sorted(by_name[name])
        if len(paths) < 2:
            continue
        known = [path for path in paths if under_known(path)]
        frozen = []
        for path in paths:
            if path in known and path == known[0]:
                continue
            successor = known[0] if known else None
            reason = ("duplicate crate name; copy outside the known "
                      "Foundation trees" if successor else
                      "duplicate crate name; no copy inside the known "
                      "Foundation trees")
            frozen.append({"path": path, "state": "frozen",
                           "successor": successor, "reason": reason})
        records.append({"name": name, "count": len(paths), "paths": paths,
                        "known_tree_paths": known, "frozen_copies": frozen})
    return records


def build_inventory(no_timestamp):
    trees, manifests = scan_root_tree(SCAN_ROOT)
    packages = []
    for manifest_path in manifests:
        # manifest_path is scan-root-relative; resolve it locally to parse.
        parsed = parse_manifest(os.path.join(SCAN_ROOT, manifest_path))
        if parsed["name"]:
            packages.append({"name": parsed["name"],
                             "path": os.path.dirname(manifest_path),
                             "manifest": manifest_path})
    canonical_count = 0
    contract_trees = []
    for tree in trees:
        is_canonical = tree["path"] == CANONICAL_TREE_REL
        if is_canonical:
            canonical_count = tree["schemas"]
        contract_trees.append({
            "path": tree["path"],
            "schemas": tree["schemas"],
            "canonical": is_canonical,
            "state": "canonical" if is_canonical else "superseded",
            "successor": None if is_canonical else CANONICAL_TREE_REL,
        })
    data = {
        # "." is the stable marker for this repository's parent directory,
        # where the trees live. The absolute scan root is machine state
        # and is never committed.
        "scan_root": ".",
        "scope": {
            "known_trees": [name for name, _, _ in KNOWN_TREES],
            "note": ("Detailed artifact records cover the known trees. "
                     "Summary counts, contract_trees and "
                     "duplicate_crate_names are computed over scan_root "
                     "with the same walk definitions as "
                     "scripts/foundation_gate.py. Frozen copies in the "
                     "duplicate registry record copies outside the known "
                     "trees; recording deletes nothing, and an actual "
                     "freeze still needs a receipt (FROZEN.md)."),
        },
        "summary": {
            "schemas": canonical_count,
            "crates": len(packages),
            "manifests": len(manifests),
        },
        "contract_trees": contract_trees,
        "artifacts": [artifact_record(name, role, subdir)
                      for name, role, subdir in KNOWN_TREES],
        "duplicate_crate_names": duplicate_registry(packages),
    }
    if not no_timestamp:
        data["generated_at"] = None
        data["generated_at_note"] = (
            "Deterministic inventory: no wall-clock timestamp or git HEAD "
            "is written, so two runs over an unchanged tree are "
            "byte-identical and the committed file still matches a fresh "
            "generation after it is committed. Run with --no-timestamp "
            "to omit these keys.")
    return data


def render(data):
    return json.dumps(data, indent=2, sort_keys=True) + "\n"


def main(argv=None):
    parser = argparse.ArgumentParser(
        description="Generate inventory.json over the known Foundation trees.")
    parser.add_argument("--check", action="store_true",
                        help="report drift against inventory.json, write nothing")
    parser.add_argument("--no-timestamp", action="store_true",
                        help="omit the generated_at keys (output is "
                             "deterministic in both modes)")
    args = parser.parse_args(argv)
    text = render(build_inventory(args.no_timestamp))
    if args.check:
        try:
            with open(OUTPUT, encoding="utf-8") as handle:
                committed = handle.read()
        except OSError:
            print("inventory.json is missing; run "
                  "python3 scripts/inventory.py")
            return 1
        if committed == text:
            print("inventory.json matches a fresh generation (no drift)")
            return 0
        print("inventory.json has drifted from a fresh generation")
        print("run: python3 scripts/inventory.py and commit the result")
        return 1
    with open(OUTPUT, "w", encoding="utf-8") as handle:
        handle.write(text)
    summary = json.loads(text)["summary"]
    print("inventory.json regenerated: %d schemas, %d crates, %d manifests"
          % (summary["schemas"], summary["crates"], summary["manifests"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
