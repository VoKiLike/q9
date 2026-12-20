# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Create independent synthetic typo pairs + counterexamples. No SAGE data."""
from pathlib import Path
from collections import Counter, defaultdict
from build_dict import ALPHABET, POS, valid
import random, math, argparse
from wordfreq import get_frequency_dict


data = Path('data')
parser = argparse.ArgumentParser()
parser.add_argument("--seed", type=int, default=925)
parser.add_argument("--targets", type=int, default=705000)
args = parser.parse_args()
rng = random.Random(args.seed)
rows = [(w,int(n)) for line in (data/'training_words.tsv').read_text(encoding='utf8').splitlines()
        for w,n in [line.split()] if 4<=len(w)<=20]
freq = dict(rows)
alphabet = ALPHABET
loc = {c:(2*x+y,2*y) for y,row in enumerate(('йцукенгшщзхъ','фывапролджэ','ячсмитьбю'))
       for x,c in enumerate(row)}
loc['ё'] = (0,-1)
near = {c:[d for d,(u,v) in loc.items() if d!=c and
           max(abs(x-u),abs(y-v))<=2 and abs(x-u)+abs(y-v)<=3]
        for c,(x,y) in loc.items()}
sound = ['ао','ие','яе','яи','юу','еэ','шщ','жш','жз','зс','дт','пб','вф','гк','ыи','ьъ','чш','щч','йи','оё']
grams = Counter()
for word in freq:
    padded = '_'+word+'_'
    for i in range(len(word)):
        grams[padded[i:i+3]]+=1
# Clipped log-count of each trigram, one byte, boundary id 33.
(data/'trigrams.bin').write_bytes(bytes(min(255,round(24*math.log(1+grams[a+b+c])))
    for a in alphabet+'_' for b in alphabet+'_' for c in alphabet+'_'))

def mutate(word):
    i=rng.randrange(len(word))
    p,c,s=word[:i],word[i],word[i+1:]
    mode=rng.randrange(21)
    if mode<=1 and s: return p+s[0]+c+s[1:]
    if mode<=3: return p+s
    if mode==4: return p+c+c+s
    if mode==5: return p+rng.choice(near[c])+c+s
    if mode==6: return p+rng.choice(alphabet)+s
    if mode<=8: return p+rng.choice(near[c])+s
    # Recurrent Russian spelling confusions and consonant clusters.
    if mode>=9 and word.endswith(('тся','ться')):
        return word[:-2]+'ься' if word.endswith('тся') else word[:-3]+'ся'
    if mode in (10,12,13):
        for j in range(len(word)-1):
            if word[j]==word[j+1]:return word[:j]+word[j+1:]
        if c not in 'аоуыэиеёюяйьъ':return p+c+c+s
    if mode==11 and s: return p+rng.choice(near[c])+c+s
    ops=[]
    for j,ch in enumerate(word):
        for pair in sound:
            if ch in pair: ops.append(word[:j]+pair.replace(ch,'')+word[j+1:])
        if ch in 'ъьй' or (j and ch==word[j-1]): ops.append(word[:j]+word[j+1:])
    if word.endswith('тся'): ops.extend([word[:-2]+'ься']*6)
    if word.endswith('ться'): ops.extend([word[:-3]+'ся']*6)
    return rng.choice(ops) if ops else p+s

def drops(w):
    for j in range(len(w)):
        yield w[:j]+w[j+1:]

index=defaultdict(list)
for w in freq:
    for s in drops(w): index[s].append(w)

def candidates(w):
    hits=set(index.get(w,()))
    for i,s in enumerate(drops(w)):
        if s in freq: hits.add(s)
        for t in index.get(s,()):
            if t[:i]==w[:i] and t[i+1:]==w[i+1:]: hits.add(t)
        if i+1<len(w):
            t=w[:i]+w[i+1]+w[i]+w[i+2:]
            if t in freq:hits.add(t)
    hits.discard(w)
    return sorted(hits,key=lambda w:(-freq[w],w))[:6]

# Downsample the very common forms without discarding the long tail.
targets = rng.choices(list(freq),[min(n,30000)**.46 for n in freq.values()],k=args.targets)
positives = negatives = 0
with (data/'pairs.tsv').open('w',encoding='utf8') as out:
    for w in targets:
        t=mutate(w)
        if len(t)<4 or t in freq: continue
        print(t,w,freq[w],1,file=out)
        positives+=1
        for other in candidates(t):
            if other!=w:
                print(t,other,freq[other],0,file=out)
                negatives+=1
    # Similar but different low-frequency words and names should be left intact.
    with (data/'ru_full.txt').open(encoding='utf8') as f:
        for line in f:
            p=line.split()
            if len(p)!=2: continue
            t,n=p
            if int(n)<1: break
            if t in freq or not valid(t,4,20):continue
            for other in candidates(t)[:2]:
                print(t,other,freq[other],0,file=out)
                negatives+=1
    # Hard negatives: rare genuine-looking strings absent from the candidate
    # table (technical terms, loanwords, names). Ignore gross frequency gaps.
    modern=get_frequency_dict("ru")
    for t,p in modern.items():
        if t in freq or not valid(t,4,20):continue
        for other in candidates(t)[:3]:
            if modern.get(other,0) < p*80:
                print(t,other,freq[other],0,file=out)
                negatives+=1
print(positives,negatives)
