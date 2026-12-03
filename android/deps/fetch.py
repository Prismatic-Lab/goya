#!/usr/bin/env python3
"""Resolves and downloads the Material Components dependency closure (AARs/JARs) into deps/m2/.
Highest requested version wins (like Gradle). Test-scope and optional deps are skipped."""
import os, re, sys, urllib.request, xml.etree.ElementTree as ET
ROOTS = ["com.google.android.material:material:1.12.0"]
REPOS = ["https://dl.google.com/dl/android/maven2/", "https://repo1.maven.org/maven2/"]
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "m2")
NS = "{http://maven.apache.org/POM/4.0.0}"
UA = {"User-Agent": "Mozilla/5.0"}
def get(path):
    for r in REPOS:
        try:
            with urllib.request.urlopen(urllib.request.Request(r + path, headers=UA), timeout=60) as f: return f.read()
        except Exception: pass
    return None
def vkey(v): return [int(x) if x.isdigit() else x for x in re.split(r"[.\-]", v)]
def norm(v):
    v = v.strip()
    m = re.match(r"^\[([^,\]]+)\]$", v)
    return m.group(1) if m else v.strip("[]()").split(",")[0]
poms = {}
def pom(g, a, v):
    k = (g, a, v)
    if k not in poms:
        d = get(f"{g.replace('.', '/')}/{a}/{v}/{a}-{v}.pom")
        poms[k] = ET.fromstring(d) if d else None
    return poms[k]
def deps_of(g, a, v):
    p = pom(g, a, v)
    if p is None: return [], "jar"
    pk = p.find(NS + "packaging"); pk = pk.text if pk is not None else "jar"
    out = []
    for d in p.findall(f"{NS}dependencies/{NS}dependency"):
        sc = d.find(NS + "scope"); sc = sc.text if sc is not None else "compile"
        op = d.find(NS + "optional")
        if sc not in ("compile", "runtime") or (op is not None and op.text == "true"): continue
        ver = d.find(NS + "version")
        if ver is None: continue
        out.append((d.find(NS + "groupId").text, d.find(NS + "artifactId").text, norm(ver.text)))
    return out, pk
best = {}
changed = True
queue = [tuple(r.split(":")) for r in ROOTS]
for g, a, v in queue: best[(g, a)] = v
while changed:
    changed = False
    seen = set(); stack = [(g, a) for g, a, _ in queue]
    while stack:
        ga = stack.pop()
        if ga in seen: continue
        seen.add(ga)
        for g, a, v in deps_of(ga[0], ga[1], best[ga])[0]:
            if (g, a) not in best or vkey(v) > vkey(best[(g, a)]):
                best[(g, a)] = v; changed = True
            stack.append((g, a))
    best = {k: v for k, v in best.items() if k in seen}
os.makedirs(OUT, exist_ok=True)
for (g, a), v in sorted(best.items()):
    _, pk = deps_of(g, a, v)
    ext = "aar" if pk == "aar" else "jar"
    fn = f"{g}__{a}-{v}.{ext}"
    dst = os.path.join(OUT, fn)
    if not os.path.exists(dst):
        d = get(f"{g.replace('.', '/')}/{a}/{v}/{a}-{v}.{ext}")
        if d is None and ext == "jar": d = get(f"{g.replace('.', '/')}/{a}/{v}/{a}-{v}.aar"); fn = fn[:-3] + "aar"; dst = dst[:-3] + "aar"
        if d is None: sys.exit("missing " + fn)
        open(dst, "wb").write(d)
    print(fn)
