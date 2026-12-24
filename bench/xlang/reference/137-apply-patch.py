from dataclasses import dataclass


@dataclass
class Keep:
    text: str


@dataclass
class Drop:
    text: str


@dataclass
class Insert:
    text: str


Change = Keep | Drop | Insert


@dataclass
class Hunk:
    old_start: int
    old_count: int
    new_start: int
    new_count: int
    changes: list[Change]


def _header(line):
    if not (line.startswith("@@ -") and line.endswith(" @@")):
        return None
    mid = line[4:-3]
    old, sep, new = mid.partition(" +")
    if not sep:
        return None
    nums = []
    for part in (old, new):
        a, comma, b = part.partition(",")
        if not comma:
            return None
        for x in (a, b):
            if not (1 <= len(x) <= 9 and all("0" <= c <= "9" for c in x)):
                return None
            nums.append(int(x))
    return nums


def parse_patch(patch: str) -> list[Hunk]:
    lines = patch.split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    hunks = []

    def finish():
        if hunks:
            h = hunks[-1]
            old = sum(1 for c in h.changes if not isinstance(c, Insert))
            new = sum(1 for c in h.changes if not isinstance(c, Drop))
            if old != h.old_count or new != h.new_count:
                raise ValueError(f"hunk {len(hunks)}: bad counts")

    for n, line in enumerate(lines, 1):
        if line.startswith("@@"):
            finish()
            nums = _header(line)
            if nums is None:
                raise ValueError(f"line {n}: bad header")
            hunks.append(Hunk(nums[0], nums[1], nums[2], nums[3], []))
            continue
        kind = {" ": Keep, "-": Drop, "+": Insert}.get(line[:1])
        if kind is None:
            raise ValueError(f"line {n}: bad change line")
        if not hunks:
            raise ValueError(f"line {n}: change outside hunk")
        hunks[-1].changes.append(kind(line[1:]))
    finish()
    return hunks


def apply_hunks(lines: list[str], hunks: list[Hunk]) -> list[str]:
    out = []
    at = 1
    delta = 0
    for k, h in enumerate(hunks, 1):
        a, b = h.old_start, h.old_count
        if a < 1 or a + b > len(lines) + 1:
            raise ValueError(f"hunk {k}: out of range")
        if a < at:
            raise ValueError(f"hunk {k}: overlaps previous hunk")
        if h.new_start != a + delta:
            raise ValueError(f"hunk {k}: bad new start")
        line_no = a
        for c in h.changes:
            if isinstance(c, Insert):
                continue
            if lines[line_no - 1] != c.text:
                raise ValueError(f"hunk {k}: conflict at line {line_no}")
            line_no += 1
        out.extend(lines[at - 1:a - 1])
        out.extend(c.text for c in h.changes if not isinstance(c, Drop))
        at = a + b
        delta += h.new_count - h.old_count
    out.extend(lines[at - 1:])
    return out


def apply_patch(lines: list[str], patch: str) -> list[str]:
    return apply_hunks(lines, parse_patch(patch))
