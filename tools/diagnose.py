# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Replay the regression set, keep per-document changes for a paired comparison."""
import argparse, ctypes as C, re, json
from pathlib import Path
from difflib import SequenceMatcher
from collections import Counter
import numpy as np

def compare(previous, results):
    changes=Counter()
    docs={}
    for left,right in zip(previous,results,strict=True):
        assert left[:4]==right[:4]
        a,b=left[4],right[4]
        changes[a,b]+=1
        d=docs.setdefault(left[0],np.zeros(3))
        for sign,t in ((-1,a),(1,b)):
            if t in "HWF":d["HWF".index(t)]+=sign
    print(changes)
    x=np.array(list(docs.values()))
    rng=np.random.default_rng(451)
    stats=np.stack([x[rng.integers(len(x),size=len(x))].sum(axis=0) for _ in range(2000)])
    print("Paired bootstrap 95% delta H W F W+F",np.percentile(np.column_stack((stats,stats[:,1]+stats[:,2])),[2.5,97.5],axis=0))

def main():
    p=argparse.ArgumentParser()
    p.add_argument("folder",type=Path)
    p.add_argument("report",type=Path)
    p.add_argument("--previous",type=Path)
    p.add_argument("--cache",type=Path,default=Path("target/benchmark"))
    args=p.parse_args()
    dll=C.CDLL(str((args.folder/"q9_native.dll").resolve()))
    def units(t):return len(t.encode("utf-16-le"))//2
    path=str((args.folder/"data").resolve())
    assert dll.q9_init(path,units(path))>0
    buf=C.create_unicode_buffer(64)
    results=[]
    rx=re.compile('[А-Яа-яЁё]+')
    from benchmark_q9 import SETS
    for name in SETS:
        count=Counter()
        for i,line in enumerate((args.cache/(name+".json")).read_text(encoding="utf-8-sig").splitlines()):
            if not line.strip():continue
            row=json.loads(line)
            raw=" ".join(row['source'].splitlines())
            src=list(rx.finditer(raw))
            tgt=rx.findall(row['correction'].lower())
            for op,j,h,k,l in SequenceMatcher(None,[m[0].lower() for m in src],tgt,autojunk=False).get_opcodes():
                if h-j!=l-k:continue
                for m,w in zip(src[j:h],tgt[k:l]):
                    a=m[0]
                    if len(a)<4:continue
                    ctx=raw[:m.start()][-100:]
                    score=dll.q9_predict(ctx+a,units(ctx+a),len(a),5,buf,len(buf))
                    b=buf.value.lower() if score else a.lower()
                    bad=w!=a.lower()
                    t=("H" if b==w else "W" if bad else "F") if b!=a.lower() and score>=9700 else ("M" if bad else "K")
                    count[t]+=1
                    results.append((name+":"+str(i),m.start(),a,w,t,b,score,ctx[-24:]))
        print(name,dict(count),flush=True)
    with args.report.open("w",encoding="utf8") as f:
        for x in results:print(json.dumps(x,ensure_ascii=False),file=f)
    if args.previous:
        compare([tuple(json.loads(x)) for x in args.previous.read_text(encoding="utf8").splitlines()],results)

if __name__=="__main__":main()
