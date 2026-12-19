(() => {
  const KEY = "burnout.theme.v1",
    root = document.documentElement,
    media = matchMedia("(prefers-color-scheme: dark)"),
    valid = (v) => ["Dark", "Light", "System"].includes(v);
  let choice = "Dark",
    channel = null;
  try {
    const v = localStorage.getItem(KEY);
    if (valid(v)) choice = v;
  } catch (e) {
    try {
      const v = sessionStorage.getItem(KEY);
      if (valid(v)) choice = v;
    } catch (e) {}
  }
  const apply = () => {
    root.dataset.theme =
      choice === "System"
        ? media.matches
          ? "dark"
          : "light"
        : choice.toLowerCase();
    root.dataset.themeChoice = choice.toLowerCase();
    document.dispatchEvent(new CustomEvent("burnout:theme", { detail: choice }));
  };
  const set = (v, share = true) => {
    if (!valid(v)) return;
    choice = v;
    apply();
    try {
      localStorage.setItem(KEY, v);
    } catch (e) {
      try {
        sessionStorage.setItem(KEY, v);
      } catch (e) {}
    }
    if (share)
      try {
        channel?.postMessage(v);
      } catch (e) {}
  };
  apply();
  try {
    channel = new BroadcastChannel(KEY);
    channel.onmessage = (e) => set(e.data, false);
  } catch (e) {}
  window.addEventListener("storage", (e) => {
    if (e.key === KEY && valid(e.newValue)) {
      choice = e.newValue;
      apply();
    }
  });
  media.addEventListener("change", () => {
    if (choice === "System") apply();
  });
  window.addEventListener("pageshow", () => {
    try {
      const v = localStorage.getItem(KEY);
      if (valid(v)) choice = v;
    } catch (e) {}
    apply();
  });
  window.burnoutTheme = { set, get: () => choice };
})();
