# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Distill frequent unambiguous spelling variants. No reference/test input."""
import collections, math, re, struct
from pathlib import Path
from wordfreq import get_frequency_dict
from pymorphy3 import MorphAnalyzer
from build_dict import valid

def fold(w):
    # Approximate pronunciations, deliberately restricted to candidate retrieval.
    w=w.replace("ё","е").replace("сч","щ").replace("зч","щ")
    w=w.replace("тся","ца").replace("ться","ца").replace("дц","ц")
    w=w.replace("тс","ц").replace("стн","сн").replace("здн","зн").replace("вств","ств")
    w=w.replace("чн","шн").replace("чт","шт").replace("гд","д").replace("чн","шн")
    w=w.translate(str.maketrans("оияэбвгджз","аеиепфктшс","ьъй"))
    return re.sub(r'(.)\1+',r'\1',w)

data=Path("data")
freq={w:round(p*1e9) for w,p in get_frequency_dict("ru").items() if valid(w,4,22)}
modern=freq.copy()
with open(data/"ru_full.txt",encoding="utf-8") as f:
    for s in f:
        pair=s.split()
        if len(pair)==2 and pair[1].isdigit() and int(pair[1])>=2 and valid(pair[0],4,22):
            freq.setdefault(pair[0],0)
raw={l.strip() for l in open(data/"russian.txt",encoding="cp1251") if l.strip() in freq}
morph={l.strip() for l in open(data/"morph.txt",encoding="utf8") if l.strip() in freq}
groups=collections.defaultdict(list)
for w,n in modern.items():
    if w in morph and n>=250 and "ё" not in w:
        groups[fold(w)].append(w)
for g in groups.values():g.sort(key=lambda t:(-modern[t],t))

seen=collections.Counter()
truth=collections.defaultdict(set)
for line in Path('target/gate/rows.tsv').read_text(encoding="utf8").splitlines():
    split,a,b,_=line.split('\t',3)
    if int(split)>=7:continue
    a=a.lower()
    if a==b:seen[a]+=1
    else:truth[a].add(b)
# The correction input can be a valid rare form missing from both frequency sources.
# Check every supervised input against the full morphological file.
supervised=set(truth)
known_inputs={s.strip() for s in open(data/"morph.txt",encoding="utf8") if s.strip() in supervised}
result={}
def put(a,b,mode):
    if re.search(r'(.)\1\1',a) or a[:1]*2==a[:2] or 'ё' in a: return
    if a!=b and valid(a,4,22) and valid(b,4,22):
        result[a]=(b,mode)
# Orthographic equivalents from a frequency list, never rewrite a regular paradigm.
for a,n in freq.items():
    if a in morph or len(a)<5 or a in seen:continue
    g=groups.get(fold(a))
    if not g:continue
    b=g[0]
    # Require shared flanks and a single local sound or doubled letter.
    if b[:2]!=a[:2] or b[-1]!=a[-1] or len(b)<5:continue
    i=next((i for i,(l,r) in enumerate(zip(a,b)) if l!=r),min(len(a),len(b)))
    if a[i+1:]!=b[i+1:] and a[i:]!=b[i+1:] and a[i+1:]!=b[i:]:continue
    if b.endswith(('ов','ев','ова','ева','ский','ская','ина','ич')):continue
    if freq[b]<max(1000,n*60) or len(g)>1 and freq[b]<freq[g[1]]*10:continue
    put(a,b,1)
# Distinct colloquial forms explicitly labelled in OpenCorpora. Keep ambiguous
# paradigms, case, person and number intact.
analyzer=MorphAnalyzer()
tags={'Infr','Dist'}
for w in sorted(morph):
    if modern.get(w,0)<30:continue
    ps=analyzer.parse(w)
    if not all(p.tag.grammemes & tags for p in ps):continue
    if ps[0].tag.POS not in ('ADVB','PRCL','GRND') or 'Patr' in ps[0].tag:continue
    forms={q.word.replace('ё','е') for p in ps for q in p.lexeme
           if q.tag.grammemes==p.tag.grammemes-tags}
    if len(forms)==1:
        target=forms.pop()
        if freq.get(target,0)>=max(1000,10*freq[w]):put(w,target,2)
for a,choices in truth.items():
    if len(choices)!=1 or a in known_inputs or a in seen:continue
    if not any(ch in "аоуыеэяиюё" for ch in a):continue
    b=next(iter(choices))
    if b not in morph or freq.get(b,0)<max(140,12*freq.get(a,0)):continue
    if a[:1]!=b[:1] and a[1:]!=b[1:]:continue
    if abs(len(a)-len(b))>2 or (len(a)<5 and freq.get(b,0)<10000):continue
    if len(a)>4:
        from difflib import SequenceMatcher
        if SequenceMatcher(None,a,b).ratio() < 0.68:continue
    put(a,b,3)
# Distinguish vernacular nouns and names from typos when the training
# annotators consistently kept a form and there is no clean paradigm.
for a,count in seen.items():
    if a in morph or a in raw or a in truth or not valid(a,4,22):continue
    if count>=2:result[a]=(a,0)
print(collections.Counter(m for b,m in result.values()))
# Variable-length sorted UTF-8 records, plus a little-endian offset directory.
items=bytearray()
offsets=[]
for a,(b,mode) in sorted(result.items()):
    offsets.append(len(items))
    items+=bytes([mode,len(a.encode())])+a.encode()+b.encode()
offsets.append(len(items))
(data/'variants.bin').write_bytes(struct.pack('<I',len(result))+struct.pack('<%dI'%len(offsets),*offsets)+items)
with open("target/gate/variant-preview.tsv","w",encoding="utf8") as f:
    for a,(b,mode) in sorted(result.items()):
        print(a,b,mode,sep='\t',file=f)
