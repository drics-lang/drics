import process from "node:process";

export function env_list(name: string, fallback: string[]): string[] {
  const value = process.env[name];
  if (value === undefined) return fallback;
  return value
    .split(",")
    .map((item) => item.replace(/^ +| +$/g, ""))
    .filter((item) => item !== "");
}
