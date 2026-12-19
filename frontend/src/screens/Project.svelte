<main style="flex:1;min-width:0">
  <div class="crumb">
    <a
      class="back-arrow"
      href="#"
      data-doop-on="click"
      data-doop-action="navigate:9odAMehErl"
      aria-label="Back to projects"
      title="Back to projects"
    >
      <svg
        width="16"
        height="16"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.5"
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <path d="m12 5-7 7 7 7M5 12h15" />
      </svg>
    </a><a href="#" data-doop-on="click" data-doop-action="navigate:9odAMehErl">
      Projects
    </a><span>›</span><span></span>
  </div>
  <header class="page-head">
    <div><h1></h1></div>
    <div class="filters">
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
  <div id="content"></div>
</main>
