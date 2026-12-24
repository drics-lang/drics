import assert from "node:assert";

function parseNum(word: string): number | null {
  return /^[+-]?[0-9]+$/.test(word) ? Number(word) : null;
}

export function lru(capacity: number, ops: string[]): number[] {
  assert(capacity > 0);
  const cache = new Map<number, number>();
  const results: number[] = [];
  ops.forEach((op, i) => {
    const n = i + 1;
    const words = op.split(/\s+/).filter((w) => w !== "");
    if (words.length === 0) throw new Error(`op ${n}: empty op`);
    const [cmd, ...rest] = words;
    if (cmd !== "put" && cmd !== "get") throw new Error(`op ${n}: unknown command: ${cmd}`);
    if (rest.length !== (cmd === "put" ? 2 : 1)) throw new Error(`op ${n}: wrong number of arguments`);
    const nums = rest.map((w) => {
      const v = parseNum(w);
      if (v === null) throw new Error(`op ${n}: bad number: ${w}`);
      return v;
    });
    const key = nums[0];
    if (cmd === "put") {
      cache.delete(key);
      cache.set(key, nums[1]);
      if (cache.size > capacity) cache.delete(cache.keys().next().value!);
    } else if (cache.has(key)) {
      const v = cache.get(key)!;
      cache.delete(key);
      cache.set(key, v);
      results.push(v);
    } else {
      results.push(-1);
    }
  });
  return results;
}
