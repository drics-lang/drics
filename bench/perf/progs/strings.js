function main() {
  let total = 0;
  for (let r = 0; r < 20; r++) {
    const parts = [];
    let i = 0;
    while (i < 20000) {
      parts.push("w" + String(i % 97) + "x");
      i += 1;
    }
    const text = parts.join(",");
    const words = text.split(",");
    for (const w of words) total += w.length;
    total += text.length;
  }
  console.log(String(total));
}
main();
