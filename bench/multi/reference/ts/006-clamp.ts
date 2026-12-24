import assert from "node:assert";

export function clamp(value: number, low: number, high: number): number {
  assert(low <= high);
  if (value < low) return low;
  if (value > high) return high;
  return value;
}
