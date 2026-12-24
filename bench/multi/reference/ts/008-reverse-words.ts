export function reverse_words(text: string): string {
  return text.split(" ").filter((w) => w !== "").reverse().join(" ");
}
