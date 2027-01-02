// The days of a list that goes back further than today, by this computer's clock and time zone.

const dayOf = (at: Date) => new Date(at.getFullYear(), at.getMonth(), at.getDate());

/** "Yesterday", "Tuesday 22 December", or with the year if it's another one. */
function nameOf(day: Date, today: Date) {
  if (day.getTime() === new Date(today.getFullYear(), today.getMonth(), today.getDate() - 1).getTime()) return "Yesterday";
  const word = (what: Intl.DateTimeFormatOptions) => day.toLocaleDateString("en-GB", what);
  return `${word({ weekday: "long" })} ${day.getDate()} ${word({ month: "long" })}${day.getFullYear() === today.getFullYear() ? "" : ` ${day.getFullYear()}`}`;
}

/** "today" or "on 23 December", with the year if it's another one. */
export function onDay(at: number, now = new Date()) {
  const day = new Date(at);
  if (day.toDateString() === now.toDateString()) return "today";
  return `on ${day.getDate()} ${day.toLocaleDateString("en-GB", { month: "long" })}${day.getFullYear() === now.getFullYear() ? "" : ` ${day.getFullYear()}`}`;
}

/** Each line, newest first, and the day it begins if that's before today. One without a date is of the day of the one above it,
 *  and so is one that says it's later than that, because a clock was changed. */
export function byDay<L extends { date?: number }>(lines: readonly L[], now = new Date()): { day?: { key: string; name: string }; line: L }[] {
  const today = dayOf(now);
  let above = today;
  return lines.map((line) => {
    const day = line.date === undefined ? above : dayOf(new Date(line.date));
    if (day >= above) return { line };
    above = day;
    return { day: { key: `day ${day.getTime()}`, name: nameOf(day, today) }, line };
  });
}

/** "Today", "Yesterday", "27 Dec", and with the year if that's more than ten months ago. */
export function dayMade(at: number, now = new Date()) {
  const made = new Date(at), day = dayOf(made), today = dayOf(now);
  if (day.getTime() === today.getTime()) return "Today";
  if (day.getTime() === new Date(today.getFullYear(), today.getMonth(), today.getDate() - 1).getTime()) return "Yesterday";
  return `${made.getDate()} ${made.toLocaleDateString("en-GB", { month: "short" })}${day < new Date(today.getFullYear(), today.getMonth() - 10, today.getDate()) ? ` ${made.getFullYear()}` : ""}`;
}

/** "Today 14:05", "Yesterday 21:16", "27 Dec 18:30", and with the year as for the day. */
export function whenMade(at: number, now = new Date()) {
  const made = new Date(at);
  return `${dayMade(at, now)} ${String(made.getHours()).padStart(2, "0")}:${String(made.getMinutes()).padStart(2, "0")}`;
}
