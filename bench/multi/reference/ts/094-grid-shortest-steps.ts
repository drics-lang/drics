export function shortest_steps(grid: string[]): number | null {
  const h = grid.length;
  if (h === 0) return null;
  const w = grid[0].length;
  const dist: number[] = new Array(h * w).fill(-1);
  const queue: number[] = [];
  for (let r = 0; r < h; r++)
    for (let c = 0; c < w; c++)
      if (grid[r][c] === "S") {
        dist[r * w + c] = 0;
        queue.push(r * w + c);
      }
  for (let head = 0; head < queue.length; head++) {
    const cell = queue[head];
    const r = Math.floor(cell / w);
    const c = cell % w;
    if (grid[r][c] === "E") return dist[cell];
    for (const [dr, dc] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
      const nr = r + dr;
      const nc = c + dc;
      if (nr < 0 || nc < 0 || nr >= h || nc >= w || grid[nr][nc] === "#") continue;
      const k = nr * w + nc;
      if (dist[k] < 0) {
        dist[k] = dist[cell] + 1;
        queue.push(k);
      }
    }
  }
  return null;
}
