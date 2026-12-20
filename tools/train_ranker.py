# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""Train the lightweight one-edit compatibility classifier on CPU or CUDA."""
import argparse
from pathlib import Path
import time
import numpy as np
import torch
from torch import nn

parser=argparse.ArgumentParser()
parser.add_argument("--device",choices=("cpu","cuda"),default="cpu")
parser.add_argument("--out",type=Path,default=Path("data/ranker.bin"))
args=parser.parse_args()
device=args.device
torch.manual_seed(932)
torch.set_num_threads(4)
print(torch.__version__, torch.cuda.get_device_name() if device=="cuda" else "CPU",flush=True)
rows=torch.from_numpy(np.fromfile("data/pairs.f32",dtype="<f4").reshape(-1,25))
# Group by input spelling to keep repeated typos in a single split.
import zlib
with open("data/pairs.tsv","rb") as f:
    hold=torch.tensor([zlib.crc32(line.split()[0])%20==0 for line in f])
val=rows[hold].to(device)
train=rows[~hold].to(device)
model=nn.Sequential(nn.Linear(24,24),nn.ReLU(),nn.Linear(24,1)).to(device)
optimizer=torch.optim.AdamW(model.parameters(),lr=.012)
loss_fn=nn.BCEWithLogitsLoss()
def sync():
    if device=="cuda":torch.cuda.synchronize()
sync()
start=time.perf_counter()
for epoch in range(24):
    if epoch==18:optimizer.param_groups[0]["lr"]=.003
    for indices in torch.randperm(len(train),device=device).split(8192):
        chunk=train[indices]
        pred=model(chunk[:,:24]).squeeze(1)
        loss=loss_fn(pred,chunk[:,24])
        optimizer.zero_grad(set_to_none=True)
        loss.backward()
        optimizer.step()
    if epoch in (0,7,15,23):
        with torch.no_grad():
            pred=model(val[:,:24]).squeeze(1)
            print(epoch+1, "validation loss %.5f"%loss_fn(pred,val[:,24]).item(),
                  "pair accuracy %.4f"%((pred>0)==val[:,24]).float().mean().item(),flush=True)
sync()
print("train rows",len(train),"validation",len(val),"time %.3f s"%(time.perf_counter()-start))
weights=np.concatenate([p.detach().cpu().numpy().reshape(-1) for p in model.parameters()]).astype("<f4")
assert weights.size==625 and np.isfinite(weights).all()
args.out.write_bytes(weights.tobytes())
print("export",args.out,weights.nbytes,"bytes")
