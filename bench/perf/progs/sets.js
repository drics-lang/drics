// (seed * 1103515245 + 12345) % 2^31 without losing precision in doubles.
function next(seed) {
  const hi = (seed * 16838) % 2147483648;
  const lo = seed * 20077;
  return ((hi * 65536) % 2147483648 + lo + 12345) % 2147483648;
}

function main() {
  let seed = 9;
  let total = 0;
  let hits = 0;
  let commonSum = 0;
  for (let r = 0; r < 3; r++) {
    const a = new Set();
    const b = new Set();
    for (let k = 0; k < 40000; k++) {
      seed = next(seed);
      a.add(Math.trunc(seed / 16) % 100000);
      seed = next(seed);
      b.add(Math.trunc(seed / 16) % 100000);
    }
    const u = a.union(b);
    const x = a.intersection(b);
    const d = a.difference(b);
    total += u.size + 3 * x.size + 7 * d.size;
    for (const v of x) commonSum += v;
    for (let v = 0; v < 100000; v++) {
      if (a.has(v) && !b.has(v)) hits += 1;
    }
  }
  console.log(`${total} ${hits} ${commonSum}`);
}
main();
