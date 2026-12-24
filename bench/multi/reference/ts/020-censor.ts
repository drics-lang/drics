export function censor(text: string, banned: string[]): string {
  const bad = new Set(banned.map((b) => b.toLowerCase()));
  if (text === "") return "";
  return text
    .split(" ")
    .map((w) => (bad.has(w.toLowerCase()) ? "*".repeat([...w].length) : w))
    .join(" ");
}
