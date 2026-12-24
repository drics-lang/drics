const SMALL = new Set(["a", "an", "and", "as", "at", "but", "by", "for", "in", "nor", "of", "on", "or", "the", "to"]);

function asciiLower(s: string): string {
  return s.replace(/[A-Z]/g, (c) => c.toLowerCase());
}

export function title_case(text: string): string {
  const parts = text.split(" ");
  const first = parts.findIndex((p) => p !== "");
  const last = parts.findLastIndex((p) => p !== "");
  return parts.map((p, i) => {
    if (p === "") return p;
    const w = asciiLower(p);
    const edge = i === first || i === last;
    if ((edge || !SMALL.has(w)) && w[0] >= "a" && w[0] <= "z") return w[0].toUpperCase() + w.slice(1);
    return w;
  }).join(" ");
}
