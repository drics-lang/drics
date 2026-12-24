export function parse_csv_line(line: string): string[] {
  const n = line.length;
  const fields: string[] = [];
  let i = 0;
  for (;;) {
    if (i < n && line[i] === '"') {
      i++;
      let buf = "";
      for (;;) {
        if (i >= n) throw new Error("unterminated quote");
        if (line[i] === '"') {
          if (line[i + 1] === '"') { buf += '"'; i += 2; }
          else { i++; break; }
        } else {
          buf += line[i++];
        }
      }
      if (i < n && line[i] !== ",") throw new Error(`expected comma at ${i}`);
      fields.push(buf);
    } else {
      const start = i;
      while (i < n && line[i] !== ",") {
        if (line[i] === '"') throw new Error(`quote in unquoted field at ${i}`);
        i++;
      }
      fields.push(line.slice(start, i));
    }
    if (i >= n) return fields;
    i++;
  }
}
