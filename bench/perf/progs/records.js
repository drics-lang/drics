class Point {
  constructor(x, y) {
    this.x = x;
    this.y = y;
  }
}
function step(p, i) {
  return new Point(p.y, (p.x + p.y + i) % 1000003);
}
function main() {
  let p = new Point(1, 2);
  let total = 0;
  let i = 0;
  while (i < 1500000) {
    p = step(p, i);
    total += p.x;
    i += 1;
  }
  console.log(`${total} ${p.x} ${p.y}`);
}
main();
