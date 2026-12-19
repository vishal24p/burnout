<script lang="ts">
  let { title }: { title: string } = $props();
  let heading: HTMLHeadingElement;
  let track: HTMLSpanElement;
  let distance = $state(0);
  let scrolling = $state(false);
  let tooltip = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let motion: Animation | undefined;

  function stop() {
    clearTimeout(timer);
    motion?.cancel();
    scrolling = false;
    tooltip = false;
  }
  function measure() {
    stop();
    distance = Math.max(0, heading.scrollWidth - heading.clientWidth);
  }
  function start() {
    if (distance <= 1) return;
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) {
      tooltip = true;
      return;
    }
    timer = setTimeout(() => {
      scrolling = true;
      const shift = distance + 18;
      motion = track.animate(
        [{ transform: "translateX(0)" }, { transform: "translateX(-" + shift + "px)" }],
        { duration: Math.max(900, (shift / 70) * 1000), easing: "linear", fill: "forwards" },
      );
    }, 350);
  }
  function focusTooltip() {
    tooltip = distance > 1 && heading.matches(":focus-visible");
  }

  $effect(() => {
    title;
    measure();
  });
  $effect(() => {
    let active = true;
    const observer = typeof ResizeObserver !== "undefined" ? new ResizeObserver(measure) : null;
    observer?.observe(heading);
    document.fonts?.ready.then(() => { if (active) measure(); });
    return () => {
      active = false;
      observer?.disconnect();
      stop();
    };
  });
</script>

<svelte:window onkeydown={(event) => { if (event.key === "Escape" && event.target === heading) stop(); }} />

<!-- svelte-ignore a11y_no_static_element_interactions (Pointer only triggers supplemental title motion.) -->
<div class="session-heading" id="session-heading" class:has-overflow={distance > 1}
  class:is-scrolling={scrolling} onpointerenter={start}
  onpointerleave={() => { stop(); focusTooltip(); }}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (A clipped title can be focused to read its tooltip.) -->
  <h2 class="detail-title" id="full-session-title" bind:this={heading}
    tabindex={distance > 1 ? 0 : undefined}
    aria-describedby={distance > 1 ? "session-title-tooltip" : undefined}
    onfocus={focusTooltip} onblur={stop}>
    <span class="title-track" bind:this={track}>{title}</span>
  </h2>
  <div class="title-tooltip" id="session-title-tooltip" role="tooltip" hidden={!tooltip}>{title}</div>
</div>
