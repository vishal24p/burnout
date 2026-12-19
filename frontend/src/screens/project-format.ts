export type UsageRow = [role: string, model: string, effort: string, tokensK: number, credits: number];

export type Session = {
  id: string;
  n: string;
  t: string;
  d?: number;
  date?: string;
  rows: UsageRow[];
  state: string;
  parentId?: string | null;
  rootId?: string | null;
  role?: string | null;
  interrupted?: boolean;
};

export type Project = { id: string; name: string; path: string; sessions: Session[] };

export const formatCredits = (n: number) => Number.isFinite(n) ? n.toFixed(2) : "—";
export const formatTokens = (n: number) => n >= 1000
  ? (n / 1000).toFixed(2).replace(/0$/, "") + "M"
  : n.toLocaleString() + "K";
export const sessionDate = (s: Session) => s.date || "2026-11-" + String(s.d).padStart(2, "0");
export const usageRows = (sessions: Session[]) => sessions.flatMap(s => s.rows);
export const totals = (rows: UsageRow[]) =>
  rows.reduce(([tokens, credits], row) => [tokens + row[3], credits + row[4]], [0, 0]);
