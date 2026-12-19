export const screens = {
  "01": () => import("./screens/Overview-route"),
  "02": () => import("./screens/Projects-route"),
  "03": () => import("./screens/Project-route"),
  "06": () => import("./screens/Settings-route"),
  "21": () => import("./screens/Setup-route"),
  "22": () => import("./screens/SettingsAlternate-route"),
  "23": () => import("./screens/Paused-route"),
  "24": () => import("./screens/ConfirmHistory-route"),
  "39": () => import("./screens/MissingSource-route"),
  "40": () => import("./screens/HistoryCleared-route"),
  "41": () => import("./screens/HistoryError-route"),
};
