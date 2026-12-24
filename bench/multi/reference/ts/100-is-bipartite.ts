export function is_bipartite(n: number, edges: number[][]): boolean {
  const adj: number[][] = Array.from({ length: n }, () => []);
  for (const [a, b] of edges) {
    if (a === b) return false;
    adj[a].push(b);
    adj[b].push(a);
  }
  const colour: number[] = new Array(n).fill(-1);
  for (let s = 0; s < n; s++) {
    if (colour[s] !== -1) continue;
    colour[s] = 0;
    const queue = [s];
    for (let h = 0; h < queue.length; h++) {
      const u = queue[h];
      for (const v of adj[u]) {
        if (colour[v] === -1) {
          colour[v] = 1 - colour[u];
          queue.push(v);
        } else if (colour[v] === colour[u]) return false;
      }
    }
  }
  return true;
}
