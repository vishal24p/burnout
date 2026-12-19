<main style="flex:1;min-width:0">
  <header class="page-head">
    <div><h1>Projects</h1></div>
    <div class="filters">
      <input
        type="search"
        id="search-projects"
        placeholder="Search projects"
        aria-label="Search projects"
      />
      <div class="calendar-wrap">
        <button
          class="control calendar-btn"
          id="date-trigger"
          aria-expanded="false"
        >
          <svg
            width="15"
            height="15"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.6"
            stroke-linecap="round"
          >
            <rect x="3" y="5" width="18" height="16" rx="3" /><path
              d="M7 3v4m10-4v4M3 10h18"
            />
          </svg><span id="date-label"></span><span
            style="transform:rotate(90deg)"
          >
            <svg
              width="12"
              height="12"
              viewBox="0 0 12 12"
              fill="none"
              stroke="currentColor"
              stroke-width="1.4"
            >
              <path d="m4 2 4 4-4 4" />
            </svg>
          </span>
        </button>
        <div class="date-pop" id="date-pop" hidden>
          <div class="date-inner">
            <div class="presets">
              <small style="padding:5px 10px">Date range</small><button
                class="preset"
                data-preset="Today"
              >
                Today
              </button><button class="preset chosen" data-preset="Last 7 days">
                Last 7 days
              </button><button class="preset" data-preset="Last 30 days">
                Last 30 days
              </button><button class="preset" data-preset="Last 90 days">
                Last 90 days
              </button><button class="preset" data-preset="Last 12 months">
                Last 12 months
              </button><button class="preset" data-preset="All time">
                All time
              </button><button class="preset" data-preset="Custom">
                Custom
              </button>
            </div>
            <div class="cal-main">
              <div class="month-head">
                <button
                  class="month-nav"
                  id="prev-month"
                  aria-label="Previous month"
                >
                  ‹
                </button><span id="month-title"></span><button
                  class="month-nav"
                  id="next-month"
                  aria-label="Next month"
                >
                  ›
                </button>
              </div>
              <div class="day-grid" id="day-grid"></div>
            </div>
          </div>
          <div class="date-footer">
            <span class="range-text" id="draft-label"></span>
            <div class="date-actions">
              <button class="control" id="date-cancel">Cancel</button><button
                class="control btn-primary"
                id="date-apply"
              >
                Apply
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  </header>
  <div id="content">
    <div class="project-row head">
      <span>Project</span><span>Sessions</span><span>Tokens</span><span>
        Est. credits
      </span>
    </div>
    <div
      class="project-list"
      role="region"
      aria-label="Projects list"
      tabindex="0"
    >
      <a
        href="#"
        class="project-row"
        data-project="0"
        title="Open project"
        data-doop-on="click"
        data-doop-action="navigate:uYW772Ex3_"
      >
        <div style="display:flex;align-items:center;gap:12px;min-width:0">
          <div class="folder">
            <svg
              width="19"
              height="19"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
            >
              <path d="M3 6h7l2 2h9v12H3z" />
            </svg>
          </div>
          <div style="min-width:0">
            <span class="primary"></span><span class="meta"></span>
          </div>
        </div>
        <span class="mono" data-val="sessions"></span><span
          class="mono"
          data-val="tokens"
        ></span><span class="mono" data-val="credits"></span>
      </a>
      <section
        class="state-placeholder"
        id="no-monitored-projects"
        hidden
        role="status"
      >
        <svg
          class="state-icon"
          viewBox="0 0 40 40"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M6 12h11l4 4h13v16H6z" /><path d="M6 12V8h11l4 4h13v4" />
        </svg>
        <h2>No monitored projects yet</h2>
        <p>Open a project in Codex, then allow monitoring when Burnout asks.</p>
        <div class="state-actions">
          <button
            class="state-btn primary"
            data-doop-on="click"
            data-doop-action="navigate:In-frBcgdR"
          >
            Open Settings
          </button>
        </div>
      </section>
      <p id="project-empty" class="project-empty" hidden>
        No matching projects
      </p>
    </div>
  </div>
</main>
