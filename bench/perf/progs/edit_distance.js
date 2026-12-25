// (seed * 1103515245 + 12345) % 2^31 without losing precision in doubles.
function next(seed) {
  const hi = (seed * 16838) % 2147483648;
  const lo = seed * 20077;
  return ((hi * 65536) % 2147483648 + lo + 12345) % 2147483648;
}

function generate(n, seed) {
  const letters = ["a", "c", "g", "t"];
  const parts = [];
  for (let i = 0; i < n; i++) {
    seed = next(seed);
    parts.push(letters[Math.trunc(seed / 65536) % 4]);
  }
  return parts.join("");
}

function main() {
  const a = generate(900, 1);
  const b = generate(850, 2);
  const n = a.length;
  const m = b.length;
  const first = [];
  for (let j = 0; j <= m; j++) first.push(j);
  const table = [first];
  for (let i = 1; i <= n; i++) {
    const prev = table[i - 1];
    const row = [i];
    for (let j = 1; j <= m; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      row.push(Math.min(Math.min(prev[j] + 1, row[j - 1] + 1), prev[j - 1] + cost));
    }
    table.push(row);
  }
  let checksum = 0;
  for (let i = 0; i <= n; i++) checksum = (checksum * 31 + table[i][m]) % 1000000007;
  console.log(`${table[n][m]} ${checksum}`);
}
main();
