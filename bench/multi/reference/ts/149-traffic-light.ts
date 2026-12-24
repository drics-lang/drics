import assert from "node:assert";

export interface Car {
  at: number;
  lane: string;
}

const NAMES = ["NS green", "NS yellow", "EW green", "EW yellow"];

function run(green_ns: number, green_ew: number, yellow: number, cars: Car[], ticks: number): [number[], string[]] {
  assert(green_ns >= 1 && green_ew >= 1 && yellow >= 1 && ticks >= 0);
  for (const car of cars) assert(car.at >= 0 && ["N", "S", "E", "W"].includes(car.lane));
  const length = [green_ns, yellow, green_ew, yellow];
  const arrivals = new Map<number, number[]>();
  cars.forEach((car, i) => {
    if (!arrivals.has(car.at)) arrivals.set(car.at, []);
    arrivals.get(car.at)!.push(i);
  });
  // queues as arrays with head pointers
  const q = new Map<string, { items: number[]; head: number }>();
  for (const l of "NSEW") q.set(l, { items: [], head: 0 });
  const size = (l: string) => q.get(l)!.items.length - q.get(l)!.head;
  const left = new Array<number>(cars.length).fill(-1);
  const log: string[] = [];
  let phase = 0, remaining = green_ns;
  for (let t = 0; t < ticks; t++) {
    for (const i of arrivals.get(t) ?? []) q.get(cars[i].lane)!.items.push(i);
    log.push(NAMES[phase]);
    const green = phase === 0 || phase === 2;
    const road = phase === 0 ? "NS" : "EW", other = phase === 0 ? "EW" : "NS";
    if (green) {
      for (const l of road) {
        const lq = q.get(l)!;
        if (size(l) > 0) left[lq.items[lq.head++]] = t;
      }
    }
    remaining--;
    let change = remaining === 0;
    if (green && !change && size(road[0]) === 0 && size(road[1]) === 0 && (size(other[0]) > 0 || size(other[1]) > 0)) {
      change = true;
    }
    if (change) {
      phase = (phase + 1) % 4;
      remaining = length[phase];
    }
  }
  return [left, log];
}

export function traffic(green_ns: number, green_ew: number, yellow: number, cars: Car[], ticks: number): number[] {
  return run(green_ns, green_ew, yellow, cars, ticks)[0];
}

export function light_log(green_ns: number, green_ew: number, yellow: number, cars: Car[], ticks: number): string[] {
  return run(green_ns, green_ew, yellow, cars, ticks)[1];
}
