export function parse_numbers(text: string): number[] {
  if (text.trim() === "") return [];
  return text.split(",").map((item) => {
    const s = item.trim();
    if (!/^[+-]?[0-9]+$/.test(s)) throw new Error(`invalid number: ${s}`);
    return Number(s);
  });
}
