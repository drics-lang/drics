from dataclasses import dataclass
from enum import Enum, auto


class Lvl(Enum):
    DEBUG = auto()
    INFO = auto()
    WARNING = auto()
    CRITICAL = auto()


@dataclass
class LogEntry:
    time: int
    level: Lvl
    source: str
    message: str


LEVELS = {"DEBUG": Lvl.DEBUG, "INFO": Lvl.INFO, "WARNING": Lvl.WARNING, "CRITICAL": Lvl.CRITICAL}
SOURCE_CHARS = set("abcdefghijklmnopqrstuvwxyz0123456789-")


def parse_log_line(line: str) -> LogEntry:
    sp = line.find(" ")
    if sp < 0:
        raise ValueError("missing level")
    t = line[:sp]
    if not (1 <= len(t) <= 9 and all("0" <= c <= "9" for c in t)):
        raise ValueError("bad time")
    rest = line[sp + 1:]
    sp2 = rest.find(" ")
    if sp2 < 0:
        raise ValueError("missing source")
    lv = rest[:sp2]
    if lv not in LEVELS:
        raise ValueError(f"bad level {lv}")
    rest = rest[sp2 + 1:]
    c = rest.find(": ")
    if c < 0:
        raise ValueError("missing message")
    src = rest[:c]
    if not src or any(ch not in SOURCE_CHARS for ch in src):
        raise ValueError("bad source")
    return LogEntry(int(t), LEVELS[lv], src, rest[c + 2:])


def analyze_logs(index_path: str) -> list[str]:
    try:
        with open(index_path, encoding="utf-8") as f:
            index = f.read()
    except OSError:
        raise ValueError(f"cannot read {index_path}")
    folder = index_path[:index_path.rfind("/") + 1]
    names = []
    for ln in index.split("\n"):
        n = ln.strip(" \t")
        if n and n not in names:
            names.append(n)
    stats = {}
    total = 0
    for name in names:
        try:
            with open(folder + name, encoding="utf-8") as f:
                text = f.read()
        except OSError:
            raise ValueError(f"cannot read {name}")
        for i, ln in enumerate(text.split("\n"), 1):
            if ln.strip(" ") == "":
                continue
            try:
                e = parse_log_line(ln)
            except ValueError as err:
                raise ValueError(f"{name}:{i}: {err}")
            s = stats.setdefault(e.source, [0, 0, 0, e.time, e.time])
            s[0] += 1
            s[1] += e.level == Lvl.WARNING
            s[2] += e.level == Lvl.CRITICAL
            s[3] = min(s[3], e.time)
            s[4] = max(s[4], e.time)
            total += 1
    out = [f"{k} entries={s[0]} warning={s[1]} critical={s[2]} first={s[3]} last={s[4]}" for k, s in sorted(stats.items())]
    out.append(f"TOTAL entries={total} files={len(names)}")
    return out
