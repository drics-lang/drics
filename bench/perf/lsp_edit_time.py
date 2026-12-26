"""Time `drics lsp` on the project of gen_big_project.py (TASKS.md D01): open a module, make an
edit that is an error, wait for its diagnostic; then undo it and wait for the empty list; 20 edits a
module. Prints the median and the maximum milliseconds from the edit to the diagnostics.

Usage: python3 -I bench/perf/lsp_edit_time.py path/to/drics (from the directory holding ./proj).
Files stay open as they are visited (m00, m10, m19, main); CLOSE=1 closes each after it, and REV=1
visits them in reverse, so every edit to m00 re-checks all four open programs (the worst case).
"""
import json, os, subprocess, sys, time, statistics
D = os.path.abspath(sys.argv[1]); root = os.path.abspath("proj")
p = subprocess.Popen([D, "lsp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, cwd=root)
def send(o):
    b = json.dumps(o).encode(); p.stdin.write(b"Content-Length: %d\r\n\r\n" % len(b) + b); p.stdin.flush()
def recv():
    h = b""
    while not h.endswith(b"\r\n\r\n"):
        h += p.stdout.read(1)
    n = int([l for l in h.split(b"\r\n") if l.lower().startswith(b"content-length")][0].split(b":")[1])
    return json.loads(p.stdout.read(n))
def wait_diag(uri, want_err):
    while True:
        m = recv()
        if m.get("method") == "textDocument/publishDiagnostics" and m["params"]["uri"] == uri:
            if bool(m["params"]["diagnostics"]) == want_err:
                return m
send({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri":"file://"+root,"capabilities":{}}})
while recv().get("id") != 1: pass
send({"jsonrpc":"2.0","method":"initialized","params":{}})
results = {}
order = ["main", "m19", "m10", "m00"] if os.environ.get("REV") else ["m00", "m10", "m19", "main"]
for mod in order:
    path = f"{root}/{mod}.drc"; uri = "file://" + path; good = open(path).read()
    bad = good.replace("let mut acc = 0", 'let mut acc = "zero"', 1) if mod != "main" else good.replace("f3(4)", 'f3("4")')
    send({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"drics","version":1,"text":good}}})
    wait_diag(uri, False)
    ts = []
    v = 1
    for i in range(10):
        for text, err in [(bad, True), (good, False)]:
            v += 1
            t = time.perf_counter()
            send({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":v},"contentChanges":[{"text":text}]}})
            wait_diag(uri, err)
            ts.append((time.perf_counter() - t) * 1000)
    results[mod] = (statistics.median(ts), max(ts))
    if os.environ.get("CLOSE"):
        send({"jsonrpc":"2.0","method":"textDocument/didClose","params":{"textDocument":{"uri":uri}}})
send({"jsonrpc":"2.0","id":9,"method":"shutdown"}); send({"jsonrpc":"2.0","method":"exit"})
for k, (med, mx) in results.items():
    print(f"{k}: edit to diagnostics median {med:.1f} ms, max {mx:.1f} ms")
