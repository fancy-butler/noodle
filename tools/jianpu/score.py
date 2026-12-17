#!/usr/bin/env python3
"""How well the reader did: token error rate against the generator's truth.

score.py DIR     (runs `noodle --jp-read` on each page_NNN.png, compares with page_NNN.txt)
"""
import subprocess, sys, glob, os

NOODLE = os.environ.get("NOODLE", "target/release/noodle")


def ed(a, b):
    d = list(range(len(b) + 1))
    for i in range(1, len(a) + 1):
        p, d[0] = d[0], i
        for j in range(1, len(b) + 1):
            p, d[j] = d[j], min(d[j] + 1, d[j - 1] + 1, p + (a[i - 1] != b[j - 1]))
    return d[len(b)]


tot = err = 0
head_ok = 0
pages = sorted(glob.glob(f"{sys.argv[1]}/page_*.png"))
verbose = "-v" in sys.argv
for png in pages:
    out = subprocess.run([NOODLE, "--jp-read", png], capture_output=True, text=True).stdout.strip().split("\n")
    truth = open(png[:-4] + ".txt").read().strip().split("\n")
    head_ok += out[0].strip() == truth[0].strip()
    a = " ".join(truth[1:]).split()
    b = " ".join(out[1:]).split()
    e = ed(a, b)
    tot += len(a)
    err += e
    if verbose:
        print(f"{os.path.basename(png)}: {e}/{len(a)}  head {out[0]!r} vs {truth[0]!r}  rows {len(out)-1}/{len(truth)-1}")
        if e:
            for t, o in zip(truth[1:], out[1:]):
                if t.split() != o.split():
                    print("   T:", t)
                    print("   O:", o)
                    break
print(f"token error {err}/{tot} = {100*err/max(1,tot):.1f}%   headers right {head_ok}/{len(pages)}")
