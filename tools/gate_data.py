# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Create independent training rows for the decision layer. No test labels used."""
import bz2, hashlib, json, re, zlib
from pathlib import Path
from difflib import SequenceMatcher
from collections import Counter

DATA=Path("data")
OUT=Path("target/gate")
OUT.mkdir(parents=True,exist_ok=True)
multi=DATA/"multi-train.json"
assert hashlib.sha256(multi.read_bytes()).hexdigest()=="e9317ef8b96b050df7dc9b6d40c921aca498b7cf6e41727fcbb21683baabe7c5"
rx=re.compile('[А-Яа-яЁё]+')
def norm(s):return ' '.join(s.lower().split())
excluded=set()
# Only source documents are used for the duplicate check.
for path in sorted(Path("target/benchmark").rglob("*.json")):
    excluded.update(norm(json.loads(l)['source']) for l in path.read_text(encoding="utf-8-sig").splitlines() if l.strip())
assert len(excluded)>9000,"fill target/benchmark using benchmark_q9.py first"
def documents():
    for line in multi.read_text(encoding="utf-8-sig").splitlines():
        obj=json.loads(line)
        yield obj["source"],obj["correction"],obj["domain"]
    for line in bz2.open(DATA/"rus_CC0.tsv.bz2",'rt',encoding='utf8'):
        sent=line.split('\t')[2].strip()
        yield sent,sent,"cc0"
stats=Counter()
seen=set()
with (OUT/"rows.tsv").open('w',encoding='utf8') as f:
    for source,gold,domain in documents():
        doc=norm(source)
        if doc in excluded or doc in seen:
            stats['skip']+=1
            continue
        seen.add(doc)
        split=zlib.crc32(doc.encode())%10
        words=list(rx.finditer(source))
        edits=rx.findall(gold.lower())
        for op,i,j,k,l in SequenceMatcher(None,[m[0].lower() for m in words],edits,autojunk=False).get_opcodes():
            if j-i!=l-k:continue
            for m,w in zip(words[i:j],edits[k:l]):
                a=m[0]
                if not 4<=len(a)<=25:continue
                ctx=''.join(c if c.isprintable() else ' ' for c in source[:m.start()][-80:])
                stats[domain]+=1
                print(split,a,w,ctx,sep='\t',file=f)
print(stats)
