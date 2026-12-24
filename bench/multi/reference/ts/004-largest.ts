export function largest(xs: number[]): number | null {
  if (xs.length === 0) return null;
  return Math.max(...xs);
}
