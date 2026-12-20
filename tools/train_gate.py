# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Train an offline second opinion from Штрих-1 predictions on separate documents."""
from pathlib import Path
import zlib
import numpy as np
import torch
from torch import nn

def load(name):
    rows=[s.split() for s in Path(name).read_text(encoding="utf-8").splitlines()]
    x=torch.tensor([[float(v) for v in row[5:]] for row in rows])
    y=torch.tensor([float(row[2]==row[3]) for row in rows])
    return rows,x,y

def train(x,y,hidden,seed):
    torch.manual_seed(seed)
    net=(nn.Sequential(nn.Linear(32,hidden),nn.ReLU(),nn.Linear(hidden,1))
         if hidden else nn.Sequential(nn.Linear(32,1)))
    opt=torch.optim.AdamW(net.parameters(),lr=.025,weight_decay=.08)
    for _ in range(150):
        opt.zero_grad()
        loss=nn.functional.binary_cross_entropy_with_logits(net(x).flatten(),y)
        loss.backward()
        opt.step()
    return net

def export(net,path):
    w=np.concatenate([p.detach().numpy().flatten() for p in net.parameters()]).astype('<f4')
    assert np.isfinite(w).all()
    Path(path).write_bytes(w.tobytes())

if __name__=="__main__":
    torch.set_num_threads(1)
    rows,x,y=load("target/gate/rows.out")
    split=torch.tensor([int(row[0]) for row in rows])
    # Reserve documents, and exclude spellings shared with later splits.
    keys=[row[1].lower().replace('ё','е') for row in rows]
    valid={k for k,s in zip(keys,split) if s>=7}
    cal={k for k,s in zip(keys,split) if s>=9}
    mask=(split<7)&torch.tensor([k not in valid for k in keys])
    dev=(split>=7)&(split<9)&torch.tensor([k not in cal for k in keys])
    print("train / validation / calibration",int(mask.sum()),int(dev.sum()),int((split==9).sum()))
    for h in [0,8,16]:
        for seed in [942,943,944]:
            net=train(x[mask],y[mask],h,seed)
            with torch.no_grad():
                logits=net(x).flatten()
                loss=nn.functional.binary_cross_entropy_with_logits(logits[dev],y[dev])
                print("width",h,"seed",seed,"BCE",round(loss.item(),4))
            export(net,f"target/gate/gate-{h}-{seed}.bin")
            if h==8 and seed==942:
                export(net,"data/gate.bin")
                print("reference:",logits[:3].tolist())
                for cut in [0.,1.,1.5,2.,2.5,3.]:
                    chosen=(split==9)&(logits>=cut)
                    print(cut,int(y[chosen].sum()),int((1-y[chosen]).sum()))
