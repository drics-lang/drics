export interface Cycle {
  tail: number;
  length: number;
}

export function find_cycle(start: number, f: (a: number) => number): Cycle {
  const index = new Map<number, number>();
  let x = start;
  while (!index.has(x)) {
    index.set(x, index.size);
    x = f(x);
  }
  const tail = index.get(x)!;
  return { tail, length: index.size - tail };
}
