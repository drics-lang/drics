export type Block =
  | { kind: "Heading"; level: number; text: string }
  | { kind: "Para"; text: string }
  | { kind: "Bullets"; items: string[] }
  | { kind: "Code"; lines: string[] };

function trimSpaces(s: string): string {
  let a = 0;
  let b = s.length;
  while (a < b && s[a] === " ") a++;
  while (b > a && s[b - 1] === " ") b--;
  return s.slice(a, b);
}

function headingOf(line: string): Block | null {
  let k = 0;
  while (k < line.length && line[k] === "#") k++;
  if (k >= 1 && k <= 6 && line[k] === " ") return { kind: "Heading", level: k, text: trimSpaces(line.slice(k + 1)) };
  return null;
}

export function parse_blocks(src: string): Block[] {
  const lines = src.split("\n");
  const tabIdx = lines.findIndex((l) => l.includes("\t"));
  let opened = 0;
  lines.forEach((l, i) => { if (l === "```") opened = opened === 0 ? i + 1 : 0; });
  const tab = tabIdx + 1;
  if (tab > 0 && (opened === 0 || tab < opened)) throw new Error(`line ${tab}: tab character`);
  if (opened > 0) throw new Error(`line ${opened}: unclosed code block`);
  const blocks: Block[] = [];
  let para: string[] = [];
  let items: string[] = [];
  let code: string[] | null = null;
  const flush = () => {
    if (para.length > 0) { blocks.push({ kind: "Para", text: para.join(" ") }); para = []; }
    if (items.length > 0) { blocks.push({ kind: "Bullets", items }); items = []; }
  };
  for (const line of lines) {
    if (code !== null) {
      if (line === "```") { blocks.push({ kind: "Code", lines: code }); code = null; }
      else code.push(line);
      continue;
    }
    if (line === "```") { flush(); code = []; continue; }
    if (trimSpaces(line) === "") { flush(); continue; }
    const h = headingOf(line);
    if (h !== null) { flush(); blocks.push(h); }
    else if (line.startsWith("- ")) {
      if (para.length > 0) flush();
      items.push(trimSpaces(line.slice(2)));
    } else {
      if (items.length > 0) flush();
      para.push(trimSpaces(line));
    }
  }
  flush();
  return blocks;
}

function escape(s: string): string {
  return s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
}

export function render_inline(text: string): string {
  const out: string[] = [];
  let i = 0;
  while (i < text.length) {
    if (text[i] === "`") {
      const j = text.indexOf("`", i + 1);
      if (j > i + 1) { out.push("<code>" + escape(text.slice(i + 1, j)) + "</code>"); i = j + 1; }
      else { out.push("`"); i++; }
    } else if (text.startsWith("**", i)) {
      const j = text.indexOf("**", i + 2);
      if (j > i + 2) { out.push("<strong>" + render_inline(text.slice(i + 2, j)) + "</strong>"); i = j + 2; }
      else { out.push("**"); i += 2; }
    } else if (text[i] === "_") {
      const j = text.indexOf("_", i + 1);
      if (j > i + 1) { out.push("<em>" + render_inline(text.slice(i + 1, j)) + "</em>"); i = j + 1; }
      else { out.push("_"); i++; }
    } else {
      out.push(escape(text[i]));
      i++;
    }
  }
  return out.join("");
}

export function render_markdown(src: string): string {
  return parse_blocks(src).map((b) => {
    switch (b.kind) {
      case "Heading": return `<h${b.level}>${render_inline(b.text)}</h${b.level}>`;
      case "Para": return `<p>${render_inline(b.text)}</p>`;
      case "Bullets": return ["<ul>", ...b.items.map((t) => `<li>${render_inline(t)}</li>`), "</ul>"].join("\n");
      case "Code": return "<pre><code>" + b.lines.map(escape).join("\n") + "</code></pre>";
    }
  }).join("\n");
}
