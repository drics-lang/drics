export type LockState = "Locked" | "Unlocked" | "Alarm";

export function lock_trace(code: number[], keys: number[]): LockState[] {
  const bad = keys.findIndex((k) => k < -1 || k > 9);
  if (bad >= 0) throw new Error(`bad key at ${bad}`);
  let state: LockState = "Locked";
  let buffer: number[] = [];
  let failures = 0;
  const out: LockState[] = [];
  for (const k of keys) {
    if (state === "Locked") {
      if (k === -1) {
        buffer = [];
      } else {
        buffer.push(k);
        if (buffer.length === code.length) {
          if (buffer.every((d, i) => d === code[i])) {
            state = "Unlocked";
            failures = 0;
          } else {
            failures++;
            if (failures === 3) state = "Alarm";
          }
          buffer = [];
        }
      }
    } else if (state === "Unlocked" && k === -1) {
      state = "Locked";
      buffer = [];
    }
    out.push(state);
  }
  return out;
}
