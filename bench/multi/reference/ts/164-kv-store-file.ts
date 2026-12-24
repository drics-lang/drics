import { readFileSync, writeFileSync } from "node:fs";

const INT = /^-?[0-9]{1,12}$/;

export function apply_commands(lines: string[]): Map<string, string> {
  const store = new Map<string, string>();
  // per open transaction: key -> value before the transaction (undefined = absent)
  const undo: Map<string, string | undefined>[] = [];
  const change = (k: string, v: string | undefined) => {
    const top = undo[undo.length - 1];
    if (top && !top.has(k)) top.set(k, store.get(k));
    if (v === undefined) store.delete(k);
    else store.set(k, v);
  };
  lines.forEach((line, idx) => {
    const n = idx + 1;
    if (line === "" || line.startsWith("#")) return;
    const bad = () => new Error(`line ${n}: bad command`);
    if (line === "begin") {
      undo.push(new Map());
      return;
    }
    if (line === "commit" || line === "rollback") {
      const top = undo.pop();
      if (!top) throw new Error(`line ${n}: no transaction`);
      if (line === "rollback") {
        for (const [k, v] of top) {
          if (v === undefined) store.delete(k);
          else store.set(k, v);
        }
      } else if (undo.length > 0) {
        const outer = undo[undo.length - 1];
        for (const [k, v] of top) if (!outer.has(k)) outer.set(k, v);
      }
      return;
    }
    const sp = line.indexOf(" ");
    if (sp < 0) throw bad();
    const cmd = line.slice(0, sp);
    const rest = line.slice(sp + 1);
    if (cmd === "set") {
      const sp2 = rest.indexOf(" ");
      if (sp2 <= 0) throw bad();
      change(rest.slice(0, sp2), rest.slice(sp2 + 1));
    } else if (cmd === "del") {
      if (rest === "" || rest.includes(" ")) throw bad();
      change(rest, undefined);
    } else if (cmd === "incr") {
      const sp2 = rest.indexOf(" ");
      if (sp2 <= 0) throw bad();
      const k = rest.slice(0, sp2), num = rest.slice(sp2 + 1);
      if (!INT.test(num)) throw bad();
      const cur = store.get(k) ?? "0";
      if (!INT.test(cur)) throw new Error(`line ${n}: not an integer: ${k}`);
      const sum = Number(cur) + Number(num);
      change(k, String(sum === 0 ? 0 : sum));
    } else throw bad();
  });
  if (undo.length > 0) throw new Error("unclosed transaction");
  return store;
}

export function replay(commands_path: string, snapshot_path: string): string {
  let text: string;
  try {
    text = readFileSync(commands_path, "utf8");
  } catch {
    throw new Error("cannot read " + commands_path);
  }
  const lines = text.split("\n");
  if (lines[lines.length - 1] === "") lines.pop();
  const store = apply_commands(lines);
  const keys = [...store.keys()].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  const snap = keys.map((k) => `${k}=${store.get(k)}\n`).join("");
  try {
    writeFileSync(snapshot_path, snap, "utf8");
  } catch {
    throw new Error("cannot write " + snapshot_path);
  }
  try {
    return readFileSync(snapshot_path, "utf8");
  } catch {
    throw new Error("cannot read " + snapshot_path);
  }
}
