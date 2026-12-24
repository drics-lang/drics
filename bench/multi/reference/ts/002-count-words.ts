export function count_words(text: string): number {
  return text.split(" ").filter((w) => w !== "").length;
}
