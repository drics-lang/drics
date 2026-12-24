export interface Row {
  team: string;
  played: number;
  won: number;
  drawn: number;
  lost: number;
  scored: number;
  conceded: number;
  points: number;
}

const SCORE = /^([0-9]{1,2})-([0-9]{1,2})$/;

export function standings(results: string): Row[] {
  const rows = new Map<string, Row>();
  const matches: [string, string, number, number][] = [];
  results.split("\n").forEach((line, idx) => {
    const n = idx + 1;
    if (line.trim() === "") return;
    const words = line.trim().split(/\s+/);
    const at = words.map((w, i) => (SCORE.test(w) ? i : -1)).filter((i) => i >= 0);
    if (at.length !== 1 || at[0] === 0 || at[0] === words.length - 1) throw new Error(`line ${n}: bad result`);
    const i = at[0];
    const home = words.slice(0, i).join(" "), away = words.slice(i + 1).join(" ");
    const m = SCORE.exec(words[i])!;
    const g1 = Number(m[1]), g2 = Number(m[2]);
    if (home === away) throw new Error(`line ${n}: team plays itself`);
    matches.push([home, away, g1, g2]);
    for (const [t, f, a] of [[home, g1, g2], [away, g2, g1]] as [string, number, number][]) {
      let r = rows.get(t);
      if (!r) {
        r = { team: t, played: 0, won: 0, drawn: 0, lost: 0, scored: 0, conceded: 0, points: 0 };
        rows.set(t, r);
      }
      r.played++;
      r.scored += f;
      r.conceded += a;
      if (f > a) { r.won++; r.points += 3; }
      else if (f === a) { r.drawn++; r.points += 1; }
      else r.lost++;
    }
  });
  const base = (r: Row) => `${r.points}|${r.scored - r.conceded}|${r.scored}`;
  const h2h = new Map<string, number>();
  for (const t of rows.keys()) h2h.set(t, 0);
  for (const [h, a, g1, g2] of matches) {
    if (base(rows.get(h)!) !== base(rows.get(a)!)) continue;
    if (g1 > g2) h2h.set(h, h2h.get(h)! + 3);
    else if (g1 < g2) h2h.set(a, h2h.get(a)! + 3);
    else { h2h.set(h, h2h.get(h)! + 1); h2h.set(a, h2h.get(a)! + 1); }
  }
  return [...rows.values()].sort((x, y) =>
    y.points - x.points
    || (y.scored - y.conceded) - (x.scored - x.conceded)
    || y.scored - x.scored
    || h2h.get(y.team)! - h2h.get(x.team)!
    || (x.team < y.team ? -1 : x.team > y.team ? 1 : 0));
}
