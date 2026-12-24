import subprocess
import sys


def main(tool, names_file):
    try:
        with open(names_file, encoding="utf-8") as f:
            names = [l for l in f.read().split("\n") if l != ""]
    except OSError as e:
        print(e, file=sys.stderr)
        return 1
    errors = 0
    for name in names:
        try:
            p = subprocess.run([tool, "--stat", "--", name], env={"MODE": "bench"}, capture_output=True, text=True)
        except OSError as e:
            print(f"cannot run {tool}: {e}", file=sys.stderr)
            return 1
        if p.returncode == 0:
            print(p.stdout.rstrip("\n"))
        else:
            print(f"{name}: error (exit {p.returncode})")
            errors += 1
    print(f"checked {len(names)} names, {errors} errors")
    return 0 if errors == 0 else 1


sys.exit(main(sys.argv[1], sys.argv[2]))
