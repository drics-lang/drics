function main() {
  const stack = [];
  let total = 0;
  let i = 0;
  while (i < 2000000) {
    stack.push(i % 1000);
    if (i % 3 === 2) total += stack.pop();
    i += 1;
  }
  const snapshot = stack.slice();
  let j = 0;
  while (j < 600000) {
    stack[j] = 0;
    total += snapshot[j];
    j += 1;
  }
  while (stack.length > 0) total += stack.pop();
  console.log(`${total} ${snapshot.length} ${stack.length}`);
}
main();
