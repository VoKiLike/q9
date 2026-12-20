# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Reproducible lexicon and sentence preprocessing. See docs/DATA.md."""
import argparse
import bz2
from pathlib import Path
import re
import struct
import math
from wordfreq import get_frequency_dict
from build_dict import varint, POS, valid

parser = argparse.ArgumentParser()
parser.add_argument("--training", action="store_true", help="Use the training shortlist, keep the deployed dictionary intact")
training = parser.parse_args().training
data = Path('data')
# Short sentences also matter in chat. Group into context-sized rows.
rows, row = [], ''
for line in bz2.open(data/'rus_CC0.tsv.bz2', 'rt', encoding='utf8'):
    sentence = line.split('\t')[2].strip()
    if not re.search('[а-яё]',sentence): continue
    row = (row+' '+sentence).strip()
    if len(row) >= 55:
        rows.append(row)
        row = ''
(data/'training.txt').write_text('\n'.join(rows), encoding='utf8')
print(len(rows), 'rows')

def key(w):
    return bytes(POS[c] for c in w)

# A minimal acyclic automaton accepts the long tail without a String per form.
known = set()
with (data/'russian.txt').open(encoding='cp1251') as f:
    for s in f:
        w = s.strip().lower()
        if valid(w, 2, 24):
            known.add(w)
# Include inflected forms and names even when they are rare in subtitles.
known.update((data/'morph.txt').read_text(encoding="utf-8").splitlines())
active = {}
with (data/'ru_full.txt').open(encoding='utf8') as f:
    for s in f:
        pair = s.strip().split()
        if len(pair) != 2 or not pair[1].isdigit(): continue
        w, n = pair
        if int(n) < 9: break
        if valid(w,2,24) and (w in known or int(n) >= 400):
            active[w] = int(n)
# Use independent frequencies for modern vocabulary outside subtitles.
# Only add morphological targets. Other well attested words can block edits.
modern = {w:round(p*1e9) for w,p in get_frequency_dict("ru").items() if valid(w,4,24)}
for w,n in modern.items():
    if w in known and n>=500:
        active[w]=max(active.get(w,0),round(n*0.055))

# A non-dictionary form that is actually common (names, jargon, loans)
# should only be eligible if a much more frequent neighbour exists.
from collections import defaultdict
deletions=defaultdict(list)
for w in active:
    if w not in known: continue
    for i in range(len(w)):
        deletions[w[:i]+w[i+1:]].append(w)
def has_strong_neighbour(w, minimum):
    def strong(x):
        return modern.get(x,0)>=minimum and x in active and x in known
    if any(strong(x) for x in deletions.get(w,())):return True
    for i in range(len(w)):
        cut=w[:i]+w[i+1:]
        if strong(cut):return True
        if i+1<len(w) and strong(w[:i]+w[i+1]+w[i]+w[i+2:]):return True
        for other in deletions.get(cut,()):
            if strong(other) and w[:i]==other[:i] and w[i+1:]==other[i+1:]:return True
    return False

protected=set()
for w,n in modern.items():
    if w in known:continue
    if not has_strong_neighbour(w,n*(14 if training else 35)):
        protected.add(w)
    else:
        active.pop(w,None)
# Additional rare candidates for correction only. Keep the completion frequencies.
if not training:
    for w,n in modern.items():
        if w in known and n>=120:
            active.setdefault(w, 6)
# Store a byte of independent spelling evidence alongside each active word.
# 0 = not a morphological target, 1 = no frequency, otherwise 12 * ln(count).
prior = {w:(min(255,1+round(math.log1p(modern.get(w,0))*12)) if w in known else 0)
         for w in active}
known.update(protected)
del deletions, protected, modern

for w in 'клавиатура раскладка подсказка браузер сообщение приложение программа настройки уведомление обновление проект разработчик телеграм интернет сайт компьютер ноутбук документ презентация университет спасибо пожалуйста здравствуйте привет'.split():
    active[w] = max(active.get(w,0), 300)
for w in 'превет приветт спасиба пожалуста севодня сечас здравстуйте привте спасбо здраствуйте здраствуй пожайлуста извени извените канешно'.split():
    active.pop(w,None)
    known.discard(w)
# Unpacked candidate counts, consumed only by the training tool.
if training:
    (data/"training_words.tsv").write_text("".join(f"{w} {n}\n" for w,n in active.items()),encoding="utf8")
    raise SystemExit(0)
out = bytearray(b'MSW3') + struct.pack('<I', len(active))
for w in sorted(active,key=key):
    word = w.encode()
    out += varint(active[w])+bytes([prior.get(w,1),len(word)])+word

# State = [terminal bit | outdegree, (symbol, uint24 absolute child offset)*].
tail = bytearray()
intern = {}
def emit(final, edges):
    block = bytes([(128 if final else 0)+len(edges)]) + b''.join(
        bytes([c])+offset.to_bytes(3,'little') for c,offset in edges)
    if block not in intern:
        intern[block] = len(tail)
        tail.extend(block)
    return intern[block]

def trie(words):
    final, edges, i = False, [], 0
    while i < len(words):
        if not words[i]:
            final, i = True, i+1
            continue
        c, j = words[i][0], i+1
        while j<len(words) and words[j][0]==c: j+=1
        edges.append((c,trie([w[1:] for w in words[i:j]])))
        i = j
    return emit(final,edges)
rest = known.difference(active)
root = trie(sorted(map(key,rest)))
out += struct.pack('<II',len(rest),root)+tail
(data/'words.bin').write_bytes(out)
print(len(active),'ranked,',len(rest),'protected,',len(out),'bytes')
