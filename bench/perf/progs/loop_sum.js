function main() {
  let total = 0;
  let i = 0;
  while (i < 3000000) {
    total += (i % 7) * i;
    i += 1;
  }
  console.log(String(total));
}
main();
