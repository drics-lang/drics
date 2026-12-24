export function column_total(csv: string, column: string): number {
  if (csv.trim() === "") throw new Error("empty input");
  const lines = csv.split("\n");
  const header = lines[0].split(",").map((h) => h.trim());
  const idx = header.indexOf(column);
  if (idx < 0) throw new Error(`no column ${column}`);
  let total = 0, row = 0;
  for (const line of lines.slice(1)) {
    if (line.trim() === "") continue;
    row++;
    const cells = line.split(",");
    if (idx >= cells.length) throw new Error(`row ${row}: missing value`);
    const c = cells[idx].trim();
    if (!/^[+-]?[0-9]+$/.test(c)) throw new Error(`row ${row}: not a number`);
    total += Number(c);
  }
  return total;
}
