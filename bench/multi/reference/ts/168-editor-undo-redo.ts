export interface Editor {
  text: string;
  cursor: number;
  undo_depth: number;
  redo_depth: number;
}

type State = [string, number];

export function run_editor(commands: string[]): Editor {
  let text = "", cur = 0;
  const undo: State[] = [], redo: State[] = [];
  let prevType = false;
  commands.forEach((c, idx) => {
    let isType = false;
    const m = /^(left|right|backspace|delete) ([0-9]{1,6})$/.exec(c);
    if (c.startsWith("type ") && c.length > 5) {
      const t = c.slice(5);
      if (!prevType) undo.push([text, cur]);
      redo.length = 0;
      text = text.slice(0, cur) + t + text.slice(cur);
      cur += t.length;
      isType = true;
    } else if (m) {
      const n = Number(m[2]);
      if (m[1] === "left") cur = Math.max(0, cur - n);
      else if (m[1] === "right") cur = Math.min(text.length, cur + n);
      else if (m[1] === "backspace") {
        const a = Math.max(0, cur - n);
        if (a < cur) {
          undo.push([text, cur]);
          redo.length = 0;
          text = text.slice(0, a) + text.slice(cur);
          cur = a;
        }
      } else {
        const b = Math.min(text.length, cur + n);
        if (b > cur) {
          undo.push([text, cur]);
          redo.length = 0;
          text = text.slice(0, cur) + text.slice(b);
        }
      }
    } else if (c === "home") cur = 0;
    else if (c === "end") cur = text.length;
    else if (c === "undo") {
      const s = undo.pop();
      if (s) {
        redo.push([text, cur]);
        [text, cur] = s;
      }
    } else if (c === "redo") {
      const s = redo.pop();
      if (s) {
        undo.push([text, cur]);
        [text, cur] = s;
      }
    } else throw new Error(`command ${idx + 1}: bad command`);
    prevType = isType;
  });
  return { text, cursor: cur, undo_depth: undo.length, redo_depth: redo.length };
}
