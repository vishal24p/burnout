export const daysAgo = (days) => {
  const d = new Date();
  d.setDate(d.getDate() - days);
  return [
    d.getFullYear(),
    String(d.getMonth() + 1).padStart(2, "0"),
    String(d.getDate()).padStart(2, "0"),
  ].join("-");
};
export const basename = (path) =>
  path.split(/[\\/]/).filter(Boolean).at(-1) || path;
