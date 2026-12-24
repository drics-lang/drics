import assert from "node:assert";

export function run_stages(items: string[], stage_count: number, stage: (a: number, b: string) => string, max_failures: number): string[] {
  assert(stage_count >= 0 && max_failures >= 1);
  const vals = [...items];
  const failed: (string | null)[] = items.map(() => null);
  let failures = 0;
  for (let k = 0; k < stage_count; k++) {
    for (let i = 0; i < vals.length; i++) {
      if (failed[i] !== null) continue;
      try {
        vals[i] = stage(k, vals[i]);
      } catch (e) {
        const msg = (e as Error).message;
        failed[i] = `failed at stage ${k}: ${msg}`;
        failures++;
        if (failures === max_failures) throw new Error(`aborted at stage ${k} on item ${i}: ${msg}`);
      }
    }
  }
  return vals.map((v, i) => failed[i] ?? "ok " + v);
}
