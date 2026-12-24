export function count_of(items: string[], target: string): number {
  return items.filter((item) => item === target).length;
}
