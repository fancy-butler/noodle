#!/usr/bin/env python3
"""Train the jianpu reader's symbol classifier from `noodle --jp-feats` rows.

train.py feats.tsv weights.bin
A two-layer network (195 → 96 → 20), plain numpy, weights written for src/jp_read.rs.
"""
import sys, struct
import numpy as np

rows = np.loadtxt(sys.argv[1], delimiter="\t", dtype=np.float32)
y = rows[:, 0].astype(int)
X = rows[:, 1:]
K = 20
rng = np.random.default_rng(0)
idx = rng.permutation(len(y))
X, y = X[idx], y[idx]
nval = len(y) // 10
Xv, yv, Xt, yt = X[:nval], y[:nval], X[nval:], y[nval:]
mean = Xt.mean(0)
sd = Xt.std(0) + 1e-3
norm = lambda a: (a - mean) / sd
Xt, Xv = norm(Xt), norm(Xv)
H = 96
W1 = rng.normal(0, np.sqrt(2 / X.shape[1]), (H, X.shape[1])).astype(np.float32)
b1 = np.zeros(H, np.float32)
W2 = rng.normal(0, np.sqrt(2 / H), (K, H)).astype(np.float32)
b2 = np.zeros(K, np.float32)
# the digits matter most; "other" is plentiful
cw = np.ones(K, np.float32)
counts = np.bincount(yt, minlength=K).astype(np.float32)
cw = (counts.mean() / np.maximum(counts, 1)) ** 0.5


def fwd(a):
    h = np.maximum(0, a @ W1.T + b1)
    o = h @ W2.T + b2
    o -= o.max(1, keepdims=True)
    p = np.exp(o)
    p /= p.sum(1, keepdims=True)
    return h, p


lr = 0.05
for ep in range(60):
    perm = rng.permutation(len(yt))
    for s in range(0, len(perm), 128):
        b = perm[s:s + 128]
        a, t = Xt[b], yt[b]
        # a little noise on the inputs, so it doesn't lean on any one pixel
        a = a + rng.normal(0, 0.15, a.shape).astype(np.float32)
        h, p = fwd(a)
        g = p.copy()
        g[np.arange(len(t)), t] -= 1
        g *= cw[t][:, None] / len(t)
        gW2 = g.T @ h + 1e-4 * W2
        gb2 = g.sum(0)
        gh = (g @ W2) * (h > 0)
        gW1 = gh.T @ a + 1e-4 * W1
        gb1 = gh.sum(0)
        W2 -= lr * gW2; b2 -= lr * gb2; W1 -= lr * gW1; b1 -= lr * gb1
    if ep % 10 == 9 or ep == 59:
        _, pv = fwd(Xv)
        acc = (pv.argmax(1) == yv).mean()
        dig = yv < 10
        print(f"epoch {ep+1}: val acc {acc:.4f}, digits {(pv.argmax(1)[dig] == yv[dig]).mean():.4f}")
    if ep == 40:
        lr *= 0.3
_, pv = fwd(Xv)
conf = np.zeros((K, K), int)
for a, b in zip(yv, pv.argmax(1)):
    conf[a, b] += 1
labels = list("0123456789#bABCDEFG") + ["other"]
for i in range(K):
    errs = [(labels[j], conf[i, j]) for j in range(K) if j != i and conf[i, j] > 0]
    if errs:
        print(labels[i], "→", errs)
vals = [float(H)] + list(mean) + list(sd) + list(W1.ravel()) + list(b1) + list(W2.ravel()) + list(b2)
open(sys.argv[2], "wb").write(struct.pack("<%df" % len(vals), *vals))
print("wrote", sys.argv[2], len(vals), "floats")
