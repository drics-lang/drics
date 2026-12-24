function main() {
  const xs = [];
  for (let i = 0; i < 200000; i++) xs.push(i);
  let total = 0;
  for (let r = 0; r < 5; r++) {
    const k = r + 3;
    const ys = xs.map((x) => x * k + 1);
    const zs = ys.filter((y) => y % 3 !== 0);
    total += zs.reduce((acc, z) => (acc + z) % 1000000007, 0);
  }
  console.log(String(total));
}
main();
