// (seed * 1103515245 + 12345) % 2^31 without losing precision in doubles.
function next(seed) {
  const hi = (seed * 16838) % 2147483648;
  const lo = seed * 20077;
  return ((hi * 65536) % 2147483648 + lo + 12345) % 2147483648;
}

function main() {
  const m = new Map();
  let seed = 7;
  let i = 0;
  while (i < 200000) {
    seed = next(seed);
    m.set(seed % 1000000, i);
    i += 1;
  }
  let hits = 0;
  let total = 0;
  seed = 7;
  i = 0;
  while (i < 200000) {
    seed = next(seed);
    const k = (seed + (i % 2)) % 1000000;
    if (m.has(k)) {
      hits += 1;
      total += m.get(k);
    }
    i += 1;
  }
  console.log(`${m.size} ${hits} ${total}`);
}
main();
