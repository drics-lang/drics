// (seed * 1103515245 + 12345) % 2^31 without losing precision in doubles.
function next(seed) {
  const hi = (seed * 16838) % 2147483648;
  const lo = seed * 20077;
  return ((hi * 65536) % 2147483648 + lo + 12345) % 2147483648;
}

// JavaScript has no priority queue in its standard library: a binary min-heap of [t, id] pairs.
function less(a, b) {
  return a[0] < b[0] || (a[0] === b[0] && a[1] < b[1]);
}

function push(h, x) {
  h.push(x);
  let i = h.length - 1;
  while (i > 0) {
    const p = (i - 1) >> 1;
    if (!less(h[i], h[p])) break;
    const t = h[i];
    h[i] = h[p];
    h[p] = t;
    i = p;
  }
}

function pop(h) {
  const top = h[0];
  const last = h.pop();
  if (h.length > 0) {
    h[0] = last;
    let i = 0;
    const n = h.length;
    for (;;) {
      const l = 2 * i + 1;
      const r = l + 1;
      let m = i;
      if (l < n && less(h[l], h[m])) m = l;
      if (r < n && less(h[r], h[m])) m = r;
      if (m === i) break;
      const t = h[i];
      h[i] = h[m];
      h[m] = t;
      i = m;
    }
  }
  return top;
}

function main() {
  const heap = [];
  let seed = 3;
  let nextId = 0;
  while (nextId < 1000) {
    seed = next(seed);
    push(heap, [Math.trunc(seed / 65536) % 1000, nextId]);
    nextId += 1;
  }
  let checksum = 0;
  let last = 0;
  for (let s = 0; s < 150000; s++) {
    const [t, id] = pop(heap);
    checksum = (checksum + t * (id % 7 + 1)) % 1000000007;
    last = t;
    seed = next(seed);
    push(heap, [t + 1 + Math.trunc(seed / 65536) % 1000, nextId]);
    nextId += 1;
  }
  console.log(`${checksum} ${last} ${heap.length}`);
}
main();
