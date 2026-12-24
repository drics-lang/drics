import assert from "node:assert";

export function word_wrap(text: string, width: number): string[] {
  assert(width >= 1);
  const pieces: string[] = [];
  for (const word of text.split(" ")) {
    for (let k = 0; k < word.length; k += width) pieces.push(word.slice(k, k + width));
  }
  const lines: string[] = [];
  let cur = "";
  for (const p of pieces) {
    if (cur === "") cur = p;
    else if (cur.length + 1 + p.length <= width) cur += " " + p;
    else { lines.push(cur); cur = p; }
  }
  if (cur !== "") lines.push(cur);
  return lines;
}
