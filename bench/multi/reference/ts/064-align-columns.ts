export function align_columns(rows: string[][], aligns: string): string[] {
  for (const c of aligns) if (!"lrc".includes(c)) throw new Error(`bad alignment ${c}`);
  const ncols = Math.max(0, ...rows.map((r) => r.length));
  const widths: number[] = new Array(ncols).fill(0);
  for (const r of rows) r.forEach((cell, j) => { widths[j] = Math.max(widths[j], cell.length); });
  return rows.map((r) => {
    const cells: string[] = [];
    for (let j = 0; j < ncols; j++) {
      const cell = r[j] ?? "";
      const a = aligns[j] ?? "l";
      const pad = widths[j] - cell.length;
      if (a === "l") cells.push(cell.padEnd(widths[j]));
      else if (a === "r") cells.push(cell.padStart(widths[j]));
      else {
        const left = Math.floor(pad / 2);
        cells.push(" ".repeat(left) + cell + " ".repeat(pad - left));
      }
    }
    return cells.join("  ").replace(/ +$/, "");
  });
}
