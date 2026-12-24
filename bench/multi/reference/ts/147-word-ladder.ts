export interface Ladder {
  steps: number;
  ways: number;
}

function diff1(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let d = 0;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) d++;
  return d === 1;
}

export function one_letter_moves(word: string, words: string[]): string[] {
  const out = [...new Set(words.filter((w) => diff1(word, w)))];
  out.sort((x, y) => (x < y ? -1 : x > y ? 1 : 0));
  return out;
}

export function ladder(start: string, goal: string, words: string[]): Ladder {
  if (start === goal) return { steps: 1, ways: 1 };
  const pool = new Set(words.filter((w) => w.length === start.length));
  if (!pool.has(goal)) return { steps: 0, ways: 0 };
  const dist = new Map<string, number>([[start, 1]]);
  const ways = new Map<string, number>([[start, 1]]);
  let frontier = [start];
  while (frontier.length > 0 && !dist.has(goal)) {
    const next: string[] = [];
    for (const u of frontier) {
      const du = dist.get(u)!;
      for (let i = 0; i < u.length; i++) {
        for (let code = 97; code < 123; code++) {
          const ch = String.fromCharCode(code);
          if (ch === u[i]) continue;
          const v = u.slice(0, i) + ch + u.slice(i + 1);
          if (!pool.has(v)) continue;
          if (!dist.has(v)) {
            dist.set(v, du + 1);
            ways.set(v, 0);
            next.push(v);
          }
          if (dist.get(v) === du + 1) ways.set(v, ways.get(v)! + ways.get(u)!);
        }
      }
    }
    frontier = next;
  }
  if (!dist.has(goal)) return { steps: 0, ways: 0 };
  return { steps: dist.get(goal)!, ways: ways.get(goal)! };
}
