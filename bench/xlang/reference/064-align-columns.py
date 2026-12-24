def align_columns(rows: list[list[str]], aligns: str) -> list[str]:
    for c in aligns:
        if c not in "lrc":
            raise ValueError(f"bad alignment {c}")
    ncols = max((len(r) for r in rows), default=0)
    widths = [0] * ncols
    for r in rows:
        for j, cell in enumerate(r):
            widths[j] = max(widths[j], len(cell))
    out = []
    for r in rows:
        cells = []
        for j in range(ncols):
            cell = r[j] if j < len(r) else ""
            a = aligns[j] if j < len(aligns) else "l"
            pad = widths[j] - len(cell)
            if a == "l":
                cells.append(cell + " " * pad)
            elif a == "r":
                cells.append(" " * pad + cell)
            else:
                left = pad // 2
                cells.append(" " * left + cell + " " * (pad - left))
        out.append("  ".join(cells).rstrip(" "))
    return out
