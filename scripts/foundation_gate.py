#!/usr/bin/env python3
"""foundation_gate.py -- the Smart Foundation gate runner (Phase 5).

WHAT IT IS
    Reads the generated inventory.json and holds the foundation's own laws
    against the tree as it is on disk. It reports, never fixes, and never shells
    out to cargo (this box OOMs on workspace builds): Cargo.toml is parsed with
    tomllib, or with a careful regex parse when tomllib is unavailable.

WHAT IT CHECKS
    L6 one truth, one name    -- one canonical contract tree; every other
                                contract tree recorded as frozen/superseded; no
                                crate name declared twice unless a duplicate is
                                recorded as frozen/superseded.
    L1 contract-only coupling -- a client may not depend on an implementation
                                crate, not even optionally, not even as a
                                dev-dependency. Manifests are read; the
                                inventory's own claim is not trusted.
    L7 ship gate              -- every publish-ready artifact needs an install
                                path, a test and a conformance result that is
                                not unknown.
    L4 honesty                -- every number is derived from inventory.json
                                plus the filesystem, no count is written by hand,
                                and inventory drift is reported.
    L8 openness               -- no tracked schema file deleted against HEAD
                                (the freeze policy forbids silent divergence).

PATHS IN inventory.json
    Every path in the committed inventory is relative to the scan root,
    and "scan_root" is "." -- the marker meaning this repository's
    parent directory, where the trees live (the same meaning
    scripts/inventory.py writes). This gate resolves each relative
    path against that scan root before touching the disk: an artifact
    or manifest that does not resolve is reported (a violation in L4,
    unverified in L1), never ignored. Absolute paths in an older
    inventory are still honoured as written. As in inventory.py,
    SMART_FOUNDATION_SCAN_ROOT, when set, overrides the scan root
    locally (for a checkout arranged elsewhere, as in CI); it is
    machine state and is never written to the artifact.

USAGE / CI
    python3 scripts/foundation_gate.py [--json] [--inventory PATH]
    Gate on the exit code: 0 = no law violated, 1 = violations (each listed
    with its law id, the artifact and the file that proves it), 2 = the
    inventory is missing or malformed.
"""
import argparse
import ast
import json
import os
import re
import shutil
import subprocess
import sys

try:
    import tomllib
except ModuleNotFoundError:  # python < 3.11
    tomllib = None

SCRIPT = os.path.abspath(__file__)
REPO = os.path.dirname(os.path.dirname(SCRIPT))
DEFAULT_INVENTORY = os.path.join(REPO, "inventory.json")
SKIP_DIRS = {".git", "target", ".opencode", "backups", "BACKUPS_NOT_TO_TOUCHED",
             "node_modules", ".venv", "__pycache__", ".kilo", "dist"}
SCHEMA_DIRS = {"schema", "schemas"}

# The Foundation's own trees. Contract trees and crates outside these are
# other people's business; this gate does not police them, and the published
# inventory must never name them.
KNOWN_TREES = (
    "smart-protocol-official",
    "smart-protocol-rs",
    "smart-lib-ng",
    "smart-cli-ng",
    "smart-foundation",
)


def resolve_scan_root(raw):
    """Absolute scan root for an inventory "scan_root" value.

    "." (and a missing value) means this repository's parent directory.
    Any other relative value is taken relative to that same parent.
    An absolute value (an older inventory) is honoured as written.
    SMART_FOUNDATION_SCAN_ROOT, when set, wins over all of these,
    exactly as it does in scripts/inventory.py.
    """
    override = os.environ.get("SMART_FOUNDATION_SCAN_ROOT")
    if override:
        return os.path.abspath(override)
    if raw is None or raw == ".":
        return os.path.dirname(REPO)
    if os.path.isabs(raw):
        return os.path.normpath(raw)
    return os.path.normpath(os.path.join(os.path.dirname(REPO), raw))


def resolve_inventory_path(path, scan_root):
    """Resolve one inventory path against the scan root (absolute out)."""
    if os.path.isabs(path):
        return os.path.normpath(path)
    return os.path.normpath(os.path.join(scan_root, path))


def in_scope(path):
    """True when the path lives under one of the Foundation's known trees."""
    parts = os.path.abspath(path).split(os.sep)
    return any(part in KNOWN_TREES for part in parts)
IMPL_NAMES = {"smart-lib", "smart-lib-ng"}
FROZEN_KEYS = ("frozen", "is_frozen", "frozen_superseded", "superseded",
               "superseded_by", "replaced_by", "archived")
