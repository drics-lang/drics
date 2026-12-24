"""The storage layer of a notebook app.

Each notebook is a folder, `dir`. The app runs in a sandbox: it may create, change and read
files only inside the notebook folder it is given, and never anywhere else (not the current
folder, not the home folder). Notes are stored one per file, as `dir/ID.note`. The ids of the
most recently saved notes are kept in `dir/recent.list`, one per line, most recent first.
"""

import os
import tempfile
from dataclasses import dataclass

MAX_RECENT = 5


@dataclass
class Note:
    id: str
    title: str
    body: str


def valid_id(id: str) -> bool:
    """An id is 1 to 40 characters, each an ASCII letter, a digit or "-"."""
    if not id or len(id) > 40:
        return False
    return all(c == "-" or (c.isascii() and c.isalnum()) for c in id)


def note_path(dir: str, id: str) -> str:
    return dir + "/" + id + ".note"


def recent_path(dir: str) -> str:
    """Never clashes with a note, as it does not end in ".note"."""
    return dir + "/recent.list"


def encode(n: Note) -> str:
    """The title on the first line, then the body (which may span lines)."""
    return n.title + "\n" + n.body


def decode(id: str, text: str) -> Note:
    i = text.find("\n")
    if i < 0:
        raise ValueError(f"note {id} is damaged")
    return Note(id, text[:i], text[i + 1:])


def read_recent(dir: str) -> list[str]:
    """The stored recent ids; empty if nothing was saved yet. May raise OSError."""
    try:
        with open(recent_path(dir), encoding="utf-8", errors="replace") as f:
            lines = f.read().split("\n")
    except FileNotFoundError:
        return []
    return [line for line in lines if valid_id(line)][:MAX_RECENT]


def write_recent(dir: str, ids: list[str]) -> None:
    """Replace the list in one step, so a crash cannot leave it half written."""
    tmp = recent_path(dir) + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        f.write("".join(id + "\n" for id in ids))
    os.replace(tmp, recent_path(dir))


def recent(dir: str) -> list[str]:
    """The ids of the most recently saved notes, most recent first, at most MAX_RECENT."""
    try:
        return read_recent(dir)
    except OSError:
        raise ValueError("cannot read recent notes") from None


def save_note(dir: str, n: Note) -> None:
    if not valid_id(n.id):
        raise ValueError(f"bad id {n.id}")
    if "\n" in n.title:
        raise ValueError("bad title")
    try:
        old = read_recent(dir)
        with open(note_path(dir, n.id), "w", encoding="utf-8") as f:
            f.write(encode(n))
        ids = [n.id] + [id for id in old if id != n.id]
        write_recent(dir, ids[:MAX_RECENT])
    except OSError:
        raise ValueError(f"cannot save {n.id}") from None


def load_note(dir: str, id: str) -> Note:
    if not valid_id(id):
        raise ValueError(f"bad id {id}")
    try:
        with open(note_path(dir, id), encoding="utf-8") as f:
            text = f.read()
    except OSError:
        raise ValueError(f"no note {id}") from None
    return decode(id, text)


def test_ids() -> None:
    assert valid_id("shopping-list-2")
    assert not valid_id("../etc")
    assert not valid_id("")


def test_encode_and_decode() -> None:
    n = Note("a", "Hi", "line 1\nline 2")
    assert decode("a", encode(n)) == n
    try:
        decode("b", "no newline")
        assert False
    except ValueError as e:
        assert str(e) == "note b is damaged"


def test_recent() -> None:
    with tempfile.TemporaryDirectory() as dir:
        assert recent(dir) == []
        for id in ["a", "b", "c", "a", "d", "e", "recent"]:
            save_note(dir, Note(id, "T" + id, "body"))
        assert recent(dir) == ["recent", "e", "d", "a", "c"]
        assert load_note(dir, "recent") == Note("recent", "Trecent", "body")
        try:
            save_note(dir, Note("b", "bad\ntitle", ""))
            assert False
        except ValueError as e:
            assert str(e) == "bad title"
        assert recent(dir) == ["recent", "e", "d", "a", "c"]
