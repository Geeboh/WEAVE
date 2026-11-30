#!/usr/bin/env python3
"""Inspect JSONL diagnostics inside a ZIP without extracting or executing files."""
import argparse
import json
import zipfile
from pathlib import Path
from diagnostics_lib import inspect_bundle

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--compare", type=Path, help="Compare aggregate counts with an earlier bundle")
    args = parser.parse_args()
    try:
        result = inspect_bundle(args.bundle)
        if args.compare:
            baseline = inspect_bundle(args.compare)
            result["comparison"] = {"events_delta": result["events"] - baseline["events"], "malformed_delta": result["malformed_records"] - baseline["malformed_records"], "note": "Count differences are observations; they do not establish a regression or improvement."}
        print(json.dumps({"result": "INSPECTED", **result}, indent=2))
        return 0
    except (OSError, ValueError, RuntimeError, NotImplementedError, zipfile.BadZipFile) as exc:
        print(json.dumps({"result": "REJECTED", "error": str(exc), "extracted_files": 0}))
        return 1

if __name__ == "__main__":
    raise SystemExit(main())
