# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Warm-start the 625 original parameters. Keep the validation spelling split intact."""
import numpy as np
from pathlib import Path
import zlib, hashlib, argparse
import torch
from torch import nn
from train_gate import load,export
parser = argparse.ArgumentParser()
parser.add_argument("--larger-pairs", action="store_true", help="Q9 1.0 experimental warm start")
larger = parser.parse_args().larger_pairs
torch.manual_seed(932)
torch.set_num_threads(4)
old=Path('data/ranker.bin').read_bytes()
assert hashlib.sha256(old).hexdigest()==('9a7276f7b3125a772934034dd549a668848997d047dd16cda961e3c8aa53cdc0' if larger else 'f3898dcbd819ef19aa86f776b6c7c6564d1c3499609d70c0d482cab7aefd56b3')
w=torch.from_numpy(np.frombuffer(old,dtype='<f4').copy())
net=nn.Sequential(nn.Linear(24,24),nn.ReLU(),nn.Linear(24,1))
torch.nn.utils.vector_to_parameters(w,net.parameters())
rows,x,y=load("target/gate/rows.out")
reserved={r[1].lower().replace('ё','е') for r in rows if int(r[0])>=5}
use=torch.tensor([int(r[0])<5 and r[1].lower().replace('ё','е') not in reserved
                  and zlib.crc32(r[1].lower().encode())%20!=0 for r in rows])
dev=torch.tensor([int(r[0]) in [7,8] for r in rows])
live=torch.column_stack((x[use,:24],y[use]))
pairs=torch.from_numpy(np.fromfile("data/pairs.f32",dtype="<f4").reshape(-1,25))
with open("data/pairs.tsv","rb") as f:
    hold=torch.tensor([zlib.crc32(l.split()[0])%20==0 for l in f])
val=pairs[hold]
train=torch.cat((pairs[~hold],live.repeat(280 if larger else 180,1)))
opt=torch.optim.AdamW(net.parameters(),lr=.00035 if larger else .001,weight_decay=.002)
print('extra real rows',len(live),'replay',len(train))
def report(epoch):
    with torch.no_grad():
        out=net(x[dev,:24]).flatten()
        loss=nn.functional.binary_cross_entropy_with_logits(out,y[dev])
        print(epoch,"real dev BCE",round(float(loss),5),"synthetic validation",round(((net(val[:,:24]).flatten()>0)==val[:,24]).float().mean().item(),5))
report(0)
for epoch in range(1,9):
    for ix in torch.randperm(len(train)).split(8192):
        chunk=train[ix]
        loss=nn.functional.binary_cross_entropy_with_logits(net(chunk[:,:24]).flatten(),chunk[:,24])
        opt.zero_grad()
        loss.backward()
        opt.step()
    report(epoch)
    export(net,"target/gate/adapt-%d.bin"%epoch)
