# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Reproduce the fixed 10-way evaluation. No training. See docs/QA.md."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from urllib.request import urlopen

SETS = [
    "RUSpellRU/train",
    "MultidomainGold/reviews/test",
    "MultidomainGold/social_media/test",
    "GitHubTypoCorpusRu/test",
    "RUSpellRU/test",
    "MultidomainGold/news/test",
    "MultidomainGold/web/test",
    "MultidomainGold/literature/test",
    "MultidomainGold/subtitles/test",
    "MultidomainGold/strategic_documents/test",
]
BASE = "https://huggingface.co/datasets/ai-forever/spellcheck_benchmark/resolve/main/data/"
if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument("--folder", type=Path, default=Path("release/Q9"))
    p.add_argument("--cache", type=Path, default=Path("target/benchmark"))
    p.add_argument("--medical",action="store_true",help="separate domain, do not mix into the main score")
    args = p.parse_args()
    inputs, gold = [], []
    for name in (["MedSpellchecker/test"] if args.medical else SETS):
        file = args.cache / (name+".json")
        if not file.exists():
            file.parent.mkdir(parents=True,exist_ok=True)
            with urlopen(BASE+name+".json",timeout=60) as response:
                content = response.read().decode("utf-8-sig")
            rows = [json.loads(row) for row in content.splitlines() if row.strip()]
            file.write_text(content, encoding="utf-8")
        else:
            rows = [json.loads(row) for row in file.read_text(encoding="utf-8-sig").splitlines() if row.strip()]
        print(name,len(rows),flush=True)
        for row in rows:
            inputs.append(" ".join(row["source"].splitlines()))
            gold.append(" ".join(row["correction"].splitlines()))

    with tempfile.TemporaryDirectory() as d:
        paths = [Path(d)/name for name in ("source.txt","gold.txt")]
        for path, rows in zip(paths,(inputs,gold)):
            path.write_text("\n".join(rows)+"\n",encoding="utf-8")
        result = subprocess.run([sys.executable, Path(__file__).with_name("evaluate.py"),
                                 args.folder/"q9_native.dll", args.folder/"data", *paths, "--sweep"],
                                check=True, capture_output=True, text=True)
        print(result.stdout)
        expected = "compared=12331 errors=628 " if args.medical else "compared=119620 errors=5826 "
        if not result.stdout.startswith(expected):
            sys.exit("Dataset changed. Do not compare directly with 0.11.0.")
