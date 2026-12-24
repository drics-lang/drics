import posixpath


def include_target(line: str) -> str | None:
    """Return the target name if the line is an include directive, else None."""
    prefix = "#include "
    if not line.startswith(prefix):
        return None
    target = line[len(prefix):].strip(" \t")
    if not target or any(ch.isspace() for ch in target):
        return None
    return target


def _name(path: str) -> str:
    """The part of a path after its last '/'."""
    return path[path.rfind("/") + 1:]


def _target_path(path: str, target: str) -> str:
    """Path of an include target named in the file at `path`."""
    return path[:path.rfind("/") + 1] + target


def _cycle_message(chain: list[str], target_path: str) -> str:
    names = [_name(p) for p in chain] + [_name(target_path)]
    return "include cycle: " + " -> ".join(names)


def expand(path: str) -> str:
    """Return the text of the file with all includes expanded recursively."""
    out: list[str] = []
    chain: list[str] = []      # paths of the files being expanded, root first
    active: set[str] = set()   # the same paths, normalized
    frames = []                # one iterator of (line number, line) per file

    next_path = path
    error = f"cannot read {_name(path)}"

    while True:
        # Open next_path; `error` is the message to use if that fails.
        try:
            with open(next_path, encoding="utf-8", newline="") as f:
                text = f.read()
        except (OSError, ValueError):  # ValueError: bad encoding or NUL in path
            raise ValueError(error) from None
        chain.append(next_path)
        active.add(posixpath.normpath(next_path))
        frames.append(enumerate(text.splitlines(), 1))

        # Emit lines until another file has to be opened or all are finished.
        descend = False
        while frames and not descend:
            current = chain[-1]
            for number, line in frames[-1]:
                target = include_target(line)
                if target is None:
                    out.append(line + "\n")
                    continue
                next_path = _target_path(current, target)
                if posixpath.normpath(next_path) in active:
                    raise ValueError(_cycle_message(chain, next_path))
                error = f"{_name(current)} line {number}: cannot include {target}"
                descend = True
                break
            else:
                frames.pop()
                active.discard(posixpath.normpath(chain.pop()))

        if not descend:
            return "".join(out)


if __name__ == "__main__":
    assert include_target("#include   b.txt ") == "b.txt"
    assert include_target("#include\tb.txt") is None
    for bad in ("  #include b.txt", "#includeb.txt", "#include",
                "#include ", "#include a b"):
        assert include_target(bad) is None
    print("ok")
