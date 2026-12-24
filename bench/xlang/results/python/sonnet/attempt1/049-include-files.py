"""Expand #include lines across files."""


def include_target(line: str) -> str | None:
    """Return the target name if line is an include directive, else None."""
    prefix = "#include "
    if not line.startswith(prefix):
        return None
    target = line[len(prefix):].strip(" \t")
    if not target or any(ch.isspace() for ch in target):
        return None
    return target


def _name(path: str) -> str:
    return path[path.rfind("/") + 1:]


def _target_path(path: str, target: str) -> str:
    return path[:path.rfind("/") + 1] + target


def _read_lines(path: str) -> list[str] | None:
    """Return the lines of the file at path, or None if it cannot be read."""
    try:
        with open(path, encoding="utf-8", newline="") as handle:
            return handle.read().splitlines()
    except (OSError, ValueError):
        return None


def expand(path: str) -> str:
    """Return the text of the file at path with all includes expanded."""
    lines = _read_lines(path)
    if lines is None:
        raise ValueError(f"cannot read {_name(path)}")

    # An explicit stack avoids any recursion limit on deep include chains.
    # Each frame is (path, remaining numbered lines, output pieces).
    stack = [(path, enumerate(lines, 1), [])]
    active = {path}
    # Finished expansions, so repeated includes are not expanded again.
    done: dict[str, str] = {}

    while True:
        current, remaining, output = stack[-1]
        for number, line in remaining:
            target = include_target(line)
            if target is None:
                output.append(line + "\n")
                continue

            child = _target_path(current, target)
            if child in active:
                chain = [_name(frame[0]) for frame in stack]
                chain.append(_name(child))
                raise ValueError("include cycle: " + " -> ".join(chain))
            if child in done:
                output.append(done[child])
                continue

            child_lines = _read_lines(child)
            if child_lines is None:
                raise ValueError(
                    f"{_name(current)} line {number}: cannot include {target}"
                )
            stack.append((child, enumerate(child_lines, 1), []))
            active.add(child)
            break
        else:
            text = "".join(output)
            stack.pop()
            active.remove(current)
            if not stack:
                return text
            done[current] = text
            stack[-1][2].append(text)
