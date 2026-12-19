export default function init() {
  (() => {
    const d = document.getElementById("project-approval-dialog"),
      name = d.querySelector("h2"),
      copy = d.querySelector("#approval-project-copy"),
      actions = d.querySelector(".approval-actions"),
      result = d.querySelector("#approval-result"),
      ignore = d.querySelector("#approval-ignore"),
      approve = d.querySelector("#approval-approve"),
      close = d.querySelector("#approval-close");
    let current = null,
      timer,
      previous = null,
      decision = null;
    const queue = [];
    function openNext() {
      if (d.open || !queue.length) return;
      current = queue.shift();
      decision = null;
      d.returnValue = "";
      previous = document.activeElement;
      name.textContent = current.name;
      copy.textContent =
        "Allow Burnout to track token usage and estimated credits for this project?";
      actions.hidden = false;
      actions.style.display = "";
      result.hidden = true;
      ignore.disabled = false;
      approve.disabled = false;
      d.showModal();
      name.focus({ preventScroll: true });
    }
    function request(project) {
      if (!project || typeof project.name !== "string" || !project.name.trim())
        return;
      const id = String(project.id || project.name);
      if (current?.id === id || queue.some((p) => p.id === id)) return;
      queue.push({ id, name: project.name });
      openNext();
    }
    function decide(approved) {
      if (!current || ignore.disabled) return;
      ignore.disabled = true;
      approve.disabled = true;
      decision = approved ? "approved" : "ignored";
      const project = current;
      window.dispatchEvent(
        new CustomEvent("burnout:project-approval-decision", {
          detail: { project, approved },
        }),
      );
      copy.textContent = approved
        ? "Monitoring approved"
        : "Monitoring not enabled";
      actions.style.display = "none";
      result.dataset.result = approved ? "approved" : "ignored";
      result.textContent = approved ? "✓ Approved" : "Ignored";
      result.hidden = false;
      timer = setTimeout(
        () => d.close(approved ? "approved" : "ignored"),
        1000,
      );
    }
    function dismiss() {
      if (current && !decision)
        window.dispatchEvent(
          new CustomEvent("burnout:project-approval-deferred", {
            detail: { project: current },
          }),
        );
      d.close(decision || "deferred");
    }
    close.onclick = dismiss;
    ignore.onclick = () => decide(false);
    approve.onclick = () => decide(true);
    d.addEventListener("cancel", (e) => {
      e.preventDefault();
      dismiss();
    });
    d.addEventListener("close", () => {
      clearTimeout(timer);
      current = null;
      if (previous?.isConnected) previous.focus({ preventScroll: true });
      openNext();
    });
    window.addEventListener("burnout:project-detected", (e) =>
      request(e.detail),
    );
    window.burnoutProjectApproval = { show: request };
  })();
}
