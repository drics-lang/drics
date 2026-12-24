#!/usr/bin/env python3
"""Count the tokens of text files with the real tokenizer, through the `claude` CLI.

Usage: python3 -I bench/guide/count_tokens.py FILE [FILE ...] [--model haiku]

For each file, sends its text as the prompt with a fixed system prompt and no tools, and reads
input_tokens + cache_creation_input_tokens + cache_read_input_tokens from the JSON usage. The same
measurement for the prompt "x" is subtracted, so the number is the file's own tokens.
"""
import json
import subprocess
import sys
import tempfile


def prompt_tokens(text, model):
    cmd = ["claude", "-p", "--model", model, "--tools", "", "--strict-mcp-config",
           "--no-session-persistence", "--output-format", "json", "--system-prompt", "Reply with OK."]
    with tempfile.TemporaryDirectory() as empty:
        p = subprocess.run(cmd, input=text, capture_output=True, text=True, cwd=empty, timeout=300)
    u = json.loads(p.stdout)["usage"]
    return u.get("input_tokens", 0) + u.get("cache_creation_input_tokens", 0) + u.get("cache_read_input_tokens", 0)


def main(argv):
    args, model = argv[1:], "haiku"
    if "--model" in args:
        i = args.index("--model")
        model = args[i + 1]
        del args[i:i + 2]
    base = prompt_tokens("x", model)
    print(json.dumps({"file": "(prompt \"x\")", "raw": base}))
    for path in args:
        text = open(path, encoding="utf-8").read()
        raw = prompt_tokens(text, model)
        print(json.dumps({"file": path, "chars": len(text), "raw": raw, "tokens": raw - base}))


if __name__ == "__main__":
    main(sys.argv)
