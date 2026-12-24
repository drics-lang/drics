export interface Call {
  at: number;
  floor: number;
}

export interface Stop {
  tick: number;
  floor: number;
}

export function elevator_stops(start: number, calls: Call[]): Stop[] {
  const last = calls.reduce((m, c) => Math.max(m, c.at), -1);
  const pending = new Set<number>();
  let floor = start;
  let dir = 0;
  const stops: Stop[] = [];
  for (let t = 0; t <= last || pending.size > 0; t++) {
    for (const c of calls) if (c.at === t) pending.add(c.floor);
    if (pending.has(floor)) {
      pending.delete(floor);
      stops.push({ tick: t, floor });
    } else if (pending.size === 0) {
      dir = 0;
    } else {
      let above: number | null = null;
      let below: number | null = null;
      for (const f of pending) {
        if (f > floor && (above === null || f < above)) above = f;
        if (f < floor && (below === null || f > below)) below = f;
      }
      const keep = (dir === 1 && above !== null) || (dir === -1 && below !== null);
      if (!keep) {
        if (above !== null && below !== null) dir = above - floor <= floor - below ? 1 : -1;
        else dir = above !== null ? 1 : -1;
      }
      floor += dir;
    }
  }
  return stops;
}