FROZEN_STATES = ("frozen", "superseded", "archived-frozen")
COUNT_TOKENS = {"count", "counts", "total", "totals", "num", "number", "numbers",
                "amount", "size", "sizes", "length"}
KINDS = ("dependencies", "dev-dependencies", "build-dependencies")
GIT_TIMEOUT = 30


def pick(record, *names, **kw):
    """First present, non-null value among `names` in `record`."""
    default = kw.get("default")
    if isinstance(record, dict):
        for name in names:
            if record.get(name) is not None:
                return record[name]
    return default


def truthy(value):
    if isinstance(value, bool):
        return value
    if isinstance(value, str):
        return value.strip().lower() in ("true", "yes", "y", "1")
    if isinstance(value, (list, tuple, dict, set)):
        return len(value) > 0
    return bool(value)


# --- Cargo manifests -------------------------------------------------------

def parse_manifest(path):
    """Return {name, publish, deps[]} for one Cargo.toml."""
    if tomllib is not None:
        with open(path, "rb") as handle:
            data = tomllib.load(handle)
        pkg = data.get("package") or {}
        deps = []
        for kind in KINDS:
            for name, spec in (data.get(kind) or {}).items():
                deps.append((name, spec if isinstance(spec, dict) else {"version": spec}, kind))
        for target, target_data in (data.get("target") or {}).items():
            for kind in KINDS:
                for name, spec in (target_data.get(kind) or {}).items():
                    deps.append((name, spec if isinstance(spec, dict) else {"version": spec},
                                 "target.%s.%s" % (target, kind)))
        return {"name": pkg.get("name"), "publish": pkg.get("publish", True), "deps": deps}
    return _manifest_regex(path)


def _manifest_regex(path):
    """Careful fallback: sections, package fields and dependency tables."""
    sections, current = {}, None
    with open(path, encoding="utf-8", errors="replace") as handle:
        for line in handle:
            match = re.match(r"^\s*\[\[?([^\]]+)\]\]?\s*$", line)
            if match:
                current = match.group(1).strip()
                sections.setdefault(current, [])
            elif current is not None:
                sections[current].append(line.rstrip())
    def field(section, key):
        pattern = re.compile(r"^\s*%s\s*=\s*(.+?)\s*$" % re.escape(key))
        for line in sections.get(section, []):
            match = pattern.match(line)
            if match:
                return match.group(1).strip().strip('"').strip("'")
        return None
    publish = field("package", "publish")
    if publish is None:
        publish = True
    elif publish == "false":
        publish = False
    deps = []
    for section, lines in sections.items():
        base = section.split(".")[-1]
        if base not in KINDS:
            continue
        kind = section if "." not in section else "target.%s.%s" % (section.split(".", 1)[0], base)
        for line in lines:
            match = re.match(r"^\s*([A-Za-z0-9_.-]+)\s*=\s*(.+)$", line)
            if not match:
                continue
            spec = {"version": match.group(2)}
            found = re.search(r"path\s*=\s*\"([^\"]+)\"", match.group(2))
            if found:
                spec["path"] = found.group(1)
            found = re.search(r"optional\s*=\s*(true|false)", match.group(2))
            if found:
                spec["optional"] = found.group(1) == "true"
            deps.append((match.group(1), spec, kind))
    return {"name": field("package", "name"), "publish": publish, "deps": deps}


# --- inventory -------------------------------------------------------------

def artifacts_of(inventory):
    if isinstance(inventory, list):
        return inventory
    if isinstance(inventory, dict):
        for key in ("artifacts", "crates", "roots", "packages", "entries", "items"):
            if isinstance(inventory.get(key), list):
                return inventory[key]
    return []


def trees_of(inventory):
    if isinstance(inventory, dict):
        for key in ("contract_trees", "contractTrees", "schemas", "schema_trees"):
            if isinstance(inventory.get(key), list):
                return inventory[key]
    return []


