# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Replay word-aligned Russian examples through the actual Windows DLL."""
import argparse, ctypes as C, re, statistics, time
from pathlib import Path
from difflib import SequenceMatcher

p=argparse.ArgumentParser()
p.add_argument('dll',type=Path)
p.add_argument('data',type=Path)
p.add_argument('source',type=Path)
p.add_argument('gold',type=Path)
p.add_argument('--threshold',type=int,default=9700)
p.add_argument('--sweep',action="store_true",help="also report other thresholds without rerunning the model")
a=p.parse_args()
counts={cut:[0,0,0] for cut in (9000,9500,9700,9750,9800,9850,9900,9930,9950,9970,9980,9990,9993,9995,9999,10000)} if a.sweep else {}
dll=C.CDLL(str(a.dll.resolve()))
def units(t): return len(t.encode('utf-16-le'))//2
path=str(a.data.resolve())
assert dll.q9_init(path,units(path))>0
buf=C.create_unicode_buffer(64)
times=[]
def predict(context, word, flags):
    t=(context[-100:]+word)
    start=time.perf_counter_ns()
    v=dll.q9_predict(t,units(t),len(word),flags,buf,len(buf))
    times.append((time.perf_counter_ns()-start)/1e6)
    return v,buf.value if v else word
rx=re.compile('[А-Яа-яЁё]+')
n=bad=hit=err=false=complete=offers=savings=total=0
for raw,gold in zip(a.source.read_text(encoding="utf-8-sig").splitlines(),a.gold.read_text(encoding="utf-8-sig").splitlines(),strict=True):
    src=list(rx.finditer(raw))
    src_words=[m[0].lower() for m in src]
    tgt=rx.findall(gold.lower())
    for op,i,j,k,l in SequenceMatcher(None,src_words,tgt,autojunk=False).get_opcodes():
        if j-i!=l-k: continue
        for match,w in zip(src[i:j],tgt[k:l]):
            word=match[0]
            if len(word)<4: continue
            ctx=raw[:match.start()]
            n+=1
            v,out=predict(ctx,word,5)
            r=(out if v>=a.threshold else word).lower()
            wrong=w!=word.lower()
            bad+=wrong
            if v>0 and counts and out.lower()!=word.lower():
                idx=0 if out.lower()==w else 1 if wrong else 2
                for cut,totals in counts.items():
                    if v>=cut:totals[idx]+=1
            if r!=word.lower():
                if r==w: hit+=1
                elif wrong: err+=1
                else: false+=1
            if not wrong and len(w)>=6 and total<500:
                total+=1
                prefix=word[:4]
                _,candidate=predict(ctx,prefix,2)
                if candidate!=prefix:
                    offers+=1
                    complete+=candidate.lower()==w
                    savings+=len(word)-5 if candidate.lower()==w else -2
print(f'compared={n} errors={bad} corrected={hit} wrong_target={err} false_positives={false} precision={hit/max(1,hit+err+false):.3f} recall={hit/max(1,bad):.3f}')
print(f'4-letter prefix: tests={total} offers={offers} correct={complete} net_keys={savings}')
print('all calls ms: p50=%.3f p95=%.3f p99=%.3f max=%.3f'%(statistics.median(times),statistics.quantiles(times,n=100)[94],statistics.quantiles(times,n=100)[98],max(times)))
for cut,(correct,wrong,extra) in counts.items():
    print(f'{cut:5} correct={correct} wrong={wrong} false={extra} precision={correct/max(1,correct+wrong+extra):.4f} recall={correct/max(1,bad):.4f}')
