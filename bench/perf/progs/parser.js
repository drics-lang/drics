function parseField(s) {
  let n = 0;
  if (s.length === 0) return { ok: false, err: "empty" };
  for (const c of s) {
    if (c < "0" || c > "9") return { ok: false, err: "bad digit " + c };
    n = n * 10 + (c.charCodeAt(0) - 48);
  }
  return { ok: true, value: n };
}
function parseLine(line) {
  let total = 0;
  for (const f of line.split(" ")) {
    const r = parseField(f);
    if (!r.ok) return r;
    total += r.value;
  }
  return { ok: true, value: total };
}
function main() {
  const lines = [];
  for (let i = 0; i < 1000; i++) {
    if (i % 10 === 0) lines.push(`${i} 12 x${i}`);
    else lines.push(`${i} 345 6789 ${i * 7}`);
  }
  let good = 0, bad = 0, total = 0;
  for (let r = 0; r < 100; r++) {
    for (const line of lines) {
      const res = parseLine(line);
      if (res.ok) {
        good += 1;
        total += res.value;
      } else bad += 1;
    }
  }
  console.log(`${good} ${bad} ${total}`);
}
main();
