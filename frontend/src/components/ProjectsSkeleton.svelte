<section class="projects-skeleton live-loader">
      <header>
        <h1>Projects</h1>
        <button class="control" disabled>Date range</button>
      </header>
      <div>
        <div class="state-row skeleton-head">
          <span>Project</span><span>Sessions</span><span>Tokens</span><span>Est. credits</span>
        </div>
        {#each { length: 9 } as _}
          <div class="state-row" aria-hidden="true">
            <div class="skeleton-project">
              <span class="sk" style="width:36px;height:36px;flex:none"></span>
              <div class="skeleton-name">
                <span class="sk" style="width:140px"></span>
                <span class="sk" style="width:100px;height:12px"></span>
              </div>
            </div>
            <span class="sk" style="width:24px"></span>
            <span class="sk" style="width:60px"></span>
            <span class="sk" style="width:56px"></span>
          </div>
        {/each}
      </div>
      <p class="meta" role="status">Loading projects…</p>
    </section>

<style>
  .projects-skeleton {
    display: grid;
    gap: 24px;
    overflow: auto;
    min-width: 0;
    padding-bottom: 4px;
  }
  .projects-skeleton header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    min-height: 40px;
  }
  .projects-skeleton h1 {
    font: 500 var(--text-title, 28px)/40px var(--sans);
    letter-spacing: -.6px;
  }
  .projects-skeleton button:disabled {
    opacity: .5;
    cursor: default;
  }
  .state-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(44px, 92px) minmax(40px, 116px) minmax(56px, 128px);
    align-items: center;
    gap: clamp(8px, 2vw, 20px);
    min-height: 60px;
    padding: 12px 16px;
  }
  .state-row > span:not(:first-child) { justify-self: end; }
  .skeleton-head { min-height: 32px; color: var(--secondary); font-size: 12px; }
  .skeleton-project { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .skeleton-name { display: grid; gap: 8px; min-width: 0; }
  .sk { display: block; height: 14px; max-width: 100%; border-radius: 4px; background: var(--raised); }
</style>
