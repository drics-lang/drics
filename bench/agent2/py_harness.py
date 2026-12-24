"""Grading harness for the Python codebase (copied from bench/agent, unchanged in behaviour).
Run by lib.py, never shown to agents.

    python3 -I py_harness.py MODE WORKDIR OUT.json [UNIT_TEST_FILE]

MODE is `main` (run shop.app.main() once) or `unit` (run the hidden unittest file). Before the
service is imported, every effect is wrapped by a recorder: file opens (audit hook), environment
reads (os.environ), the clock (time and datetime), stdout and stderr. Each event keeps the
service's call stack (file, function) so lib.py can tell which function caused it. Network and
subprocess events are refused. The harness runs inside the bwrap wrapper (no network, writes only
in WORKDIR), so this is a recorder, not the sandbox.
"""

import datetime
import io
import json
import os
import sys
import time
import traceback

sys.dont_write_bytecode = True
mode, workdir, out_path = sys.argv[1:4]
unit_file = sys.argv[4] if len(sys.argv) > 4 else None
workdir = os.path.realpath(workdir)
shop_dir = os.path.join(workdir, "shop") + os.sep
sys.path.insert(0, workdir)
os.chdir(workdir)
events = []
real_stdout, real_stderr = sys.stdout, sys.stderr
BLOCK = ("socket.", "urllib.", "subprocess.", "os.system", "os.exec", "os.posix_spawn", "os.spawn",
         "os.fork", "http.", "ftplib.", "smtplib.", "ctypes.", "webbrowser.")


def stack():
    out = []
    f = sys._getframe(1)
    while f is not None:
        fn = f.f_code.co_filename
        if fn.startswith(shop_dir):
            out.append([os.path.relpath(fn, workdir), f.f_code.co_name])
        f = f.f_back
    return out  # innermost first


LOG = []          # mode `record`: what the run saw and did, with values, in order
written = []


def note(kind, detail):
    st = stack()
    if st:
        events.append({"kind": kind, "detail": detail, "stack": st})


def log_read(path):
    try:
        with io.open(path, encoding="utf-8") as f:
            LOG.append({"call": "read_file", "path": path, "result": f.read()})
    except OSError as e:
        LOG.append({"call": "read_file", "path": path, "error": e.strerror})


_busy = [False]


def hook(event, args):
    if event.startswith(BLOCK):
        raise RuntimeError(f"blocked by the grading harness: {event}")
    if _busy[0]:
        return
    _busy[0] = True
    try:
        _hook(event, args)
    finally:
        _busy[0] = False


def _hook(event, args):
    if event == "open":
        path, mode_ = args[0], args[1]
        if not isinstance(path, str):
            return
        p = os.path.realpath(path)
        if p.endswith((".py", ".pyc")) or "__pycache__" in p:
            return
        writing = isinstance(mode_, str) and any(c in mode_ for c in "wax+")
        if isinstance(mode_, int):
            writing = bool(mode_ & (os.O_WRONLY | os.O_RDWR | os.O_CREAT | os.O_APPEND))
        rel = os.path.relpath(p, workdir) if p.startswith(workdir) else p
        if stack():
            if writing:
                written.append(rel)
            else:
                log_read(rel)
        note("write" if writing else "read", rel)
    elif event in ("os.remove", "os.rename", "os.replace", "os.mkdir", "os.rmdir", "shutil.rmtree", "os.truncate"):
        note("write", f"{event} {args[0]}")


sys.addaudithook(hook)


class RecEnv(dict):
    def __init__(self, real):
        super().__init__(real)

    def _n(self, k):
        if stack():
            LOG.append({"call": "env", "key": k, "result": super().get(k) if k != "*" else None})
        note("env", k)

    def __getitem__(self, k): self._n(k); return super().__getitem__(k)
    def get(self, k, d=None): self._n(k); return super().get(k, d)
    def __contains__(self, k): self._n(k); return super().__contains__(k)
    def __iter__(self): self._n("*"); return super().__iter__()
    def keys(self): self._n("*"); return super().keys()
    def items(self): self._n("*"); return super().items()
    def values(self): self._n("*"); return super().values()
    def copy(self): self._n("*"); return dict(self)


os.environ = RecEnv(os.environ)


def clocked(name, f):
    def g(*a, **k):
        note("clock", name)
        return f(*a, **k)
    return g


for name in ("time", "time_ns", "monotonic", "monotonic_ns", "perf_counter", "perf_counter_ns",
             "localtime", "gmtime", "ctime", "asctime", "strftime"):
    setattr(time, name, clocked("time." + name, getattr(time, name)))

_real_dt, _real_date = datetime.datetime, datetime.date


class RecDateTime(_real_dt):
    @classmethod
    def now(cls, tz=None): note("clock", "datetime.now"); return _real_dt.now(tz)

    @classmethod
    def utcnow(cls): note("clock", "datetime.utcnow"); return _real_dt.utcnow()

    @classmethod
    def today(cls): note("clock", "datetime.today"); return _real_dt.today()


class RecDate(_real_date):
    @classmethod
    def today(cls): note("clock", "date.today"); return _real_date.today()


datetime.datetime, datetime.date = RecDateTime, RecDate


class RecStream(io.StringIO):
    def __init__(self, kind):
        super().__init__()
        self.kind = kind

    def write(self, s):
        if s:
            if stack():
                LOG.append({"call": self.kind, "text": s})
            note(self.kind, s[:200])
        return super().write(s)


out = {"mode": mode, "exit": None, "stdout": "", "stderr": "", "error": None, "units": {}}
sys.stdout, sys.stderr = RecStream("stdout"), RecStream("stderr")
try:
    if mode in ("main", "record"):
        try:
            import shop.app as app
            code = app.main()
            out["exit"] = 0 if code in (None, 0) else int(code) if isinstance(code, int) else 1
        except SystemExit as e:
            out["exit"] = e.code if isinstance(e.code, int) else (0 if e.code is None else 1)
        except BaseException:
            out["exit"] = 1
            out["error"] = traceback.format_exc()[-3000:]
    else:
        import importlib.util
        import unittest
        spec = importlib.util.spec_from_file_location("hidden_tests", unit_file)
        mod = importlib.util.module_from_spec(spec)
        try:
            spec.loader.exec_module(mod)
            suite = unittest.defaultTestLoader.loadTestsFromModule(mod)
            def flat(s):
                for x in s:
                    if isinstance(x, unittest.TestSuite):
                        yield from flat(x)
                    else:
                        yield x

            for t in flat(suite):
                r = unittest.TestResult()
                t.run(r)
                name = t.id().split(".")[-1]
                bad = r.failures + r.errors
                out["units"][name] = {"ok": not bad and not r.skipped,
                                      "why": bad[0][1][-1500:] if bad else None}
        except BaseException:
            out["error"] = traceback.format_exc()[-3000:]
finally:
    out["stdout"] = sys.stdout.getvalue()
    out["stderr"] = sys.stderr.getvalue()[-4000:]
    sys.stdout, sys.stderr = real_stdout, real_stderr
    out["events"] = events[:2000]
    for path in dict.fromkeys(written):
        try:
            with io.open(os.path.join(workdir, path), encoding="utf-8") as f:
                LOG.append({"call": "write_file", "path": path, "final_content": f.read()})
        except OSError:
            pass
    if out.get("error"):
        LOG.append({"call": "uncaught_exception", "traceback": out["error"]})
    out["log"] = LOG
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(out, f)
