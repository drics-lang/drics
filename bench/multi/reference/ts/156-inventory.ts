import assert from "node:assert";

export interface Report {
  sold: number;
  lost: number;
  spoiled: number;
  orders: number;
  stock: number;
}

function run(start: number, reorder_at: number, up_to: number, lead: number, shelf: number,
             demand: number[]): [Report, number[]] {
  assert(start >= 0 && reorder_at >= 0 && reorder_at < up_to && lead >= 1 && shelf >= 1);
  assert(demand.every((d) => d >= 0));
  const batches: number[][] = []; // [arrival day, quantity], oldest first
  let head = 0;
  if (start > 0) batches.push([0, start]);
  const due = new Map<number, number>();
  let onOrder = 0, stock = start;
  let sold = 0, lost = 0, spoiled = 0, orders = 0;
  const levels: number[] = [];
  demand.forEach((want, d) => {
    while (head < batches.length && batches[head][0] <= d - shelf) {
      spoiled += batches[head][1];
      stock -= batches[head][1];
      head++;
    }
    const q = due.get(d);
    if (q !== undefined) {
      due.delete(d);
      batches.push([d, q]);
      stock += q;
      onOrder -= q;
    }
    let take = Math.min(want, stock);
    sold += take;
    lost += want - take;
    stock -= take;
    while (take > 0) {
      const b = batches[head];
      if (b[1] <= take) { take -= b[1]; head++; } else { b[1] -= take; take = 0; }
    }
    if (stock + onOrder <= reorder_at) {
      const amount = up_to - stock - onOrder;
      due.set(d + lead, (due.get(d + lead) ?? 0) + amount);
      onOrder += amount;
      orders++;
    }
    levels.push(stock);
  });
  return [{ sold, lost, spoiled, orders, stock }, levels];
}

export function run_stock(start: number, reorder_at: number, up_to: number, lead: number, shelf: number,
                          demand: number[]): Report {
  return run(start, reorder_at, up_to, lead, shelf, demand)[0];
}

export function stock_by_day(start: number, reorder_at: number, up_to: number, lead: number, shelf: number,
                             demand: number[]): number[] {
  return run(start, reorder_at, up_to, lead, shelf, demand)[1];
}
