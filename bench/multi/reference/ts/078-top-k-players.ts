export interface Score {
  name: string;
  points: number;
  time: number;
}

export function top_k(scores: Score[], k: number): string[] {
  const best = new Map<string, Score>();
  for (const s of scores) {
    const b = best.get(s.name);
    if (!b || s.points > b.points || (s.points === b.points && s.time < b.time)) best.set(s.name, s);
  }
  const ranked = [...best.values()].sort((x, y) => {
    if (x.points !== y.points) return y.points - x.points;
    if (x.time !== y.time) return x.time - y.time;
    return x.name < y.name ? -1 : x.name > y.name ? 1 : 0;
  });
  return ranked.slice(0, Math.max(0, k)).map((s) => s.name);
}
