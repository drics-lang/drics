function fannkuch(n) {
  const perm1 = [];
  const count = [];
  for (let i = 0; i < n; i++) {
    perm1.push(i);
    count.push(0);
  }
  let maxFlips = 0;
  let checksum = 0;
  let permCount = 0;
  let r = n;
  for (;;) {
    while (r !== 1) {
      count[r - 1] = r;
      r -= 1;
    }
    const perm = perm1.slice();
    let flips = 0;
    let k = perm[0];
    while (k !== 0) {
      let i = 0;
      let j = k;
      while (i < j) {
        const t = perm[i];
        perm[i] = perm[j];
        perm[j] = t;
        i += 1;
        j -= 1;
      }
      flips += 1;
      k = perm[0];
    }
    maxFlips = Math.max(maxFlips, flips);
    if (permCount % 2 === 0) checksum += flips;
    else checksum -= flips;
    for (;;) {
      if (r === n) return [checksum, maxFlips];
      const perm0 = perm1[0];
      for (let i = 0; i < r; i++) perm1[i] = perm1[i + 1];
      perm1[r] = perm0;
      count[r] -= 1;
      if (count[r] > 0) break;
      r += 1;
    }
    permCount += 1;
  }
}

function main() {
  let checksum = 0;
  let maxFlips = 0;
  for (let rep = 0; rep < 3; rep++) {
    const [c, m] = fannkuch(8);
    checksum += c;
    maxFlips += m;
  }
  console.log(`${checksum} ${maxFlips}`);
}
main();
