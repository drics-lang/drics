import assert from "node:assert";

export interface Customer {
  arrive: number;
  service: number;
  vip: boolean;
}

export interface Visit {
  start: number;
  teller: number;
}

class Heap {
  a: number[][] = [];
  less(x: number[], y: number[]): boolean {
    for (let i = 0; i < x.length; i++) if (x[i] !== y[i]) return x[i] < y[i];
    return false;
  }
  push(v: number[]): void {
    const a = this.a;
    a.push(v);
    let i = a.length - 1;
    while (i > 0) {
      const p = (i - 1) >> 1;
      if (!this.less(a[i], a[p])) break;
      [a[i], a[p]] = [a[p], a[i]];
      i = p;
    }
  }
  pop(): number[] {
    const a = this.a;
    const top = a[0];
    const last = a.pop()!;
    if (a.length > 0) {
      a[0] = last;
      let i = 0;
      for (;;) {
        const l = 2 * i + 1, r = l + 1;
        let m = i;
        if (l < a.length && this.less(a[l], a[m])) m = l;
        if (r < a.length && this.less(a[r], a[m])) m = r;
        if (m === i) break;
        [a[i], a[m]] = [a[m], a[i]];
        i = m;
      }
    }
    return top;
  }
  get size(): number { return this.a.length; }
}

function run(tellers: number, patience: number, customers: Customer[]): [Visit[], number[]] {
  assert(tellers >= 1 && patience >= 0);
  for (const c of customers) assert(c.arrive >= 0 && c.service >= 1);
  const order = customers.map((_, i) => i).sort((x, y) => customers[x].arrive - customers[y].arrive || x - y);
  const free = new Heap();
  for (let k = 0; k < tellers; k++) free.push([k]);
  const busy = new Heap(), vips = new Heap(), regs = new Heap();
  const out: Visit[] = new Array(customers.length);
  const used = new Array<number>(tellers).fill(0);
  let k = 0;
  while (k < order.length || vips.size > 0 || regs.size > 0) {
    let t = k < order.length ? customers[order[k]].arrive : Infinity;
    if ((vips.size > 0 || regs.size > 0) && busy.size > 0 && busy.a[0][0] < t) t = busy.a[0][0];
    while (busy.size > 0 && busy.a[0][0] <= t) free.push([busy.pop()[1]]);
    while (k < order.length && customers[order[k]].arrive === t) {
      const i = order[k++];
      (customers[i].vip ? vips : regs).push([customers[i].arrive, i]);
    }
    while (free.size > 0 && (vips.size > 0 || regs.size > 0)) {
      let pick: Heap;
      const regPriority = regs.size > 0 && t - regs.a[0][0] >= patience;
      if (vips.size > 0 && regPriority) pick = regs.less(regs.a[0], vips.a[0]) ? regs : vips;
      else if (vips.size > 0) pick = vips;
      else pick = regs;
      const i = pick.pop()[1];
      const tel = free.pop()[0];
      out[i] = { start: t, teller: tel };
      used[tel] += customers[i].service;
      busy.push([t + customers[i].service, tel]);
    }
  }
  return [out, used];
}

export function serve_bank(tellers: number, patience: number, customers: Customer[]): Visit[] {
  return run(tellers, patience, customers)[0];
}

export function teller_busy(tellers: number, patience: number, customers: Customer[]): number[] {
  return run(tellers, patience, customers)[1];
}