def artifact_view(record, scan_root=None):
    # Inventory paths are scan-root-relative; resolve them once, here, so
    # every check below (L1 manifest lookup, L4 existence, L7 report)
    # touches the disk at the resolved place -- and a path that does not
    # resolve there is reported by those checks, not silently dropped.
    base = scan_root or os.path.dirname(REPO)
    path = pick(record, "path", "root", "dir", "location", "crate_path", "abs_path")
    install = pick(record, "install_path", "install", "install_command",
                   "install_paths", "install_doc")
    ready = record.get("publish_ready", record.get("publishable", record.get("publish")))
    # "exists" is the inventory's own statement that the tree was really
    # fetched (its marker file is there). A tree that is absent is a recorded
    # absence, not an artifact that went missing behind the gate's back.
    exists = record.get("exists")
    return {"exists": True if exists is None else truthy(exists),
            "path": resolve_inventory_path(path, base) if isinstance(path, str) else None,
            "crate_name": pick(record, "crate_name", "name", "package", "package_name"),
            "role": pick(record, "role", "kind", "artifact_role", "type", default=""),
            "publish_ready": truthy(ready),
            "conformance": pick(record, "conformance", "conformance_status",
                                "conformance_result", default=""),
            "has_tests": truthy(pick(record, "has_tests", "tests", "test_count", "has_test")),
            "install_path": resolve_inventory_path(install, base)
            if isinstance(install, str) else install}


def collect_frozen(node, out, scan_root=None):
    """Every path the inventory marks frozen or superseded.

    Inventory paths are scan-root-relative, so each one is resolved
    against the scan root before it is compared with the absolute
    paths the filesystem walk produces.
    """
    base = scan_root or os.path.dirname(REPO)
    if isinstance(node, dict):
        marked = any(truthy(node.get(key)) for key in FROZEN_KEYS)
        state = str(pick(node, "state", "status", "lifecycle", "disposition", default="")).lower()
        role = str(pick(node, "role", "kind", default="")).lower()
        if state in FROZEN_STATES or "frozen" in role or "superseded" in role:
            marked = True
        path = pick(node, "path", "root", "dir", "location", "crate_path", "repo_path")
        if marked and isinstance(path, str):
            out.add(resolve_inventory_path(path, base))
        # A frozen record may name its successor under "successor" instead;
        # that path is not itself frozen, so it is not collected here.
        for value in node.values():
            collect_frozen(value, out, base)
    elif isinstance(node, list):
        for value in node:
            collect_frozen(value, out, base)


# --- filesystem ------------------------------------------------------------

def scan_tree(root):
    """One walk: contract trees, git repositories and Cargo manifests."""
    trees, repos, manifests = [], [], []
    for dirpath, dirnames, filenames in os.walk(root):
        if dirpath == root:
            # Only the Foundation's known trees are in scope. The scan root
            # holds other, private trees; naming them in a published artifact
            # is exactly what this gate exists to prevent.
            dirnames[:] = [d for d in sorted(dirnames) if d in KNOWN_TREES]
        else:
            dirnames[:] = sorted(name for name in dirnames if name not in SKIP_DIRS)
        if ".git" in dirnames or ".git" in filenames:
            repos.append(dirpath)
        if os.path.basename(dirpath) in SCHEMA_DIRS:
            schemas = sorted(name for name in filenames if name.endswith(".capnp"))
            if schemas:
                trees.append({"path": dirpath, "schemas": len(schemas),
                              "first": os.path.join(dirpath, schemas[0])})
        if "Cargo.toml" in filenames:
            manifests.append(os.path.join(dirpath, "Cargo.toml"))
    return trees, repos, manifests


def find_repo(path, root):
    current, root = os.path.abspath(path), os.path.abspath(root)
    while True:
        if os.path.exists(os.path.join(current, ".git")):
            return current
        if current == root or os.path.dirname(current) == current:
            return None
        current = os.path.dirname(current)


def git_run(repo, args):
    try:
        return subprocess.run(["git", "-C", repo] + args, capture_output=True,
                              text=True, timeout=GIT_TIMEOUT)
    except (OSError, subprocess.SubprocessError):
        return None


# --- report ----------------------------------------------------------------

def new_report():
    return {"violations": [], "findings": [], "unverified": [], "checks": []}


def add(report, bucket, law, artifact, evidence, reason):
    report[bucket].append({"law": law, "artifact": artifact, "evidence": evidence, "reason": reason})


def finalize(report):
    for check in report["checks"]:
        if any(item["law"] == check["law"] for item in report["violations"]):
            check["status"] = "fail"
        elif any(item["law"] == check["law"] for item in report["unverified"]):
            check["status"] = "unverified"


# --- checks ----------------------------------------------------------------

