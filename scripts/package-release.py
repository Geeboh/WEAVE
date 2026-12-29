#!/usr/bin/env python3
"""Prepare deterministic, version-pinned WEAVE artifacts; never publish a release."""
from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import json
import os
import re
import subprocess
import sys
import tarfile
from pathlib import Path

VERSION_RE = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9]+(?:[.-][A-Za-z0-9]+)*)?\Z")
MAX_BYTES = 128 * 1024 * 1024


def metadata_for(version, target, allow_script_fixture, data, files):
    return {
        "schema_version": "1.0",
        "version": version,
        "target": target,
        "status": "prepared_not_published",
        "fixture_only": allow_script_fixture,
        "binary_sha256": hashlib.sha256(data).hexdigest(),
        "artifacts": {name: hashlib.sha256(content).hexdigest() for name, content in sorted(files.items())},
        "notes": ["Checksums provide integrity; release provenance and signatures are separate gates.", "Production release requires qualified LAN service, lifecycle checks, and an owner-approved license."],
    }


def seal(metadata, files):
    files["release-metadata.json"] = (json.dumps(metadata, indent=2, sort_keys=True) + "\n").encode()
    files["SHA256SUMS"] = "".join(f"{hashlib.sha256(content).hexdigest()}  {name}\n" for name, content in sorted(files.items())).encode()
    return files


def reuse_release(output, archive_name, installer, data, version, target, fixture):
    """Verify exact typed retained output, without rerunning gzip or rewriting it."""
    expected = [archive_name, "install.sh", "release-metadata.json", "SHA256SUMS"]
    paths = [output / name for name in expected]
    if not any(p.exists() or p.is_symlink() for p in paths):
        return None
    if not all(p.is_file() and not p.is_symlink() for p in paths):
        raise ValueError("Partial/conflicting release retained; use a fresh output directory")
    archive = paths[0]
    if archive.stat().st_size > MAX_BYTES + 1024 * 1024:
        raise ValueError("Retained archive exceeds bounds")
    archive_bytes = archive.read_bytes()
    with tarfile.open(fileobj=io.BytesIO(archive_bytes), mode="r|gz") as tar:
        member = tar.next()
        if (member is None or not member.isfile() or member.name != "weave"
                or member.size != len(data) or member.mode != 0o755
                or member.mtime != 0 or member.uid != 0 or member.gid != 0):
            raise ValueError("Retained archive member mismatch; preserved")
        with tar.extractfile(member) as stream:
            if stream.read(len(data) + 1) != data:
                raise ValueError("Retained binary differs; preserved")
        if tar.next() is not None:
            raise ValueError("Unexpected retained archive members; preserved")
    files = {archive_name: archive_bytes, "install.sh": installer}
    metadata = metadata_for(version, target, fixture, data, files)
    for name, expected_content in seal(metadata, files).items():
        path = output / name
        if name == archive_name:
            continue
        if path.stat().st_size != len(expected_content) or path.read_bytes() != expected_content:
            raise ValueError("Existing release content differs; preserved: " + name)
    print("STD-REUSE-01: verified retained release; no compression or output writes", file=sys.stderr)
    return metadata


def package(binary: Path, version: str, target: str, output: Path, *, allow_script_fixture: bool = False) -> dict:
    if not VERSION_RE.fullmatch(version) or version == "0.0.0":
        raise ValueError("Use a qualified nonzero semantic product version, without a leading v")
    if target != "linux-x86_64":
        raise ValueError("Only the declared Linux x86-64 target is supported")
    if binary.is_symlink() or not binary.is_file():
        raise ValueError("Binary must be a regular, nonsymlink file")
    data = binary.read_bytes()
    if not data or len(data) > MAX_BYTES:
        raise ValueError("Binary must be nonempty and at most 128 MiB")
    is_x64_elf = len(data) > 20 and data[:6] == b"\x7fELF\x02\x01" and data[18:20] == b"\x3e\x00"
    if not is_x64_elf and not (allow_script_fixture and data.startswith(b"#!")):
        raise ValueError("Expected a Linux x86-64 ELF executable; --allow-script-fixture is for offline tests only")
    if not os.access(binary, os.X_OK):
        raise ValueError("Binary is not executable")
    completed = subprocess.run([str(binary.resolve()), "--version"], capture_output=True, text=True, timeout=10, check=True)
    probe = completed.stdout.strip()
    if not (probe == version or probe.startswith(version + " ") or probe == "weave " + version or probe.startswith("weave " + version + " ")):
        raise ValueError("Binary --version does not match the requested release")
    script = (Path(__file__).resolve().parent / "install.sh").read_text(encoding="utf-8")
    placeholder = "@WEAVE_RELEASE_VERSION@"
    if script.count(placeholder) != 1:
        raise ValueError("Installer must contain exactly one release-version placeholder")
    installer = script.replace(placeholder, version).encode("utf-8")
    archive_name = f"weave-v{version}-{target}.tar.gz"
    if output.is_symlink():
        raise ValueError("Output directory must not be a symlink")
    reused = reuse_release(output, archive_name, installer, data, version, target, allow_script_fixture)
    if reused is not None:
        return reused
    stream = io.BytesIO()
    with gzip.GzipFile(fileobj=stream, mode="wb", filename="", mtime=0, compresslevel=9) as gz:
        with tarfile.open(fileobj=gz, mode="w", format=tarfile.USTAR_FORMAT) as tar:
            info = tarfile.TarInfo("weave")
            info.size = len(data)
            info.mode = 0o755
            info.mtime = 0
            info.uid = info.gid = 0
            info.uname = info.gname = ""
            tar.addfile(info, io.BytesIO(data))
    files = {archive_name: stream.getvalue(), "install.sh": installer}
    metadata = metadata_for(version, target, allow_script_fixture, data, files)
    seal(metadata, files)
    if output.is_symlink():
        raise ValueError("Output directory must not be a symlink")
    output.mkdir(parents=True, exist_ok=True)
    if any((output / name).exists() or (output / name).is_symlink() for name in files):
        raise ValueError("Refusing to overwrite existing release artifacts; use a fresh output directory")
    for name, content in files.items():
        path = output / name
        with path.open("xb") as handle:
            handle.write(content)
        path.chmod(0o755 if name == "install.sh" else 0o644)
    return metadata


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--version", required=True)
    parser.add_argument("--target", default="linux-x86_64")
    parser.add_argument("--output", type=Path, default=Path("artifacts/release"))
    parser.add_argument("--allow-script-fixture", action="store_true", help="Testing only: accept a synthetic shell executable; metadata marks fixture_only=true")
    args = parser.parse_args()
    try:
        result = package(args.binary, args.version, args.target, args.output, allow_script_fixture=args.allow_script_fixture)
    except (OSError, ValueError, tarfile.TarError, subprocess.SubprocessError) as exc:
        print(f"Release packaging failed: {exc}", file=sys.stderr)
        return 1
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

