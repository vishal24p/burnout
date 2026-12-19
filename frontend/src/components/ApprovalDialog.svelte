<dialog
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
    <h2 id="approval-project-name" tabindex="-1"></h2>
    <p id="approval-project-copy">
      Allow Burnout to track token usage and estimated credits for this project?
    </p>
    <div class="approval-actions">
      <button type="button" class="control" id="approval-ignore">
        Ignore
      </button><button
        type="button"
        class="control btn-primary"
        id="approval-approve"
      >
        Allow monitoring
      </button>
    </div>
    <p id="approval-result" role="status" hidden></p>
  </div>
</dialog>
