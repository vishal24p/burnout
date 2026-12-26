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
export const addRowCredits = (total: number, value: number) =>
  Number.isFinite(value) ? total + value : total;

export const sumCredits = (rows: UsageRow[]) => {
  let total = 0;
  let any = false;
  for (const row of rows) {
    if (Number.isFinite(row[4])) {
      any = true;
      total = addRowCredits(total, row[4]);
    }
  }
  return any ? total : NaN;
};

export const totals = (rows: UsageRow[]) => {
  const tokens = rows.reduce((sum, row) => sum + row[3], 0);
  return [tokens, sumCredits(rows)] as [number, number];
};