def canonical_tree(trees, inventory, scan_root=None):
    """The one contract tree the org points at, and how it was decided."""
    base = scan_root or os.path.dirname(REPO)
    for record in trees_of(inventory):
        path = pick(record, "path", "root", "dir", "location")
        role = str(pick(record, "role", "kind", "state", "status", default="")).strip().lower()
        if isinstance(path, str) and (truthy(record.get("canonical")) or role == "canonical"):
            # Resolve the scan-root-relative inventory path so it can be
            # compared with the absolute paths from the filesystem walk.
            return resolve_inventory_path(path, base), "declared by the inventory"
    if not trees:
        return None, "no contract tree found"
    scored = []
    for tree in trees:
        repo = find_repo(tree["path"], os.path.dirname(tree["path"]))
        stamp = None
        result = git_run(repo, ["log", "-1", "--format=%ct", "--",
                                os.path.relpath(tree["path"], repo)]) if repo else None
        if result is not None and result.returncode == 0 and result.stdout.strip():
            try:
                stamp = int(result.stdout.strip())
            except ValueError:
                stamp = None
        scored.append((stamp if stamp is not None else -1, tree["path"]))
    scored.sort(reverse=True)
    if scored[0][0] >= 0:
        return os.path.normpath(scored[0][1]), "newest commit touching a schema tree"
    if len(trees) == 1:
        return os.path.normpath(trees[0]["path"]), "only contract tree present"
    return None, "canonical tree could not be determined"


def check_l6(trees, packages, canonical, frozen, report):
    frozen = set(frozen)
    outside = 0
    for tree in trees:
        if canonical and os.path.normpath(tree["path"]) == os.path.normpath(canonical):
            continue
        if not in_scope(tree["path"]):
            outside += 1
            continue
        repo = find_repo(tree["path"], os.path.dirname(tree["path"]))
        if tree["path"] in frozen or (repo and repo in frozen):
            add(report, "findings", "L6", tree["path"], tree["first"],
                "contract tree is not canonical and is recorded as frozen/superseded")
        else:
            add(report, "violations", "L6", tree["path"], tree["first"],
                "contract tree is not canonical and is not recorded as frozen/superseded")
    if outside:
        add(report, "findings", "L6", "org root", "",
            "%d contract trees outside the Foundation's known trees are out of scope and are not named here" % outside)
    by_name = {}
    for package in packages:
        if not in_scope(package["path"]):
            continue
        by_name.setdefault(package["name"], []).append(package)
    for name, entries in sorted(by_name.items()):
        if len(entries) > 1:
            evidence = entries[0]["manifest"]
            if any(entry["path"] in frozen or entry["manifest"] in frozen for entry in entries):
                add(report, "findings", "L6", name, evidence,
                    "crate name is declared %d times; a duplicate is recorded as frozen/superseded" % len(entries))
            else:
                add(report, "violations", "L6", name, evidence,
                    "crate name is declared %d times" % len(entries))


def is_client(artifact):
    role = str(artifact.get("role") or "").lower()
    name = str(artifact.get("crate_name") or "").lower()
    return ("client" in role or "cli" in role or name == "cli" or name.endswith("-cli")
            or name.endswith("_cli") or name.endswith("-client"))


def implementation_names(artifacts):
    names = set(IMPL_NAMES)
    for artifact in artifacts:
        role = str(artifact.get("role") or "").lower()
        name = artifact.get("crate_name")
        if name and any(token in role for token in ("implementation", "host", "backend", "daemon")):
            names.add(name)
    return names


def check_l1(artifacts, impl_names, report):
    for artifact in artifacts:
        if not artifact["path"] or not is_client(artifact):
            continue
        manifest = os.path.join(artifact["path"], "Cargo.toml")
        if not os.path.isfile(manifest):
            add(report, "unverified", "L1", artifact["path"], manifest,
                "client artifact has no readable manifest")
            continue
        for dep_name, spec, kind in parse_manifest(manifest)["deps"]:
            hit, real = None, spec.get("package") or dep_name
            if real in impl_names or dep_name in impl_names:
                hit = real
            elif isinstance(spec.get("path"), str):
                resolved = os.path.normpath(os.path.join(artifact["path"], spec["path"]))
                target = os.path.join(resolved, "Cargo.toml")
                if os.path.basename(resolved) in impl_names:
                    hit = os.path.basename(resolved)
                elif os.path.isfile(target):
                    target_name = parse_manifest(target)["name"]
                    if target_name in impl_names:
                        hit = target_name
            if hit:
                add(report, "violations", "L1", artifact["path"], manifest,
                    "client depends on implementation crate %r (%s%s)" % (
                        hit, kind, ", optional" if spec.get("optional") else ""))


