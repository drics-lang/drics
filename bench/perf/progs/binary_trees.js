// A tree is null (a leaf) or a node with two children.
function make(depth) {
  if (depth === 0) return { left: null, right: null };
  return { left: make(depth - 1), right: make(depth - 1) };
}

function check(t) {
  if (t === null) return 0;
  return 1 + check(t.left) + check(t.right);
}

function main() {
  const maxDepth = 13;
  const stretch = check(make(maxDepth + 1));
  const longLived = make(maxDepth);
  let total = 0;
  let depth = 4;
  let iterations = 2 ** maxDepth;
  while (depth <= maxDepth) {
    for (let i = 0; i < iterations; i++) total += check(make(depth));
    iterations = Math.trunc(iterations / 4);
    depth += 2;
  }
  console.log(`${stretch} ${total} ${check(longLived)}`);
}
main();
