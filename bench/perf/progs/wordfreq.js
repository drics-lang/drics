// (seed * 1103515245 + 12345) % 2^31 without losing precision in doubles.
function next(seed) {
  const hi = (seed * 16838) % 2147483648;
  const lo = seed * 20077;
  return ((hi * 65536) % 2147483648 + lo + 12345) % 2147483648;
}

function main() {
  const syl = ["ka", "lo", "mi", "ne", "ru", "sa", "to", "vi"];
  const words = [];
  let seed = 11;
  for (let i = 0; i < 200000; i++) {
    seed = next(seed);
    const r = Math.trunc(seed / 65536);
    const c = Math.trunc(r / 64) % 10;
    let w = syl[r % 8] + syl[Math.trunc(r / 8) % 8];
    if (c < 8) w = w + syl[c];
    words.push(w);
  }
  const text = words.join(" ");
  const counts = new Map();
  for (const w of text.split(/\s+/)) {
    if (w === "") continue;
    counts.set(w, (counts.get(w) || 0) + 1);
  }
  const keys = [...counts.keys()].sort();
  let checksum = 0;
  let best = 0;
  for (const w of keys) {
    const n = counts.get(w);
    checksum = (checksum * 31 + n) % 1000000007;
    best = Math.max(best, n);
  }
  console.log(`${counts.size} ${best} ${checksum}`);
}
main();
