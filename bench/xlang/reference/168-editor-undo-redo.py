from dataclasses import dataclass


@dataclass
class Editor:
    text: str
    cursor: int
    undo_depth: int
    redo_depth: int


def _num(s):
    return 1 <= len(s) <= 6 and all("0" <= c <= "9" for c in s)


def run_editor(commands: list[str]) -> Editor:
    text, cur = "", 0
    undo, redo = [], []
    prev_type = False
    for k, c in enumerate(commands, 1):
        is_type = False
        word, sp, arg = c.partition(" ")
        if word == "type" and sp and arg:
            if not prev_type:
                undo.append((text, cur))
            redo.clear()
            text = text[:cur] + arg + text[cur:]
            cur += len(arg)
            is_type = True
        elif word in ("left", "right", "backspace", "delete") and sp and _num(arg):
            n = int(arg)
            if word == "left":
                cur = max(0, cur - n)
            elif word == "right":
                cur = min(len(text), cur + n)
            elif word == "backspace":
                a = max(0, cur - n)
                if a < cur:
                    undo.append((text, cur))
                    redo.clear()
                    text, cur = text[:a] + text[cur:], a
            else:
                b = min(len(text), cur + n)
                if b > cur:
                    undo.append((text, cur))
                    redo.clear()
                    text = text[:cur] + text[b:]
        elif c == "home":
            cur = 0
        elif c == "end":
            cur = len(text)
        elif c == "undo":
            if undo:
                redo.append((text, cur))
                text, cur = undo.pop()
        elif c == "redo":
            if redo:
                undo.append((text, cur))
                text, cur = redo.pop()
        else:
            raise ValueError(f"command {k}: bad command")
        prev_type = is_type
    return Editor(text, cur, len(undo), len(redo))
