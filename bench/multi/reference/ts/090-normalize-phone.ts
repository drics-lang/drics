export function normalize_phone(text: string): string {
  let d = "";
  Array.from(text).forEach((c, i) => {
    if (c >= "0" && c <= "9") d += c;
    else if (" -.()".includes(c)) return;
    else if (c === "+" && i === 0) return;
    else throw new Error("bad character");
  });
  if (text.startsWith("+")) {
    if (d.length >= 8 && d.length <= 15) return "+" + d;
  } else if (d.length === 10) {
    return "+1" + d;
  } else if (d.length === 11 && d[0] === "1") {
    return "+" + d;
  }
  throw new Error("bad length");
}
