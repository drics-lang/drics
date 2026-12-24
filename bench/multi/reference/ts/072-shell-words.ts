export function shell_words(line: string): string[] {
  const words: string[] = [];
  let cur = "", inWord = false, i = 0;
  const n = line.length;
  while (i < n) {
    const c = line[i];
    if (c === " " || c === "\t") {
      if (inWord) { words.push(cur); cur = ""; inWord = false; }
      i++;
    } else if (c === "\\") {
      if (i + 1 >= n) throw new Error("trailing backslash");
      cur += line[i + 1];
      inWord = true;
      i += 2;
    } else if (c === "'") {
      const j = line.indexOf("'", i + 1);
      if (j < 0) throw new Error("unterminated single quote");
      cur += line.slice(i + 1, j);
      inWord = true;
      i = j + 1;
    } else if (c === '"') {
      i++;
      for (;;) {
        if (i >= n) throw new Error("unterminated double quote");
        const d = line[i];
        if (d === '"') { i++; break; }
        if (d === "\\" && i + 1 < n) {
          const e = line[i + 1];
          cur += e === '"' || e === "\\" ? e : d + e;
          i += 2;
        } else { cur += d; i++; }
      }
      inWord = true;
    } else {
      cur += c;
      inWord = true;
      i++;
    }
  }
  if (inWord) words.push(cur);
  return words;
}
