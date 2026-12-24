export interface Customer {
  arrive: number;
  service: number;
}

export interface QueueStats {
  total_wait: number;
  max_wait: number;
  finish: number;
}

export function simulate_queue(customers: Customer[], tellers: number): QueueStats {
  if (tellers < 1) throw new Error("no tellers");
  const bad = customers.findIndex((c) => c.arrive < 0 || c.service < 1);
  if (bad >= 0) throw new Error(`bad customer ${bad}`);
  const order = customers.map((_, i) => i).sort((a, b) => customers[a].arrive - customers[b].arrive || a - b);
  const free: number[] = new Array(tellers).fill(0);
  const stats: QueueStats = { total_wait: 0, max_wait: 0, finish: 0 };
  for (const i of order) {
    const c = customers[i];
    let k = 0;
    for (let j = 1; j < tellers; j++) if (free[j] < free[k]) k = j;
    const start = Math.max(c.arrive, free[k]);
    free[k] = start + c.service;
    const wait = start - c.arrive;
    stats.total_wait += wait;
    stats.max_wait = Math.max(stats.max_wait, wait);
    stats.finish = Math.max(stats.finish, free[k]);
  }
  return stats;
}
