export function parse_duration(text: string): number {
  if (text === "") throw new Error("empty duration");
  let total = 0, digits = "", last = -1;
  for (const c of text) {
    if (c >= "0" && c <= "9") {
      digits += c;
    } else if ("hms".includes(c)) {
      if (digits === "") throw new Error("bad duration");
      const k = "hms".indexOf(c);
      if (k <= last) throw new Error("unit out of order");
      last = k;
      total += Number(digits) * [3600, 60, 1][k];
      digits = "";
    } else {
      throw new Error("bad duration");
    }
  }
  if (digits !== "") throw new Error("missing unit");
  return total;
}
