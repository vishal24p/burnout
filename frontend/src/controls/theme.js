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
    const s = document.getElementById("sidebar-theme-current"),
      t = document.getElementById("sidebar-theme-trigger");
    if (s) s.textContent = choice;
    if (t) t.setAttribute("aria-label", "Theme: " + choice);
    document
      .querySelectorAll("[data-theme-option]")
      .forEach((b) =>
        b.setAttribute(
          "aria-checked",
          String(b.dataset.themeOption === choice),
        ),
      );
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
  document.addEventListener("burnout:ready", apply);
  window.addEventListener("pageshow", () => {
    try {
      const v = localStorage.getItem(KEY);
      if (valid(v)) choice = v;
    } catch (e) {}
    apply();
  });
  window.burnoutTheme = { set, get: () => choice };
})();
