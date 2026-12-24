export interface Pos {
  x: number;
  y: number;
}

export interface RobotEnd {
  x: number;
  y: number;
  heading: Heading;
  blocked: number;
}

export type Heading = "North" | "East" | "South" | "West";

const CLOCKWISE: Heading[] = ["North", "East", "South", "West"];
const STEP: Record<Heading, [number, number]> = { North: [0, 1], East: [1, 0], South: [0, -1], West: [-1, 0] };

export function run_robot(width: number, height: number, obstacles: Pos[], commands: string): RobotEnd {
  const cmds = Array.from(commands);
  cmds.forEach((c, i) => {
    if (!"LRFB".includes(c)) throw new Error(`bad command ${c} at ${i}`);
  });
  const blockedCells = new Set(obstacles.map((p) => `${p.x},${p.y}`));
  let x = 0;
  let y = 0;
  let h = 0;
  let blocked = 0;
  for (const c of cmds) {
    if (c === "L") h = (h + 3) % 4;
    else if (c === "R") h = (h + 1) % 4;
    else {
      const [dx, dy] = STEP[CLOCKWISE[h]];
      const s = c === "B" ? -1 : 1;
      const nx = x + s * dx;
      const ny = y + s * dy;
      if (nx >= 0 && nx < width && ny >= 0 && ny < height && !blockedCells.has(`${nx},${ny}`)) {
        x = nx;
        y = ny;
      } else blocked++;
    }
  }
  return { x, y, heading: CLOCKWISE[h], blocked };
}
