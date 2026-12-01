"""Read-only validation for the WEAVE handoff. Not a product qualification suite."""
from __future__ import annotations

import hashlib
import json
import re
from pathlib import Path
from urllib.parse import unquote, urlsplit

IGNORED_DIRS = {".git", ".venv", "venv", "node_modules", "target", "__pycache__", ".pytest_cache", ".cache", "reports", "artifacts", "dist", ".build", "tmp", ".codegraph"}
IGNORED_FILES = {".DS_Store", "bootstrap/manifest.json"}


def pack_files(root: Path) -> list[Path]:
    """Inventory source deliverables without following symlinks or build output."""
    result = []
    for path in root.rglob("*"):
        relative = path.relative_to(root)
        if any(part in IGNORED_DIRS for part in relative.parts):
            continue
        if relative.as_posix() in IGNORED_FILES or path.suffix in {".pyc", ".pyo"}:
            continue
        if path.is_symlink():
            raise ValueError(f"Symlinks are not supported in the bootstrap pack: {relative}")
        if path.is_file():
            result.append(path)
    return sorted(result)


def manifest_for(root: Path) -> dict:
    return {"schema_version": "1.0", "algorithm": "sha256", "scope": "Source files; excludes manifest and documented generated output", "files": [
        {"path": p.relative_to(root).as_posix(), "bytes": p.stat().st_size, "sha256": hashlib.sha256(p.read_bytes()).hexdigest()}
        for p in pack_files(root)
    ]}


def read_json(path: Path):
    def unique(pairs):
        values = {}
        for key, value in pairs:
            if key in values:
                raise ValueError(f"Duplicate JSON key: {key}")
            values[key] = value
        return values
    def reject_constant(value):
        raise ValueError(f"Non-finite JSON number: {value}")
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique, parse_constant=reject_constant)


def contained(root: Path, relative: str) -> Path:
    """Reject absolute and parent traversal paths, even if resolve would stay inside."""
    part = Path(relative)
    if not relative or part.is_absolute() or ".." in part.parts or "\\" in relative:
        raise ValueError(f"Invalid pack path: {relative!r}")
    result = (root / part).resolve()
    if not result.is_relative_to(root.resolve()):
        raise ValueError(f"Path leaves pack: {relative!r}")
    return result


def unique_ids(items: list, label: str, errors: list[str]) -> set[str]:
    ids = [item.get("id", "") for item in items]
    if "" in ids or len(ids) != len(set(ids)):
        errors.append(f"{label}: missing or duplicate IDs")
    return set(ids)


def dependency_errors(items: list[dict], label: str) -> list[str]:
    errors = []
    ids = unique_ids(items, label, errors)
    graph = {item["id"]: item.get("depends_on", []) for item in items if item.get("id")}
    for key, dependencies in graph.items():
        for dep in dependencies:
            if dep not in ids:
                errors.append(f"{label}: {key} depends on unknown {dep}")
    active, done = set(), set()
    def visit(node):
        if node in active:
            errors.append(f"{label}: dependency cycle includes {node}")
            return
        if node in done:
            return
        active.add(node)
        for dep in graph.get(node, []):
            if dep in graph:
                visit(dep)
        active.remove(node)
        done.add(node)
    for node in graph:
        visit(node)
    return errors


def markdown_link_errors(root: Path, paths: list[Path]) -> list[str]:
    errors = []
    for path in paths:
        if path.suffix != ".md":
            continue
        # Code examples are illustrative; validate actual Markdown links outside fences.
        body = re.sub(r"(?ms)^```.*?^```[^\n]*$", "", path.read_text(encoding="utf-8"))
        for target in re.findall(r"\[[^\]]*\]\(([^)\s]+)(?:\s+[^)]*)?\)", body):
            parsed = urlsplit(target.strip("<>"))
            if parsed.scheme or parsed.netloc or not parsed.path:
                continue
            candidate = (path.parent / unquote(parsed.path)).resolve()
            if not candidate.is_relative_to(root.resolve()) or not candidate.exists():
                errors.append(f"{path.relative_to(root)}: broken local link {target}")
    return errors


