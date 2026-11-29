#!/usr/bin/env python3
"""Fill a new struct field into every struct literal that lacks it.

After adding a field to a struct that is built by hand in many places
(`Note`, `SeqNote`, `Sequence`...), run from the repo root:

    python3 workshop/scripts/fill-missing-field.py SeqNote tuning 0.0

It builds the workspace, finds each "missing field `tuning` in initializer of
`SeqNote`" error, inserts `tuning: 0.0` into that literal, and repeats until
none are left (crates fail one at a time). Then it prints the errors that
remain, which are yours to fix. Literals using `..other` are never touched
(they don't error). Review the diff afterwards: lines may run past 120.
"""
import re, subprocess, sys
struct, field, value = sys.argv[1], sys.argv[2], sys.argv[3]
for it in range(15):
    out = subprocess.run(["cargo","build","--workspace","--all-targets","--message-format=short"],capture_output=True,text=True).stderr
    pat=re.compile(r"(\S+\.rs):(\d+):(\d+): error\[E0063\]: missing field `"+field+r"` in initializer of `(\w+::)*"+struct+"`")
    locs={(m.group(1),int(m.group(2)),int(m.group(3))) for m in map(pat.match,out.splitlines()) if m}
    if not locs:
        errs=[l for l in out.splitlines() if ": error" in l]
        print("done after",it,"errors left:",len(errs)); print("\n".join(errs[:25])); break
    byfile={}
    for f,l,c in locs: byfile.setdefault(f,[]).append((l,c))
    for f,ls in byfile.items():
        src=open(f).read(); lines=src.split('\n')
        offs=[sum(len(x)+1 for x in lines[:l-1])+c-1 for l,c in ls]
        for o in sorted(offs,reverse=True):
            i=src.index('{',o); depth=0; j=i
            while True:
                ch=src[j]
                if ch=='{': depth+=1
                elif ch=='}':
                    depth-=1
                    if depth==0: break
                j+=1
            k=j-1
            while src[k] in ' \n\t': k-=1
            src = src[:k+1]+(' '+field+': '+value+',' if src[k]==',' else ', '+field+': '+value)+src[k+1:]
        open(f,'w').write(src)
    print("iter",it,"fixed",len(locs))
