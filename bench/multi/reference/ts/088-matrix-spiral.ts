export function spiral_order(grid: number[][]): number[] {
  const out: number[] = [];
  if (grid.length === 0) return out;
  const w = grid[0].length;
  if (grid.some((r) => r.length !== w)) throw new Error("ragged grid");
  let top = 0, bottom = grid.length - 1, left = 0, right = w - 1;
  while (top <= bottom && left <= right) {
    for (let c = left; c <= right; c++) out.push(grid[top][c]);
    for (let r = top + 1; r <= bottom; r++) out.push(grid[r][right]);
    if (top < bottom) for (let c = right - 1; c >= left; c--) out.push(grid[bottom][c]);
    if (left < right) for (let r = bottom - 1; r > top; r--) out.push(grid[r][left]);
    top++; bottom--; left++; right--;
  }
  return out;
}
