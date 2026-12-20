# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Convert SAGE JSONL pairs to the two aligned UTF-8 files used by evaluate.py."""
import argparse
import json
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("jsonl", type=Path)
path = parser.parse_args().jsonl
pairs = [json.loads(row) for row in path.read_text(encoding="utf-8-sig").splitlines() if row.strip()]
for field in ("source", "correction"):
    rows = [" ".join(pair[field].splitlines()) for pair in pairs]
    path.with_name(path.stem + "-" + field + ".txt").write_text("\n".join(rows) + "\n", encoding="utf-8")
print(path.stem, len(pairs))
