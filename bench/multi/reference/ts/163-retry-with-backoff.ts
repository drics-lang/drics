import assert from "node:assert";

export interface Policy {
  max_attempts: number;
  base_delay: number;
  max_delay: number;
  budget: number;
}

export function retry_calls(call: (a: number) => string, policy: Policy): string[] {
  assert(policy.max_attempts >= 1 && policy.base_delay >= 0 && policy.max_delay >= 0 && policy.budget >= 0);
  const log: string[] = [];
  let waited = 0;
  let next = policy.base_delay;
  for (let k = 1; ; k++) {
    let v: string;
    try {
      v = call(k);
    } catch (e) {
      const m = (e as Error).message;
      if (m.startsWith("fatal:")) throw new Error(`fatal at attempt ${k}: ${m}`);
      if (k === policy.max_attempts) throw new Error(`gave up after ${k} attempts: ${m}`);
      const d = Math.min(next, policy.max_delay);
      if (waited + d > policy.budget) throw new Error(`budget exceeded at attempt ${k}: ${m}`);
      log.push(`attempt ${k}: failed ${m}, retry in ${d} ms`);
      waited += d;
      if (next < policy.max_delay) next *= 2;
      continue;
    }
    log.push(`attempt ${k}: ok ${v}`, `waited ${waited} ms`);
    return log;
  }
}
