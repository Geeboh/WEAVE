#!/usr/bin/env python3
"""Read-only development prerequisite check. Does not install or repair anything."""
import importlib.metadata
import json
import platform
import shutil
import subprocess
import sys
from pathlib import Path

def main():
    tools = {}
    for name in ["git", "cargo", "rustc", "node", "npm"]:
        exe = shutil.which(name)
        version = None
        if exe:
            try:
                value = subprocess.run([exe, "--version"], capture_output=True, text=True, timeout=10, check=False)
                version = value.stdout.strip().splitlines()[0] if value.stdout.strip() else "unknown"
            except (OSError, subprocess.TimeoutExpired):
                version = "unavailable"
        tools[name] = {"available": bool(exe), "version": version}
    try:
        schema_version = importlib.metadata.version("jsonschema")
    except importlib.metadata.PackageNotFoundError:
        schema_version = None
    python_ok = sys.version_info >= (3, 11)
    result = {"scope": "bootstrap development prerequisites, not production health", "python": platform.python_version(), "python_ok": python_ok, "jsonschema": schema_version, "tools": tools, "pack_validation_ready": python_ok and schema_version is not None, "rust_validation_ready": tools["cargo"]["available"] and tools["rustc"]["available"], "product_services": "not implemented", "next": "Read START_HERE.md. Missing toolchains leave associated checks pending, never passed."}
    print(json.dumps(result, indent=2))
    return 0 if result["pack_validation_ready"] else 1

if __name__ == "__main__":
    raise SystemExit(main())
