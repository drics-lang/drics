import { randomInt } from "node:crypto";

export function roll_dice(count: number, sides: number): number[] {
  if (count < 0) throw new Error("bad count");
  if (sides < 1) throw new Error("bad sides");
  const out: number[] = [];
  for (let i = 0; i < count; i++) out.push(randomInt(1, sides + 1));
  return out;
}