def check_l7(artifacts, report):
    for artifact in artifacts:
        if not artifact["publish_ready"]:
            continue
        gaps = []
        if not artifact["install_path"]:
            gaps.append("no documented install path")
        if not artifact["has_tests"]:
            gaps.append("no test")
        conformance = str(artifact["conformance"] or "").strip().lower()
        if not conformance or conformance == "unknown":
            gaps.append("conformance status is unknown")
        if gaps:
            add(report, "violations", "L7", artifact["path"], artifact["path"], "; ".join(gaps))


def countish(name):
    parts = re.findall(r"[A-Z]+(?![a-z])|[A-Z][a-z]*|[a-z]+", name)
    return any(part.lower() in COUNT_TOKENS for part in parts)


def audit_literal_counts(report):
    """L4 self-audit: no count is written into this script by hand."""
    with open(SCRIPT, encoding="utf-8") as handle:
        tree = ast.parse(handle.read(), filename=SCRIPT)
    for node in ast.walk(tree):
        value, targets = None, []
        if isinstance(node, ast.Assign):
            value, targets = node.value, [t for t in node.targets if isinstance(t, ast.Name)]
        elif isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name):
            value, targets = node.value, [node.target]
        if isinstance(value, ast.Constant) and isinstance(value.value, int) and value.value > 1:
            for target in targets:
                if countish(target.id):
                    add(report, "violations", "L4", SCRIPT, SCRIPT,
                        "literal count %d assigned to %r" % (value.value, target.id))
        if isinstance(node, ast.Compare):
            for comparator in node.comparators:
                if not (isinstance(comparator, ast.Constant) and isinstance(comparator.value, int)
                        and comparator.value > 1):
                    continue
                for side in [node.left] + list(node.comparators):
                    if isinstance(side, ast.Call) and getattr(side.func, "id", None) == "len":
                        add(report, "violations", "L4", SCRIPT, SCRIPT,
                            "literal count %d compared against a computed length" % comparator.value)
                    elif isinstance(side, ast.Name) and countish(side.id):
                        add(report, "violations", "L4", SCRIPT, SCRIPT,
                            "literal count %d compared against %r" % (comparator.value, side.id))


def check_l4(artifacts, packages, root_total, trees, canonical, inventory, report):
    audit_literal_counts(report)
    summary = inventory.get("summary") if isinstance(inventory, dict) else None
    if not isinstance(summary, dict):
        add(report, "unverified", "L4", DEFAULT_INVENTORY, DEFAULT_INVENTORY,
            "inventory carries no summary block to compare against")
        return
    schema_sum = 0
    for tree in trees:
        if canonical and os.path.normpath(tree["path"]) == os.path.normpath(canonical):
            schema_sum = tree["schemas"]
    for key, value in summary.items():
        if not isinstance(value, int):
            continue
        lowered = str(key).lower()
        if "schema" in lowered:
            fresh = schema_sum
        elif "crate" in lowered or "package" in lowered:
            fresh = len(packages)
        elif "root" in lowered or "manifest" in lowered:
            fresh = root_total
        else:
            continue
        if value != fresh:
            add(report, "violations", "L4", DEFAULT_INVENTORY, DEFAULT_INVENTORY,
                "inventory summary %r=%d disagrees with the freshly computed %d" % (key, value, fresh))
    for artifact in artifacts:
        # A tree the inventory records as absent is a recorded absence: this
        # runner could not read it, and saying so is honest. Only an artifact
        # the inventory claims exists but that is missing from disk is a lie.
        if not artifact.get("exists", True):
            continue
        if artifact["path"] and not os.path.exists(artifact["path"]):
            add(report, "violations", "L4", artifact["path"], artifact["path"],
                "inventory lists an artifact that is not on disk")


def check_l8(repos, report):
    if not shutil.which("git"):
        add(report, "unverified", "L8", "", "", "git is not available; schema deletions are unverified")
        return
    for repo in sorted(set(repos)):
        result = git_run(repo, ["diff", "--name-status", "--diff-filter=D", "HEAD", "--", "*.capnp"])
        if result is None:
            add(report, "unverified", "L8", repo, repo, "git timed out; schema deletions are unverified")
            continue
        if result.returncode != 0:
            add(report, "unverified", "L8", repo, repo,
                "git could not compare against HEAD (no HEAD commit yet)")
            continue
        for line in result.stdout.splitlines():
            parts = line.split("\t")
            if parts and parts[0].startswith("D"):
                add(report, "violations", "L8", repo, os.path.join(repo, parts[-1]),
                    "tracked schema file is deleted against HEAD")


