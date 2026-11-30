#!/usr/bin/env python3
"""Verify bootstrap contents without changing files or fetching dependencies."""
import argparse
import json
from pathlib import Path
from packlib import validate_pack

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    args = parser.parse_args()
    result = validate_pack(args.root)
    print(json.dumps(result, indent=2))
    return 0 if result["result"] == "PASS" else 1

if __name__ == "__main__":
    raise SystemExit(main())
