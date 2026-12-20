# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Deterministic sample of longer and shorter Russian Tatoeba sentences."""
import bz2, random, re
from collections import Counter
from pathlib import Path
src=Path('data/ru_detailed.tsv.bz2')
rows={}
with bz2.open(src,'rt',encoding='utf8') as stream:
    for line in stream:
        i,lang,s,owner,*_=line.rstrip('\n').split('\t')
        if lang!='rus' or owner in ('','\\N') or not (10<=len(s)<=150): continue
        if 'том' in s.lower() or re.search('[a-zA-Z@]|[0-9]{5}',s): continue
        if len(re.findall('[А-Яа-яЁё]',s))<0.7*len(s): continue
        rows.setdefault(s.lower(),(i,s,owner))
sample=random.Random(91).sample(list(rows.values()),min(260000,len(rows)))
contributors=Counter()
lines=[]
row=''
for i,s,name in sample:
    row=(row+' '+s).strip()
    contributors[name]+=1
    if len(row)>=55:
        lines.append(row)
        row=''
Path('data/expanded.txt').write_text('\n'.join(lines),encoding='utf8')
Path('data/credits.txt').write_text('Tatoeba https://tatoeba.org/ CC BY 2.0 FR https://creativecommons.org/licenses/by/2.0/fr/\nRussian sentences filtered and grouped for language model training. Contributors:\n'+'\n'.join(sorted(contributors)),encoding='utf8')
print(len(sample),len(lines),len(contributors))