# --- output ----------------------------------------------------------------

def render_text(report, inventory_path, org_root):
    lines = ["smart-foundation gate runner", "inventory: %s" % inventory_path,
             "org root:  %s" % org_root, ""]
    for label, bucket in (("VIOLATION", "violations"), ("FINDING", "findings"),
                          ("UNVERIFIED", "unverified")):
        for item in report[bucket]:
            lines.append("%-3s %-10s %s" % (item["law"], label, item["reason"]))
            lines.append("     artifact: %s" % item["artifact"])
            lines.append("     proves:   %s" % item["evidence"])
    lines.append("")
    for check in report["checks"]:
        lines.append("%-3s %-10s %s%s" % (check["law"], check["status"].upper(), check["check"],
                                          (" -- " + check["detail"]) if check["detail"] else ""))
    lines.append("")
    lines.append("RESULT: %s (%d violations, %d findings, %d unverified, %d checks)" % (
        "FAIL" if report["violations"] else "PASS", len(report["violations"]),
        len(report["findings"]), len(report["unverified"]), len(report["checks"])))
    return "\n".join(lines)


def render_json(report, inventory_path, org_root):
    return json.dumps({"gate": "foundation-gate", "inventory": inventory_path, "org_root": org_root,
                       "summary": {"violations": len(report["violations"]),
                                   "findings": len(report["findings"]),
                                   "unverified": len(report["unverified"]),
                                   "checks": len(report["checks"])},
                       "violations": report["violations"], "findings": report["findings"],
                       "unverified": report["unverified"], "checks": report["checks"]},
                      indent=2, sort_keys=True)


def fail(as_json, message):
    if as_json:
        print(json.dumps({"gate": "foundation-gate", "error": message}, indent=2, sort_keys=True))
    else:
        sys.stderr.write("ERROR: %s\n" % message)
    return 2


def main(argv=None):
    parser = argparse.ArgumentParser(description="Foundation gate runner over inventory.json vs reality.")
    parser.add_argument("--inventory", default=DEFAULT_INVENTORY, help="path to inventory.json")
    parser.add_argument("--json", action="store_true", help="emit machine-readable JSON")
    args = parser.parse_args(argv)
    inventory_path = os.path.abspath(args.inventory)
    if not os.path.isfile(inventory_path):
        return fail(args.json, "inventory not found: %s" % inventory_path)
    try:
        with open(inventory_path, encoding="utf-8") as handle:
            inventory = json.load(handle)
    except (OSError, ValueError) as error:
        return fail(args.json, "inventory is malformed: %s (%s)" % (inventory_path, error))
    org_root = resolve_scan_root(pick(inventory, "scan_root", "scanRoot", "org_root", "root", "base",
                                      default="."))
    trees, repos, manifests = scan_tree(org_root)
    packages = []
    for manifest in manifests:
        parsed = parse_manifest(manifest)
        if parsed["name"]:
            packages.append({"name": parsed["name"], "path": os.path.dirname(manifest),
                             "manifest": manifest})
    artifacts = [artifact_view(record, org_root) for record in artifacts_of(inventory)]
    frozen = set()
    collect_frozen(inventory, frozen, org_root)
    canonical, how = canonical_tree(trees, inventory, org_root)
    report = new_report()
    report["checks"].append({"law": "L6", "check": "one canonical contract tree",
                              "status": "pass" if canonical else "unverified", "detail": how})
    check_l6(trees, packages, canonical, frozen, report)
    report["checks"].append({"law": "L1", "check": "clients depend on no implementation crate",
                              "status": "pass", "detail": ""})
    check_l1(artifacts, implementation_names(artifacts), report)
    report["checks"].append({"law": "L7", "check": "publish-ready artifacts are shippable",
                              "status": "pass", "detail": ""})
    check_l7(artifacts, report)
    report["checks"].append({"law": "L4", "check": "no hand-authored counts", "status": "pass",
                              "detail": ""})
    check_l4(artifacts, packages, len(manifests), trees, canonical, inventory, report)
    report["checks"].append({"law": "L8", "check": "no schema deleted against HEAD",
                              "status": "pass", "detail": ""})
    check_l8(repos, report)
    finalize(report)
    print(render_json(report, inventory_path, org_root) if args.json
          else render_text(report, inventory_path, org_root))
    return 1 if report["violations"] else 0


if __name__ == "__main__":
    sys.exit(main())
