export function parse_time12(text: string): number | null {
  const m = /^([0-9]{1,2}):([0-9]{2}) ([AaPp][Mm])$/.exec(text);
  if (!m) return null;
  const hour = Number(m[1]), minutes = Number(m[2]);
  if (hour < 1 || hour > 12 || minutes > 59) return null;
  const pm = m[3].toUpperCase() === "PM";
  return ((hour % 12) + (pm ? 12 : 0)) * 60 + minutes;
}
