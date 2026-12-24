export function strip_comments(src: string): string {
  let out = "", i = 0, line = 1;
  const n = src.length;
  while (i < n) {
    const c = src[i];
    if (src.startsWith("//", i)) {
      const j = src.indexOf("\n", i);
      i = j < 0 ? n : j;
    } else if (src.startsWith("/*", i)) {
      const j = src.indexOf("*/", i + 2);
      if (j < 0) throw new Error("unterminated comment");
      for (let k = i; k < j; k++) if (src[k] === "\n") line++;
      out += " ";
      i = j + 2;
    } else if (c === '"' || c === "'") {
      let j = i + 1;
      for (;;) {
        if (j >= n || src[j] === "\n") throw new Error(`unterminated string on line ${line}`);
        if (src[j] === "\\") {
          j++;
          if (j < n && src[j] !== "\n") j++;
        } else if (src[j] === c) break;
        else j++;
      }
      out += src.slice(i, j + 1);
      i = j + 1;
    } else {
      if (c === "\n") line++;
      out += c;
      i++;
    }
  }
  return out;
}
