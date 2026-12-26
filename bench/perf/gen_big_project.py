"""Write a 10,000-line Drics project (TASKS.md D01): N modules, each importing the one before.

Usage: python3 -I bench/perf/gen_big_project.py [MODULES=20] [FUNCTIONS=24] (in an empty directory
under target/; it writes ./proj). 20 modules of 19 functions give 10,224 lines.
"""
import os, sys
N = int(sys.argv[1]) if len(sys.argv) > 1 else 20
FNS = int(sys.argv[2]) if len(sys.argv) > 2 else 24
out = "proj"
os.makedirs(out, exist_ok=True)
for f in os.listdir(out):
    os.remove(os.path.join(out, f))
mods = [f"m{i:02d}" for i in range(N)]
with open(f"{out}/drics.toml", "w") as t:
    t.write('[package]\nname = "big"\nversion = "0.1.0"\neffects = ["Io"]\n\n[modules]\n')
    for m in mods:
        t.write(f'"{m}" = []\n')
total = 0
for i, m in enumerate(mods):
    L = []
    if i:
        L.append(f"import {mods[i-1]}\n")
    L.append(f"pub type Item{i} {{\n    id: Int\n    name: Str\n    tags: List<Str>\n    score: Int\n}}\n")
    L.append(f"pub enum Shape{i} {{\n    Dot,\n    Line(Int),\n    Box(Int, Int),\n    Named(Str, Int),\n}}\n")
    for k in range(FNS):
        prev = f"{mods[i-1]}.f{k}(n + 1)" if i else "n * 2"
        L.append(f"""/// Function {k} of module {m}.
pub fn f{k}(n: Int) -> Int {{
    let mut acc = 0
    let mut j = 0
    while j < 3 {{
        acc += j * n + {k}
        j += 1
    }}
    let s = if acc % 2 == 0 {{ Box(acc, n) }} else {{ Named("x{k}", acc) }}
    let base = match s {{
        Dot => 0,
        Line(a) => a,
        Box(a, b) => a + b,
        Named(_, v) => v,
    }}
    base + {prev} % 7
}}

pub fn g{k}(items: List<Item{i}>) -> List<Str>
    ensures result.len() <= items.len()
{{
    items
        .filter(fn(it) {{ it.score > {k} and it.tags.len() < 9 }})
        .map(fn(it) {{ "${{it.name}}:${{it.id}}" }})
}}

""")
    L.append(f"""test "module {m}" {{
    expect f0(1) >= 0
    expect g1([Item{i} {{ id: 1, name: "a", tags: [], score: 5 }}]).len() == 1
}}
""")
    text = "".join(L)
    total += text.count("\n")
    open(f"{out}/{m}.drc", "w").write(text)
open(f"{out}/main.drc", "w").write(f"import {mods[-1]}\n\nfn main() uses Io {{\n    print({mods[-1]}.f3(4))\n}}\n")
print("lines", total + 5)
