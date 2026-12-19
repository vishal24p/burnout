export default function init() {
  (() => {
    const trigger = document.getElementById("sidebar-theme-trigger"),
      menu = document.getElementById("sidebar-theme-menu"),
      wrap = trigger.closest(".sidebar-theme-wrap"),
      options = [...menu.querySelectorAll("[data-theme-option]")];
    let open = false;
    function show(focus = false) {
      open = true;
      menu.hidden = false;
      trigger.setAttribute("aria-expanded", "true");
      if (focus)
        (
          options.find((b) => b.getAttribute("aria-checked") === "true") ||
          options[0]
        ).focus({ preventScroll: true });
    }
    function hide(restore = false) {
      open = false;
      menu.hidden = true;
      trigger.setAttribute("aria-expanded", "false");
      if (restore) trigger.focus({ preventScroll: true });
    }
    trigger.onclick = () => (open ? hide() : show(false));
    trigger.addEventListener("keydown", (e) => {
      if (["ArrowUp", "ArrowDown", "Enter", " "].includes(e.key)) {
        e.preventDefault();
        if (open && ["Enter", " "].includes(e.key)) hide(true);
        else show(true);
      } else if (e.key === "Escape" && open) {
        e.preventDefault();
        hide(true);
      }
    });
    menu.addEventListener("keydown", (e) => {
      const i = options.indexOf(document.activeElement);
      let next = -1;
      if (e.key === "ArrowDown") next = (i + 1) % options.length;
      else if (e.key === "ArrowUp")
        next = (i + options.length - 1) % options.length;
      else if (e.key === "Home") next = 0;
      else if (e.key === "End") next = options.length - 1;
      else if (e.key === "Escape") {
        e.preventDefault();
        hide(true);
        return;
      } else if (e.key === "Tab") {
        hide();
        return;
      }
      if (next >= 0) {
        e.preventDefault();
        options[next].focus({ preventScroll: true });
      }
    });
    options.forEach(
      (b) =>
        (b.onclick = () => {
          window.burnoutTheme.set(b.dataset.themeOption);
          hide(true);
        }),
    );
    document.addEventListener("pointerdown", (e) => {
      if (open && !wrap.contains(e.target)) hide();
    });
    wrap.addEventListener("focusout", (e) => {
      if (open && e.relatedTarget && !wrap.contains(e.relatedTarget)) hide();
    });
  })();
}
