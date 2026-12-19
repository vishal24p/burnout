export default function init() {
  (() => {
    const selector = ".project-list,.session-list-body,.usage-groups",
      root =
        document.querySelector("#content") ||
        document.querySelector("main") ||
        document.body;
    let raf = 0;
    const observed = new Set();
    const ro =
      typeof ResizeObserver !== "undefined"
        ? new ResizeObserver(schedule)
        : null;
    function put(el, key, value) {
      if (el.style.getPropertyValue(key) !== value)
        el.style.setProperty(key, value);
    }
    function paint(el) {
      const max = Math.max(0, el.scrollHeight - el.clientHeight),
        top = Math.max(0, Math.min(max, el.scrollTop)),
        height = Math.min(60, el.clientHeight / 3);
      const bottom = Math.max(0, max - top);
      const active = max > 1 && height > 0 && (top > 0 || bottom > 0);
      const flag = active ? "active" : "off";
      if (el.dataset.topFade !== flag) el.dataset.topFade = flag;
      if (!active) return;
      const style = getComputedStyle(el);
      const rail = Math.max(
        0,
        el.offsetWidth -
          el.clientWidth -
          (parseFloat(style.borderLeftWidth) || 0) -
          (parseFloat(style.borderRightWidth) || 0),
      );
      put(el, "--scroll-edge-alpha", String(Math.max(0, 1 - top / height)));
      put(
        el,
        "--scroll-bottom-alpha",
        String(Math.max(0, 1 - bottom / height)),
      );
      put(el, "--scroll-edge-height", height + "px");
      put(el, "--scroll-edge-rail", rail + "px");
    }
    function update() {
      raf = 0;
      const panes = new Set(document.querySelectorAll(selector));
      for (const p of observed)
        if (!panes.has(p)) {
          ro?.unobserve(p);
          observed.delete(p);
        }
      for (const p of panes) {
        if (!observed.has(p)) {
          observed.add(p);
          ro?.observe(p);
          if (!p.hasAttribute("tabindex")) p.tabIndex = 0;
          if (!p.hasAttribute("aria-label"))
            p.setAttribute(
              "aria-label",
              p.matches(".session-list-body")
                ? "Sessions list"
                : p.matches(".usage-groups")
                  ? "Usage breakdown"
                  : "Projects list",
            );
          if (!p.hasAttribute("role")) p.setAttribute("role", "region");
        }
        paint(p);
      }
    }
    function schedule() {
      if (!raf) raf = requestAnimationFrame(update);
    }
    document.addEventListener(
      "scroll",
      (e) => {
        if (e.target instanceof Element && e.target.matches(selector))
          schedule();
      },
      { capture: true, passive: true },
    );
    root.addEventListener("input", schedule);
    root.addEventListener("toggle", schedule, true);
    window.addEventListener("resize", schedule);
    if (typeof MutationObserver !== "undefined")
      new MutationObserver((records) => {
        if (
          records.some(
            (r) =>
              r.type === "attributes" ||
              [...r.addedNodes, ...r.removedNodes].some(
                (n) => n.nodeType === 1,
              ),
          )
        )
          schedule();
      }).observe(root, {
        subtree: true,
        childList: true,
        attributes: true,
        attributeFilter: ["open", "hidden"],
      });
    document.fonts?.ready.then(schedule);
    update();
  })();
}
