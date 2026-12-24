export type Light = "Red" | "Green" | "Yellow" | "Off";

export type Event = "Tick" | "Fault" | "Repair";

export function run_light(start: Light, events: Event[]): Light {
  let light = start;
  for (const e of events) {
    if (e === "Fault") light = "Off";
    else if (e === "Repair") light = light === "Off" ? "Red" : light;
    else if (light === "Red") light = "Green";
    else if (light === "Green") light = "Yellow";
    else if (light === "Yellow") light = "Red";
  }
  return light;
}
