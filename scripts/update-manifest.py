#!/usr/bin/env python3
"""Intentionally record a new source-file manifest after reviewing changes."""
import argparse
import json
from pathlib import Path
from packlib import manifest_for

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    args = parser.parse_args()
    root = args.root.resolve()
    manifest = manifest_for(root)
    target = root / "bootstrap/manifest.json"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"result": "written", "files": len(manifest["files"]), "path": str(target)}))
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
