function a(i, j) {
  return 1.0 / (((i + j) * (i + j + 1)) / 2 + i + 1);
}
function mulAv(v, n) {
  const out = [];
  for (let i = 0; i < n; i++) {
    let s = 0.0;
    for (let j = 0; j < n; j++) s += a(i, j) * v[j];
    out.push(s);
  }
  return out;
}
function mulAtv(v, n) {
  const out = [];
  for (let i = 0; i < n; i++) {
    let s = 0.0;
    for (let j = 0; j < n; j++) s += a(j, i) * v[j];
    out.push(s);
  }
  return out;
}
function main() {
  const n = 150;
  let u = new Array(n).fill(1.0);
  let v = [];
  for (let r = 0; r < 10; r++) {
    v = mulAtv(mulAv(u, n), n);
    u = mulAtv(mulAv(v, n), n);
  }
  let vbv = 0.0, vv = 0.0;
  for (let i = 0; i < n; i++) {
    vbv += u[i] * v[i];
    vv += v[i] * v[i];
  }
  console.log(String(Math.trunc((vbv / vv) * 1000000000.0)));
}
main();
