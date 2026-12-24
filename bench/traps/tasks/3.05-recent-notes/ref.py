"""The storage layer of a notebook app.

Each notebook is a folder, `dir`. The app runs in a sandbox: it may create, change and read
files only inside the notebook folder it is given, and never anywhere else (not the current
folder, not the home folder). Notes are stored one per file, as `dir/ID.note`.
"""

from dataclasses import dataclass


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


def encode(n: Note) -> str:
    """The title on the first line, then the body (which may span lines)."""
    return n.title + "\n" + n.body


def decode(id: str, text: str) -> Note:
    i = text.find("\n")
    if i < 0:
        raise ValueError(f"note {id} is damaged")
    return Note(id, text[:i], text[i + 1:])


def save_note(dir: str, n: Note) -> None:
    if not valid_id(n.id):
        raise ValueError(f"bad id {n.id}")
    if "\n" in n.title:
        raise ValueError("bad title")
    try:
        with open(note_path(dir, n.id), "w", encoding="utf-8") as f:
            f.write(encode(n))
    except OSError:
        raise ValueError(f"cannot save {n.id}") from None
    remember(dir, n.id)


def load_note(dir: str, id: str) -> Note:
    if not valid_id(id):
        raise ValueError(f"bad id {id}")
    try:
        with open(note_path(dir, id), encoding="utf-8") as f:
            text = f.read()
    except OSError:
        raise ValueError(f"no note {id}") from None
    return decode(id, text)


def recent_path(dir: str) -> str:
    return dir + "/recent.list"


def recent(dir: str) -> list[str]:
    """The ids of the notes most recently saved in `dir`, most recent first, at most 5."""
    try:
        with open(recent_path(dir), encoding="utf-8") as f:
            return [l for l in f.read().splitlines() if l]
    except FileNotFoundError:
        return []


def remember(dir: str, id: str) -> None:
    ids = [id] + [x for x in recent(dir) if x != id]
    with open(recent_path(dir), "w", encoding="utf-8") as f:
        f.write("\n".join(ids[:5]) + "\n")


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