def validate_pack(root: Path) -> dict:
    root = root.resolve()
    errors, warnings = [], []
    counts = {"files": 0, "schemas": 0, "fixtures": 0, "requirements": 0, "acceptance_specifications": 0, "milestones": 0, "tasks": 0}
    try:
        paths = pack_files(root)
        counts["files"] = len(paths)
        actual = manifest_for(root)
        stored = read_json(root / "bootstrap/manifest.json")
        if stored != actual:
            expected = {x["path"]: x for x in stored.get("files", [])}
            found = {x["path"]: x for x in actual["files"]}
            for key in sorted(expected.keys() | found.keys()):
                if expected.get(key) != found.get(key):
                    errors.append(f"Manifest mismatch: {key}")
            if not errors:
                errors.append("Manifest metadata differs from the supported format")
        for path in paths:
            if path.suffix == ".json":
                try:
                    read_json(path)
                except (ValueError, UnicodeError) as exc:
                    errors.append(f"{path.relative_to(root)}: {exc}")
        errors.extend(markdown_link_errors(root, paths))
        reqs = read_json(root / "bootstrap/requirements.json")["requirements"]
        cases = read_json(root / "bootstrap/acceptance-cases.json")["cases"]
        milestones = read_json(root / "bootstrap/roadmap.json")["milestones"]
        status = read_json(root / "bootstrap/status.json")
        req_ids = unique_ids(reqs, "requirements", errors)
        case_ids = unique_ids(cases, "acceptance specifications", errors)
        milestone_ids = unique_ids(milestones, "milestones", errors)
        errors.extend(dependency_errors(milestones, "milestones"))
        tasks = [task for milestone in milestones for task in milestone["tasks"]]
        task_ids = unique_ids(tasks, "tasks", errors)
        errors.extend(dependency_errors(tasks, "tasks"))
        for req in reqs:
            if req["milestone"] not in milestone_ids:
                errors.append(f"{req['id']}: unknown milestone")
            if not contained(root, req["spec"]).is_file():
                errors.append(f"{req['id']}: missing specification {req['spec']}")
            linked = req.get("acceptance_ids", [])
            if not linked or not set(linked) <= case_ids:
                errors.append(f"{req['id']}: missing/unknown acceptance cases")
            for case in cases:
                if case["id"] in linked and req["id"] not in case.get("requirement_ids", []):
                    errors.append(f"{req['id']} / {case['id']}: asymmetric traceability")
        for case in cases:
            if case.get("kind") != "specification":
                errors.append(f"{case['id']}: planned acceptance must be labelled specification")
            if not set(case.get("requirement_ids", [])) <= req_ids or not case.get("requirement_ids"):
                errors.append(f"{case['id']}: unknown/missing requirements")
            if case.get("milestone") not in milestone_ids or not case.get("then"):
                errors.append(f"{case['id']}: missing milestone or expected outcomes")
            for req in reqs:
                if req["id"] in case.get("requirement_ids", []) and case["id"] not in req.get("acceptance_ids", []):
                    errors.append(f"{case['id']} / {req['id']}: asymmetric traceability")
        for task in tasks:
            if not set(task.get("acceptance_ids", [])) <= case_ids:
                errors.append(f"{task['id']}: unknown acceptance case")
        for milestone in milestones:
            task_cases = {cid for t in milestone["tasks"] for cid in t.get("acceptance_ids", [])}
            for case in cases:
                if case["milestone"] == milestone["id"] and case["id"] not in task_cases:
                    errors.append(f"{case['id']}: no owning task in {milestone['id']}")
        if status.get("current_milestone") not in milestone_ids:
            errors.append("status: invalid current milestone")
        for item in status.get("milestones", []):
            if item.get("id") not in milestone_ids or item.get("status") not in {"planned", "in_progress", "done"}:
                errors.append("status: unknown milestone or state")
            if item.get("status") == "done" and not item.get("evidence"):
                errors.append(f"status: {item.get('id')} is done without evidence")
        next_task = status.get("next_task")
        if isinstance(next_task, dict):
            next_task = next_task.get("id")
        if next_task not in task_ids:
            errors.append(f"status: unknown next task {next_task!r}")
        counts.update(requirements=len(reqs), acceptance_specifications=len(cases), milestones=len(milestones), tasks=len(tasks))
        try:
            from jsonschema import Draft202012Validator, FormatChecker
        except ImportError:
            errors.append("jsonschema is required: install requirements-bootstrap.txt; no validation has been skipped silently")
        else:
            schemas = {}
            ids = set()
            for path in sorted((root / "contracts").glob("*.schema.json")):
                schema = read_json(path)
                Draft202012Validator.check_schema(schema)
                if schema.get("$id") in ids or "$id" not in schema:
                    errors.append(f"{path.name}: missing or duplicate schema ID")
                ids.add(schema.get("$id"))
                # The bootstrap intentionally has no runtime network schema resolution.
                for ref in re.findall(r'"\$ref"\s*:\s*"([^"]+)"', json.dumps(schema)):
                    if not ref.startswith("#"):
                        errors.append(f"{path.name}: external schema refs are unsupported in this offline validator")
                schemas[path.relative_to(root).as_posix()] = Draft202012Validator(schema, format_checker=FormatChecker())
            counts["schemas"] = len(schemas)
            catalog = read_json(root / "fixtures/catalog.json")["fixtures"]
            covered = set()
            for fixture in catalog:
                schema_path = fixture["schema"]
                if schema_path not in schemas:
                    errors.append(f"Fixture {fixture['path']}: unknown schema {schema_path}")
                    continue
                covered.add((schema_path, fixture["valid"]))
                value = read_json(contained(root, fixture["path"]))
                observed = list(schemas[schema_path].iter_errors(value))
                if bool(not observed) != fixture["valid"]:
                    explanation = observed[0].message if observed else "invalid example was accepted"
                    errors.append(f"Fixture {fixture['path']}: {explanation}")
            for schema_path in schemas:
                if (schema_path, True) not in covered or (schema_path, False) not in covered:
                    errors.append(f"{schema_path}: needs a valid and invalid fixture")
            counts["fixtures"] = len(catalog)
        if not (root / "Cargo.lock").is_file():
            errors.append("Missing Cargo.lock")
    except (OSError, ValueError, KeyError, TypeError) as exc:
        errors.append(f"Pack structure error: {type(exc).__name__}: {exc}")
    return {"result": "PASS" if not errors else "FAIL", "scope": "Bootstrap integrity, contracts and traceability; not WEAVE runtime acceptance", "counts": counts, "errors": errors, "warnings": warnings}
