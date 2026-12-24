# Summarizes the samples of pmp.py: leaf frames, the innermost Drics function and source line of
# each sample (its own code plus the library code it calls), and rough categories.
#   python3 -I bench/perf/profile/report.py SAMPLES [TOP]
import sys, collections, re
lines = [l.strip() for l in open(sys.argv[1]) if l.strip()]
n = len(lines)
top = int(sys.argv[2]) if len(sys.argv) > 2 else 25
def clean(f):
    for _ in range(3):
        f = re.sub(r"<[^<>]*>", "", f)
    return f
leaf = collections.Counter(); own_fn = collections.Counter(); own_line = collections.Counter()
cat = collections.Counter()
for l in lines:
    fr = [clean(x) for x in l.split(";")]
    leaf[fr[-1].split("@")[0]] += 1
    mine = [x for x in fr if "@" in x and not x.startswith("*")]
    if mine:
        own_line[mine[-1]] += 1
        own_fn[mine[-1].split("@")[0]] += 1
    s = " ".join(fr[-12:])
    for k, pat in [("malloc/free/realloc", r"malloc|free|realloc|_int_"), ("hashing (SipHash)", r"sip::"),
                   ("HashMap probe/insert", r"hashbrown"), ("memcpy/memcmp", r"memcpy|memcmp|memmove"),
                   ("format!/String", r"fmt::format|format_inner|fmt::write"),
                   ("Value clone", r"impl#\d+}::clone"), ("drop", r"drop_glue|drop_in_place")]:
        if re.search(pat, s):
            cat[k] += 1
print(f"{n} samples")
print("-- leaf frame --")
for f, c in leaf.most_common(top): print(f"{100*c/n:5.1f}%  {f}")
print("-- innermost drics function (its own code plus library code it calls) --")
for f, c in own_fn.most_common(top): print(f"{100*c/n:5.1f}%  {f}")
print("-- innermost drics source line --")
for f, c in own_line.most_common(top): print(f"{100*c/n:5.1f}%  {f}")
print("-- categories (in the 12 innermost frames; overlap) --")
for f, c in cat.most_common(): print(f"{100*c/n:5.1f}%  {f}")
