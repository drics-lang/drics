export function slugify(text: string): string {
  return text.replace(/[A-Z]/g, (c) => c.toLowerCase())
    .split(/[^a-z0-9]+/)
    .filter((s) => s !== "")
    .join("-");
}
