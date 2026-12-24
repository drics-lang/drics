export function distinct_permutations(letters: string): string[] {
  const cs = Array.from(letters).sort();
  const out = [cs.join("")];
  const n = cs.length;
  for (;;) {
    let i = n - 2;
    while (i >= 0 && cs[i] >= cs[i + 1]) i--;
    if (i < 0) break;
    let j = n - 1;
    while (cs[j] <= cs[i]) j--;
    [cs[i], cs[j]] = [cs[j], cs[i]];
    const tail = cs.splice(i + 1).reverse();
    cs.push(...tail);
    out.push(cs.join(""));
  }
  return out;
}
