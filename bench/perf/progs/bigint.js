function main() {
  const n = 20000;
  let f = 1n;
  for (let i = 1; i <= n; i++) f = f * BigInt(i);
  const digits = f.toString();
  let total = 0;
  for (let i = 0; i < digits.length; i++) total += digits.charCodeAt(i) - 48;
  console.log(`${digits.length} ${total}`);
}
main();
