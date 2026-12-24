#!/usr/bin/env python3
"""Real token count of text files, by bench/multi/density.py's method (the "Source file:" prefix,
median of 3, baseline median of 5).  python3 -I bench/cost/measure_text.py --model haiku FILE..."""
import os
import statistics
import sys

sys.dont_write_bytecode = True
BENCH = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(BENCH, "guide"))
import count_tokens  # noqa: E402

PREFIX = "Source file:\n"


def main(argv):
    a = argv[1:]
    model = "haiku"
    if "--model" in a:
        i = a.index("--model")
        model = a[i + 1]
        del a[i:i + 2]
    base = statistics.median(count_tokens.prompt_tokens(PREFIX, model) for _ in range(5))
    for path in a:
        text = open(path, encoding="utf-8").read()
        raw = sorted(count_tokens.prompt_tokens(PREFIX + text, model) for _ in range(3))
        print(f"{model}\t{path}\t{len(text)}\t{raw[1] - base}")


if __name__ == "__main__":
    main(sys.argv)
