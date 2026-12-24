export function run_length(text: string): string {
  const cs = Array.from(text);
  let out = "";
  let i = 0;
  while (i < cs.length) {
    let j = i;
    while (j < cs.length && cs[j] === cs[i]) j++;
    out += cs[i] + String(j - i);
    i = j;
  }
  return out;
}
