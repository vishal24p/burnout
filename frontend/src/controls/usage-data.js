import { basename } from "./dom.js";

const hasDate = (timestamp) => {
  const match =
    /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2})(?:\.\d+)?)?(?:Z|[+-]\d{2}:\d{2})?$/.exec(
      timestamp,
    );
  if (
    !match ||
    Number(match[4]) > 23 ||
    Number(match[5]) > 59 ||
    Number(match[6] || 0) > 59 ||
    !Number.isFinite(Date.parse(timestamp))
  )
    return false;
  const date = new Date(
    Date.UTC(Number(match[1]), Number(match[2]) - 1, Number(match[3])),
  );
  return (
    date.getUTCFullYear() === Number(match[1]) &&
    date.getUTCMonth() === Number(match[2]) - 1 &&
    date.getUTCDate() === Number(match[3])
  );
};
export const projectRows = (data) =>
  Object.entries(data.usage.projects).map(([path, sessions]) => ({
    name: basename(path),
    path,
    id: path,
    sessions: sessions.map((s) => ({
      id: s.id,
      n:
        typeof s.title === "string" && s.title.trim()
          ? s.title
          : "Session " + s.id.slice(0, 8),
      date: hasDate(s.timestamp) ? s.timestamp.slice(0, 10) : "Unknown date",
      t: hasDate(s.timestamp) ? s.timestamp.slice(11, 16) : "",
      state: s.partial ? "Partial telemetry" : "Recorded",
      interrupted: s.latest_turn_interrupted === true,
      rows: s.usage.map((u) => [
        s.role || "Unknown role",
        u.model,
        u.effort,
        u.tokens / 1000,
        Number.isFinite(u.estimated_credits) ? u.estimated_credits : NaN,
      ]),
    })),
  }));
