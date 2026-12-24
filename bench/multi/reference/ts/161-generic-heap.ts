type Before<T> = (a: T, b: T) => boolean;

function heapPush<T>(h: T[], x: T, before: Before<T>): void {
  h.push(x);
  let i = h.length - 1;
  while (i > 0) {
    const p = (i - 1) >> 1;
    if (!before(h[i], h[p])) break;
    [h[i], h[p]] = [h[p], h[i]];
    i = p;
  }
}

function heapPop<T>(h: T[], before: Before<T>): T {
  const top = h[0];
  const last = h.pop()!;
  if (h.length > 0) {
    h[0] = last;
    let i = 0;
    for (;;) {
      const l = 2 * i + 1, r = l + 1;
      let b = i;
      if (l < h.length && before(h[l], h[b])) b = l;
      if (r < h.length && before(h[r], h[b])) b = r;
      if (b === i) break;
      [h[i], h[b]] = [h[b], h[i]];
      i = b;
    }
  }
  return top;
}

function medians<T>(xs: T[], less: (a: T, b: T) => boolean): T[] {
  const more: Before<T> = (a, b) => less(b, a);
  const lo: T[] = []; // max-heap: lower half
  const hi: T[] = []; // min-heap: upper half
  const out: T[] = [];
  for (const x of xs) {
    if (lo.length === 0 || !less(lo[0], x)) heapPush(lo, x, more);
    else heapPush(hi, x, less);
    if (lo.length > hi.length + 1) heapPush(hi, heapPop(lo, more), less);
    else if (hi.length > lo.length) heapPush(lo, heapPop(hi, less), more);
    out.push(lo[0]);
  }
  return out;
}

export function running_medians_int(xs: number[]): number[] {
  return medians(xs, (a, b) => a < b);
}

function cpLess(a: string, b: string): boolean {
  const x = Array.from(a), y = Array.from(b);
  for (let i = 0; i < Math.min(x.length, y.length); i++) {
    const c = x[i].codePointAt(0)!, d = y[i].codePointAt(0)!;
    if (c !== d) return c < d;
  }
  return x.length < y.length;
}

export function running_medians_str(xs: string[]): string[] {
  return medians(xs, cpLess);
}
