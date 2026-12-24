import assert from "node:assert";

export function rate_limit(times: number[], limit: number, window: number): boolean[] {
  assert(limit >= 1 && window >= 1);
  for (let i = 1; i < times.length; i++) {
    if (times[i] < times[i - 1]) throw new Error(`time goes backwards at index ${i}`);
  }
  const allowed: number[] = [];
  let head = 0;
  return times.map((t) => {
    while (head < allowed.length && allowed[head] <= t - window) head++;
    if (allowed.length - head < limit) {
      allowed.push(t);
      return true;
    }
    return false;
  });
}

export function check_quota(history: number[], limit: number, window: number): boolean {
  assert(limit >= 1 && window >= 1);
  const now = Date.now();
  for (let i = 1; i < history.length; i++) {
    if (history[i] < history[i - 1]) throw new Error(`history not sorted at index ${i}`);
  }
  if (history.some((u) => u > now)) throw new Error("history in the future");
  return history.filter((u) => now - window < u && u <= now).length < limit;
}
