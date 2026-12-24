function main(): void {
  const xs: number[] = [];
  let x = 12345;
  for (let i = 0; i < 200000; i++) {
    x = (x * 48271) % 2147483647;
    xs.push(x);
  }
  xs.sort((a, b) => a - b);
  console.log(xs[0], xs[100000], xs[199999]);
}

main();
