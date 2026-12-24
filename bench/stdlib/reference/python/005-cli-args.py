import json
import re
import sys


def usage(msg):
    print(msg, file=sys.stderr)
    sys.exit(2)


def main(argv):
    o = {"dest": None, "keep": None, "label": None, "dry_run": False, "verbose": False, "sources": []}
    pos = []
    i = 0
    while i < len(argv):
        a = argv[i]
        i += 1
        if a.startswith("--"):
            name, eq, val = a.partition("=")
            if name in ("--dry-run", "--verbose") and not eq:
                o[name[2:].replace("-", "_")] = True
                continue
            if name not in ("--keep", "--label"):
                usage(f"unknown flag {name}; known flags: --keep, --label, --dry-run, --verbose")
            if not eq:
                if i >= len(argv):
                    usage(f"{name} needs a value")
                val = argv[i]
                i += 1
            if name == "--keep":
                if not re.fullmatch(r"-?[0-9]+", val):
                    usage(f"--keep: not an integer: {val}")
                o["keep"] = int(val)
            else:
                o["label"] = val
        else:
            pos.append(a)
    if not pos:
        usage("missing argument: dest")
    o["dest"], o["sources"] = pos[0], pos[1:]
    print(json.dumps(o))


main(sys.argv[1:])
