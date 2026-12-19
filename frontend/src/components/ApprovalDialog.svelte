<script>
  import { onMount, tick } from "svelte";

  let dialog = $state();
  let heading = $state();
  let current = $state(null);
  let busy = $state(false);
  let error = $state("");
  let decision = $state("");
  let previous;
  let timer;
  const queue = [];

  async function openNext() {
    if (current || !queue.length) return;
    current = queue.shift();
    error = "";
    decision = "";
    previous = document.activeElement;
    await tick();
    dialog.showModal();
    heading.focus({ preventScroll: true });
  }

  function show(project, save) {
    if (!project?.name?.trim()) return;
    const id = String(project.id || project.name);
    if (current?.id === id || queue.some(item => item.id === id)) return;
    queue.push({ id, name: project.name, save });
    void openNext();
  }

  function emit(type, extra = {}) {
    const { id, name } = current;
    window.dispatchEvent(new CustomEvent(type, { detail: { project: { id, name }, ...extra } }));
  }

  async function decide(approved) {
    if (!current || busy || decision) return;
    error = "";
    busy = true;
    try {
      if (current.save) {
        await current.save(approved);
      } else {
        emit("burnout:project-approval-decision", { approved });
        decision = approved ? "approved" : "ignored";
        timer = setTimeout(() => dialog.close(decision), 1000);
      }
    } catch {
      error = "Couldn't save your choice. Try again or decide later.";
    } finally {
      busy = false;
    }
  }

  function dismiss() {
    if (!current || busy) return;
    if (!decision) emit("burnout:project-approval-deferred");
    dialog.close(decision || "deferred");
  }

  function closed() {
    clearTimeout(timer);
    current = null;
    if (previous?.isConnected) previous.focus({ preventScroll: true });
    void openNext();
  }

  onMount(() => {
    const receive = (event) => show(event.detail);
    window.burnoutProjectApproval = { show };
    window.addEventListener("burnout:project-detected", receive);
    return () => {
      window.removeEventListener("burnout:project-detected", receive);
      delete window.burnoutProjectApproval;
      clearTimeout(timer);
    };
  });
</script>

<dialog
  bind:this={dialog}
  onclose={closed}
  oncancel={(event) => { event.preventDefault(); dismiss(); }}
  id="project-approval-dialog"
  aria-labelledby="approval-project-name"
  aria-describedby="approval-project-copy"
>
  <div class="approval-body">
    <div class="approval-header">
      <div class="approval-context">Monitor this project?</div>
      <button
        type="button"
        id="approval-close"
        aria-label="Close — decide later"
        title="Decide later"
        disabled={busy}
        onclick={dismiss}
      >
        <svg
          width="18"
          height="18"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          aria-hidden="true"
        >
          <path d="m6 6 12 12M18 6 6 18" />
        </svg>
      </button>
    </div>
    <h2 id="approval-project-name" tabindex="-1" bind:this={heading}>{current?.name ?? ""}</h2>
    <p id="approval-project-copy">
      {decision === "approved" ? "Monitoring approved" : decision === "ignored" ?
        "Monitoring not enabled" : current?.save ?
        "Allow Burnout to track recorded token usage for this project?" :
        "Allow Burnout to track token usage and estimated credits for this project?"}
    </p>
    {#if !decision}<div class="approval-actions">
      <button type="button" class="control" id="approval-ignore" disabled={busy} onclick={() => decide(false)}>
        Ignore
      </button><button
        type="button"
        class="control btn-primary"
        id="approval-approve"
        disabled={busy}
        onclick={() => decide(true)}
      >
        Allow monitoring
      </button>
    </div>{/if}
    <p id="approval-result" role="status" hidden={!error && !decision} data-result={decision || undefined}>
      {error || (decision === "approved" ? "✓ Approved" : decision === "ignored" ? "Ignored" : "")}
    </p>
  </div>
</dialog>
