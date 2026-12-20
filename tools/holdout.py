# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Fresh synthetic check. Use only after freezing a candidate. Never distribute sentences."""
import bz2, random, re, sys, tempfile, subprocess
from pathlib import Path
rng=random.Random(938251)
rx=re.compile('[А-Яа-яЁё]{4,24}')
skip={line.split('\t')[2].strip().lower() for line in bz2.open('data/rus_CC0.tsv.bz2','rt',encoding='utf8')}
source=[]; gold=[]
# Fresh draw from the later rows. The rejected experimental S1 may have seen some of them.
with bz2.open('data/ru_detailed.tsv.bz2','rt',encoding='utf8') as f:
    for i,line in enumerate(f):
        if i<300000 or rng.random()>.035:continue
        text=line.split('\t')[2].strip()
        if text.lower() in skip:continue
        skip.add(text.lower())
        candidates=[m for m in rx.finditer(text) if m[0].islower() and len(m[0])>=5]
        if not candidates:continue
        m=rng.choice(candidates)
        w=m[0]
        j=rng.randrange(len(w)-1)
        options=[w[:j]+w[j+1:],w[:j]+w[j+1]+w[j]+w[j+2:],w[:j]+w[j]+w[j:],w[:j]+rng.choice("абвгдеёжзийклмнопрстуфхцчшщъыьэюя")+w[j+1:]]
        typo=rng.choice(options)
        if typo==w:continue
        source.extend((text,text[:m.start()]+typo+text[m.end():]))
        gold.extend((text,text))
        if len(gold)>=4000:break
print("sentences",len(gold)//2,flush=True)
assert len(gold)==4000
with tempfile.TemporaryDirectory() as d:
    for name,rows in [('source',source),('gold',gold)]:
        (Path(d)/name).write_text('\n'.join(rows)+'\n',encoding='utf8')
    for folder in sys.argv[1:]:
        p=Path(folder)
        print(folder,flush=True)
        subprocess.run([sys.executable,'tools/evaluate.py',p/'q9_native.dll',p/'data',Path(d)/'source',Path(d)/'gold'],check=True)
