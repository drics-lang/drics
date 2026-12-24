export function parse_ipv4(text: string): number {
  const parts = text.split(".");
  if (parts.length !== 4) throw new Error("expected 4 parts");
  let total = 0;
  parts.forEach((p, i) => {
    const k = i + 1;
    if (p === "") throw new Error(`empty part ${k}`);
    for (const c of p) if (c < "0" || c > "9") throw new Error(`bad character in part ${k}`);
    if (p.length > 1 && p[0] === "0") throw new Error(`leading zero in part ${k}`);
    if (p.length > 3 || Number(p) > 255) throw new Error(`part ${k} out of range`);
    total = total * 256 + Number(p);
  });
  return total;
}
