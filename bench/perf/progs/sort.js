// (seed * 1103515245 + 12345) % 2^31 without losing precision in doubles.
function next(seed) {
  const hi = (seed * 16838) % 2147483648;
  const lo = seed * 20077;
  return ((hi * 65536) % 2147483648 + lo + 12345) % 2147483648;
}

function main() {
  let total = 0;
  let seed = 42;
  for (let r = 0; r < 4; r++) {
    const xs = [];
    let i = 0;
    while (i < 200000) {
      seed = next(seed);
      xs.push(seed % 1000000);
      i += 1;
    }
    const ys = xs.slice().sort((a, b) => a - b);
    total += ys[0] + ys[100000] + ys[199999];
  }
  console.log(String(total));
}
main();
