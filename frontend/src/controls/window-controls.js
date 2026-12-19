export function wireWindowControls() {
  const win = window.__TAURI__?.window?.getCurrentWindow();
  const bar = document.querySelector(".burnout-titlebar");
  if (!win || !bar) return;
  const max = bar.querySelector('[data-window-action="maximize"]');
  const syncMaximize = async () => {
    const maximized = await win.isMaximized();
    max.dataset.maximized = String(maximized);
    max.title = maximized ? "Restore" : "Maximize";
    max.setAttribute("aria-label", max.title);
  };
  const actions = {
    minimize: () => win.minimize(),
    maximize: async () => {
      await win.toggleMaximize();
      await syncMaximize();
    },
    close: () => win.close(),
  };
  bar.addEventListener("click", (event) => {
    const action = event.target.closest("button")?.dataset.windowAction;
    if (Object.hasOwn(actions, action))
      actions[action]().catch((error) =>
        console.error("Window control:", error),
      );
  });
  let resize;
  window.addEventListener("resize", () => {
    clearTimeout(resize);
    resize = setTimeout(() => syncMaximize().catch(console.error), 120);
  });
  syncMaximize().catch(console.error);
}
