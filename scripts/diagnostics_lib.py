"""Bounded, extraction-free inspection of bootstrap diagnostic JSONL bundles."""
from __future__ import annotations

import json
import re
import stat
import zipfile
from datetime import datetime
from pathlib import Path, PurePosixPath

MAX_MEMBERS = 500
MAX_BUNDLE_BYTES = 20 * 1024 * 1024
MAX_MEMBER_BYTES = 2 * 1024 * 1024
MAX_LINE_BYTES = 64 * 1024
SAFE_ID = re.compile(r"^[A-Za-z0-9._:-]{1,128}$")


def safe_label(value) -> str:
    return value if isinstance(value, str) and SAFE_ID.fullmatch(value) else "unknown"


def inspect_bundle(path: Path) -> dict:
    runs, events, malformed, ignored = {}, 0, 0, 0
    with zipfile.ZipFile(path) as archive:
        members = archive.infolist()
        if len(members) > MAX_MEMBERS:
            raise ValueError("Too many ZIP members")
        seen, declared_bytes = set(), 0
        for member in members:
            p = PurePosixPath(member.filename)
            if p.is_absolute() or ".." in p.parts or "\\" in member.filename or not p.parts or ":" in p.parts[0]:
                raise ValueError("Unsafe archive member path")
            canonical = p.as_posix().casefold()
            if canonical in seen:
                raise ValueError("Duplicate or case-colliding archive member path")
            seen.add(canonical)
            if stat.S_ISLNK(member.external_attr >> 16):
                raise ValueError("Symlink member is not accepted")
            if member.flag_bits & 1:
                raise ValueError("Encrypted members require an explicit decrypt workflow")
            declared_bytes += member.file_size
            if member.file_size > MAX_MEMBER_BYTES or declared_bytes > MAX_BUNDLE_BYTES:
                raise ValueError("Archive exceeds decompressed size budget")
            if member.file_size > 1024 * 1024 and member.file_size > max(1, member.compress_size) * 200:
                raise ValueError("Suspicious compression ratio")
        actual_bytes = 0
        for member in members:
            if member.is_dir():
                continue
            if not member.filename.endswith(".jsonl"):
                ignored += 1
                continue
            consumed = 0
            with archive.open(member, "r") as stream:
                while True:
                    line = stream.readline(MAX_LINE_BYTES + 1)
                    if not line:
                        break
                    consumed += len(line)
                    actual_bytes += len(line)
                    if len(line) > MAX_LINE_BYTES or consumed > MAX_MEMBER_BYTES or actual_bytes > MAX_BUNDLE_BYTES:
                        raise ValueError("Observed decompression budget exceeded")
                    if not line.strip():
                        continue
                    try:
                        event = json.loads(line.decode("utf-8"))
                    except (ValueError, UnicodeError):
                        malformed += 1
                        continue
                    if not isinstance(event, dict):
                        malformed += 1
                        continue
                    run_id = safe_label(event.get("run_id", event.get("operation_id")))
                    run = runs.setdefault(run_id, {"events": 0, "errors": 0, "warnings": 0, "stages": {}, "first_timestamp": None, "last_timestamp": None})
                    run["events"] += 1
                    events += 1
                    level = safe_label(event.get("level", "info"))
                    run["errors"] += int(level in {"error", "fatal", "ERROR", "FATAL"})
                    run["warnings"] += int(level in {"warn", "warning", "WARN", "WARNING"})
                    stage = safe_label(event.get("stage", event.get("event")))
                    run["stages"][stage] = run["stages"].get(stage, 0) + 1
                    raw_time = event.get("timestamp")
                    if isinstance(raw_time, str):
                        try:
                            time = datetime.fromisoformat(raw_time.replace("Z", "+00:00"))
                            if time.utcoffset() is None:
                                continue
                            for key, choose in [("first_timestamp", min), ("last_timestamp", max)]:
                                prev = run[key]
                                prev_time = datetime.fromisoformat(prev) if prev else time
                                run[key] = choose(prev_time, time).isoformat()
                        except ValueError:
                            continue
    return {"scope": "Bootstrap diagnostic inspector; aggregate analysis, not full production correlation", "events": events, "malformed_records": malformed, "ignored_non_log_members": ignored, "runs": runs, "raw_messages_included": False, "extracted_files": 0}
