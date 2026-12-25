import { projectRows, sessionGroups } from "../controls/usage-data.js";

type Project = ReturnType<typeof projectRows>[number];
type Session = Project["sessions"][number];

const dateOf = (session: Session) => session.date;
const sum = (sessions: Session[]) =>
  sessions.reduce(([tokens, credits], session) => {
    for (const row of session.rows) {
      tokens += Number(row[3]);
      const value = Number(row[4]);
      if (Number.isFinite(value)) credits += value;
    }
    return [tokens, credits];
  }, [0, 0]);
export const creditsText = (v: number) => Number.isFinite(v) ? v.toFixed(2) : "—";
export const tokensText = (v: number) =>
  v >= 1000 ? (v / 1000).toFixed(2).replace(/0$/, "") + "M" : v.toLocaleString() + "K";

export function rangeLabel(a: string, b: string) {
  if (a === "0000-01-01") return "All time";
  const first = new Date(a + "T12:00:00");
  const last = new Date(b + "T12:00:00");
  const short = (d: Date) => d.toLocaleDateString("en-US", { month: "short", day: "numeric" });
  if (a === b) return short(first) + ", " + first.getFullYear();
  if (first.getFullYear() !== last.getFullYear())
    return short(first) + ", " + first.getFullYear() + " – " + short(last) + ", " + last.getFullYear();
  return short(first) + " – " + (first.getMonth() === last.getMonth() ? last.getDate() : short(last)) + ", " + last.getFullYear();
}

const dayMs = 86400000;
const toMs = (s: string) => Date.parse(s + "T00:00:00Z");
const toISO = (t: number) => new Date(t).toISOString().slice(0, 10);
const shortDate = (s: string) =>
  new Date(toMs(s)).toLocaleDateString("en-US", { month: "short", day: "numeric", timeZone: "UTC" });
const monthDate = (s: string) =>
  new Date(toMs(s)).toLocaleDateString("en-US", { month: "short", year: "2-digit", timeZone: "UTC" });

export function overviewData(projects: Project[], start: string, end: string, live: boolean) {
  const visible = (project: Project) => project.sessions.filter(
    (session) => dateOf(session) >= start && dateOf(session) <= end,
  );
  const entries = projects.map((project) => ({ project, sessions: visible(project) }));
  const sessions = entries.flatMap((entry) => entry.sessions);
  const [tokens, credits] = sum(sessions);
  const metrics = [
    ["Recorded tokens", tokensText(tokens), "All approved projects"],
    ["Estimated credits", creditsText(credits), "OpenAI standard rates · 2026-12-18"],
    ["Sessions", String(entries.reduce((n, { project, sessions }) =>
      n + sessionGroups(project.sessions, sessions).length, 0)), live ? "Activity status unavailable" : sessions.filter(s => s.state === "Running").length + " running"],
    ["Projects", String(entries.filter((entry) => entry.sessions.length).length), "With activity"],
  ];
  return { metrics, sessions };
}

export const chartFrame = { width: 680, left: 40, right: 12, bottom: 244, top: 16 };
export function usageTrend(sessions: Session[], start: string, end: string, live: boolean) {
  const earliest = sessions.map(dateOf).sort()[0] || end;
  const from = start === "0000-01-01" ? earliest : start;
  const span = Math.max(1, Math.round((toMs(end) - toMs(from)) / dayMs) + 1);
  const unit = span <= 31 ? "Daily" : span <= 120 ? "Weekly" :
    span <= 730 ? "Monthly" : span <= 2922 ? "Quarterly" : "Yearly";
  const buckets = [];
  const finish = toMs(end);
  const sessionsByDate = new Map<string, Session[]>();
  for (const session of sessions) {
    const date = dateOf(session);
    const bucket = sessionsByDate.get(date) ?? [];
    if (!bucket.length) sessionsByDate.set(date, bucket);
    bucket.push(session);
  }
  for (let cursor = toMs(from); cursor <= finish && buckets.length < 500; ) {
    const d = new Date(cursor);
    const year = d.getUTCFullYear();
    const month = d.getUTCMonth();
    const next = unit === "Daily" ? cursor + dayMs :
      unit === "Weekly" ? cursor + ((8 - d.getUTCDay()) % 7 || 7) * dayMs :
      unit === "Monthly" ? Date.UTC(year, month + 1, 1) :
      unit === "Quarterly" ? Date.UTC(year, Math.floor(month / 3) * 3 + 3, 1) :
      Date.UTC(year + 1, 0, 1);
    const a = toISO(cursor);
    const b = toISO(Math.min(finish, next - dayMs));
    const items = [];
    for (const [date, sameDay] of sessionsByDate) {
      if (date >= a && date <= b) items.push(...sameDay);
    }
    const [tokens, credits] = sum(items);
    const range = a === b ? shortDate(a) : rangeLabel(a, b).replace(a.slice(0, 4) === b.slice(0, 4) ? /, \d{4}$/ : /$^/, "");
    const label = unit === "Monthly" ? monthDate(a) :
      unit === "Quarterly" ? "Q" + (Math.floor(month / 3) + 1) + " ’" + String(year).slice(-2) :
      unit === "Yearly" ? String(year) : shortDate(a);
    buckets.push({ a, b, tokens, credits, count: items.length, range, label, value: live ? tokens : credits });
    cursor = next;
  }
  const maxValue = Math.max(0, ...buckets.map((bucket) => bucket.value).filter(Number.isFinite));
  const raw = Math.max(1, maxValue / 4);
  const magnitude = 10 ** Math.floor(Math.log10(raw));
  const tick = [1, 2, 2.5, 5, 10].map(n => n * magnitude).find(n => n >= raw) ?? raw;
  const { width, left, right, bottom, top } = chartFrame;
  const step = (width - left - right) / Math.max(1, buckets.length);
  const barWidth = Math.min(54, step * (buckets.length > 20 ? 0.68 : 0.62));
  const labelEvery = unit === "Monthly" && buckets.length <= 12 ? 1 : Math.max(1, Math.ceil(buckets.length / 7));
  const axis = Array.from({ length: 5 }, (_, i) => ({
    y: bottom - ((bottom - top) * i) / 4,
    label: String(Number((tick * i).toFixed(1))),
  }));
  const bars = buckets.map((bucket, i) => {
    const x = left + i * step;
    const height = Number.isFinite(bucket.value) && bucket.value > 0
      ? bucket.value * (bottom - top) / (tick * 4) : 1;
    return {
      ...bucket, x, width: barWidth, height,
      barX: x + (step - barWidth) / 2,
      y: bottom - height,
      showLabel: i === 0 || i === buckets.length - 1 ||
        (i % labelEvery === 0 && (labelEvery === 1 || i < buckets.length - 2)),
      ariaLabel: bucket.range + ", " +
        (live ? tokensText(bucket.tokens) + " recorded tokens" : creditsText(bucket.credits) + " estimated credits") +
        ", " + bucket.count + " threads, " + tokensText(bucket.tokens) + " recorded tokens",
    };
  });
  return { unit, step, axis, bars };
}
