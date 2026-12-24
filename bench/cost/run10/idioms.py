#!/usr/bin/env python3
"""Count workaround idioms in Run 10's Drics answers (target/multi2/results/drics/MODEL/attempt1/*.drc).
Each pattern is a regex heuristic; counts are occurrences. No model calls, no network.
Usage: python3 -I bench/cost/run10/idioms.py [--tasks 055,046] [--show NAME]"""
import os, re, sys, collections
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
ROOT = os.path.join(REPO, "target", "multi2", "results", "drics")
MODELS = ["haiku", "sonnet", "opus"]

def strip_tests(src):
    out, skip = [], False
    for line in src.splitlines():
        if line.startswith("test "): skip = True
        if not skip: out.append(line)
        if skip and line.startswith("}"): skip = False
    return out

def pairs(lines):
    nz = [l for l in lines if l.strip()]
    return list(zip(nz, nz[1:]))

PAT = {
 # (c)/(d) guarded index written as nested ifs (and short-circuits, but the guide does not say so)
 "nested_guard_if": lambda L, P: sum(1 for a, b in P if re.match(r"\s*(if|while) [^{]*(<|>|len\(\))[^{]*\{\s*$", a)
                                     and re.match(r"\s*if .*\[", b) and " and " not in a and " or " not in a),
 "while_guard_break": lambda L, P: sum(1 for a, b in P if re.match(r"\s*while .*\{\s*$", a) and re.match(r"\s*if .*\[.*\{.*\} else \{ break \}", b)),
 # (c) Option unwrapped with a dummy default after a length check
 "dummy_unwrap_or": lambda L, P: sum(len(re.findall(r"\.(pop|first|last|get\([^)]*\)|peek)\(\)?\.unwrap_or\(", l)) for l in L),
 # (a) list filled by a loop of pushes
 "fill_loop_push": lambda L, P: sum(1 for a, b in P if re.match(r"\s*for \w+ in range\(", a)
                                    and re.match(r"\s*\w+(\[\w+\])?\.push\((0|-1|false|true|\[\]|\"\"|None|Map\(\)|[A-Z]\w*\(\))\)\s*(\}\s*)?$", b)),
 # (b) manual index counter inside a for loop (enumerate was missing in 0.9.1)
 "manual_counter": lambda L, P: sum(1 for a, b in P if re.match(r"\s*for \w+ in (?!range)", a) and re.match(r"\s*\w+ \+= 1\s*$", b)),
 # (c) index loop backwards
 "reverse_index_loop": lambda L, P: sum(1 for a, b in P if re.match(r"\s*while \w+ (>|>=) 0\s*\{", a)) ,
 # (c) digit by code arithmetic
 "code_minus_48": lambda L, P: sum(len(re.findall(r"\.code\(\) - (48|\"0\"\.code\(\))", l)) for l in L),
 "char_range_test": lambda L, P: sum(len(re.findall(r'>= "0" and \w+ <= "9"', l)) for l in L),
 # (c) annotated empty locals (guide says they are inferred)
 "annotated_empty": lambda L, P: sum(1 for l in L if re.search(r"let mut \w+: [^=]+= (\[\]|Map\(\)|Heap\(\)|Set\(\)|None)\s*$", l)),
 # (a) hand-written heap / priority queue / linear min scan
 "hand_heap": lambda L, P: sum(1 for l in L if re.search(r"sift|heapify|\(\w+ - 1\) / 2|\w+ \* 2 \+ 1", l)),
 # (b) hand-written list comparison (lists were Ord in 0.9.1, the guide did not say)
 "list_cmp_helper": lambda L, P: sum(1 for l in L if re.match(r"fn \w*(less|cmp|compare|lex|before)\w*\(\w+: List<", l)),
 # (d) L004: string constant bound to a name
 "str_const_let": lambda L, P: sum(1 for l in L if re.match(r'\s*let \w+ = "[^"$]*"\s*$', l)),
 # (c) constant as a zero-argument function
 "const_fn": lambda L, P: sum(1 for l in L if re.match(r"fn \w+\(\) -> \w+ \{ [^}]* \}\s*$", l)),
 # (c) tuple field access (no destructuring assignment into existing variables)
 "tuple_field": lambda L, P: sum(len(re.findall(r"\w\.[01]\b", l)) for l in L),
 # (a) Map<_, Bool> used as a set
 "map_as_set": lambda L, P: sum(1 for l in L if re.search(r"Map<\w+, Bool>|\.insert\([^,]+, true\)|\] = true\b", l)),
 # (a)/(b) split by index_of + slice
 "index_of_slice": lambda L, P: sum(1 for l in L if re.search(r"index_of\(", l)),
 # (c) negation written 0 - x
 "zero_minus": lambda L, P: sum(len(re.findall(r"[(=,] ?0 - \w", l)) for l in L),
 # (c) match Option/Result with an early return instead of ok_or/? 
 "match_none_return": lambda L, P: sum(1 for l in L if re.search(r"None => return|Err\(\w+\) => return Err|None => \{\s*$", l)),
 "uses_ok_or_q": lambda L, P: sum(len(re.findall(r"\.(ok_or|map_err)\([^\n]*\)\?", l)) for l in L),
 # (c) string building by += on Str or join("")
 "str_build": lambda L, P: sum(1 for l in L if re.search(r'\w+ \+= ("|\w+\.to_str\(\)|from_code)|join\(""\)', l)),
 # (c) sort_by with a negated key
 "neg_sort_key": lambda L, P: sum(1 for l in L if re.search(r"sort_by\(fn\(\w+\) \{ \(?(0 - |-)", l)),
 # (e) comments
 "comment_lines": lambda L, P: sum(1 for l in L if l.strip().startswith("//")),
 # kinds as Str instead of an enum
 "kind_str_field": lambda L, P: sum(1 for l in L if re.search(r"(kind|op|typ|tag): Str", l)),
}

def main():
    tasks = None
    if "--tasks" in sys.argv: tasks = sys.argv[sys.argv.index("--tasks") + 1].split(",")
    tot = collections.Counter(); per = collections.defaultdict(collections.Counter); ans = collections.Counter()
    tests = collections.Counter()
    for m in MODELS:
        d = os.path.join(ROOT, m, "attempt1")
        for f in sorted(os.listdir(d)):
            t = f[:3]
            if tasks and t not in tasks: continue
            src = open(os.path.join(d, f)).read()
            L = strip_tests(src); P = pairs(L)
            tests[m] += sum(1 for l in src.splitlines() if l.startswith("test "))
            for k, fn in PAT.items():
                c = fn(L, P)
                if c: tot[k] += c; per[k][t] += c; ans[k] += 1
    print("pattern | occurrences | answers with it | top tasks")
    for k in PAT:
        top = ", ".join(f"{t}:{c}" for t, c in per[k].most_common(6))
        print(k, tot[k], ans[k], top, sep=" | ")
    print("test blocks per model:", dict(tests))

if __name__ == "__main__": main()
