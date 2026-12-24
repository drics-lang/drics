export function common_prefix(words: string[]): string | null {
  if (words.length === 0) return null;
  let prefix = Array.from(words[0]);
  for (const w of words.slice(1)) {
    const cs = Array.from(w);
    let k = 0;
    while (k < prefix.length && k < cs.length && prefix[k] === cs[k]) k++;
    prefix = prefix.slice(0, k);
  }
  return prefix.join("");
}
