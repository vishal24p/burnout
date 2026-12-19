import { sessionGroups, usageScope } from "../controls/usage-data.js";
import { button, link, notice } from "../controls/live-states.js";

export default function init() {
  const burnout = window.burnout;
  const demo = {
    projects: [],
    view: "Project",
    projectIndex: 0,
    calendarOpen: false,
  };
  (async function app() {
    const { projects, view, projectIndex } = await burnout.setup(demo);
    const project = projects[projectIndex];
    const params = new URLSearchParams(location.search);
    const design = document.documentElement.dataset.designState;
    let start = burnout.boundary("2026-11-24", 6),
      end = burnout.boundary("2026-11-30", 0),
      draftStart = start,
      draftEnd = end,
      month = new Date(2026, 10, 1),
      mode = "Last 7 days",
      pick =
        project.sessions.find((s) => s.id === params.get("session")) ??
        (["sessionByRole", "sessionByModel"].includes(design)
          ? project.sessions.find((s) => s.date >= start && s.date <= end)
          : null) ??
        null,
      group =
        params.get("group") === "model" || design === "sessionByModel"
          ? "Model"
          : "Role";
    const $ = (s) => document.querySelector(s),
      fmt = (v) =>
        Number.isFinite(v) ? v.toFixed(2) : String.fromCodePoint(8212),
      tok = (v) =>
        v >= 1000
          ? (v / 1000).toFixed(2).replace(/0$/, "") + "M"
          : v.toLocaleString() + "K",
      date = (s) => s.date || "2026-11-" + String(s.d).padStart(2, "0"),
      visible = (p) =>
        p.sessions.filter((s) => date(s) >= start && date(s) <= end);
    const esc = (v) =>
      String(v)
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;");
    const allrows = (ss) => ss.flatMap((s) => s.rows),
      sum = (rows) => rows.reduce((a, r) => [a[0] + r[3], a[1] + r[4]], [0, 0]),
      sessions = () => projects.flatMap(visible);
    function rangeLabel(a, b) {
      if (a === "0000-01-01") return "All time";
      const x = new Date(a + "T12:00:00"),
        y = new Date(b + "T12:00:00"),
        f = (d) =>
          d.toLocaleDateString("en-US", { month: "short", day: "numeric" });
      if (a === b) return f(x) + ", " + x.getFullYear();
      if (x.getFullYear() !== y.getFullYear())
        return (
          f(x) + ", " + x.getFullYear() + " – " + f(y) + ", " + y.getFullYear()
        );
      return (
        f(x) +
        " – " +
        (x.getMonth() === y.getMonth() ? y.getDate() : f(y)) +
        ", " +
        y.getFullYear()
      );
    }
    function calRender() {
      const y = month.getFullYear(),
        m = month.getMonth(),
        n = new Date(y, m + 1, 0).getDate(),
        offset = (new Date(y, m, 1).getDay() + 6) % 7;
      $("#month-title").textContent = month.toLocaleDateString("en-US", {
        month: "long",
        year: "numeric",
      });
      let h =
        ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
          .map((x) => '<span class="dow">' + x + "</span>")
          .join("") + "<span></span>".repeat(offset);
      for (let d = 1; d <= n; d++) {
        let k =
            y +
            "-" +
            String(m + 1).padStart(2, "0") +
            "-" +
            String(d).padStart(2, "0"),
          c =
            (draftStart !== "0000-01-01" &&
            k >= draftStart &&
            k <= (draftEnd || draftStart)
              ? " in"
              : "") +
            (k === draftStart ? " start" : "") +
            (k === draftEnd ? " end" : "");
        h +=
          '<button class="day' +
          c +
          '" data-day="' +
          k +
          '" aria-label="' +
          k +
          '"' +
          (k > burnout.boundary("2026-11-30", 0) ? " disabled" : "") +
          ">" +
          d +
          "</button>";
      }
      $("#day-grid").innerHTML = h;
      $("#draft-label").textContent = rangeLabel(
        draftStart,
        draftEnd || draftStart,
      );
      document
        .querySelectorAll(".preset")
        .forEach((b) =>
          b.classList.toggle("chosen", b.dataset.preset === mode),
        );
      document.querySelectorAll("[data-day]").forEach(
        (b) =>
          (b.onclick = () => {
            const k = b.dataset.day;
            if (draftEnd) {
              draftStart = k;
              draftEnd = null;
            } else {
              if (k < draftStart) {
                draftEnd = draftStart;
                draftStart = k;
              } else draftEnd = k;
            }
            mode = "Custom";
            calRender();
          }),
      );
    }
    function close() {
      const p = $("#date-pop");
      if (p) {
        p.hidden = true;
        $("#date-trigger").setAttribute("aria-expanded", "false");
      }
    }
    if ($("#date-trigger")) {
      $("#date-trigger").onclick = () => {
        const p = $("#date-pop");
        if (!p.hidden) {
          close();
          return;
        }
        draftStart = start;
        draftEnd = end;
        month = new Date(end + "T12:00:00");
        month.setDate(1);
        calRender();
        p.hidden = false;
        $("#date-trigger").setAttribute("aria-expanded", "true");
      };
      $("#prev-month").onclick = () => {
        month.setMonth(month.getMonth() - 1);
        calRender();
      };
      $("#next-month").onclick = () => {
        if (month < new Date(burnout.boundary("2026-11-30", 0) + "T12:00:00")) {
          month.setMonth(month.getMonth() + 1);
          calRender();
        }
      };
      document.querySelectorAll(".preset").forEach(
        (b) =>
          (b.onclick = () => {
            mode = b.dataset.preset;
            draftEnd = burnout.boundary("2026-11-30", 0);
            if (mode === "Today") draftStart = draftEnd;
            else if (mode === "Last 7 days")
              draftStart = burnout.boundary("2026-11-24", 6);
            else if (mode === "Last 30 days")
              draftStart = burnout.boundary("2026-11-01", 29);
            else if (mode === "Last 90 days")
              draftStart = burnout.boundary("2026-09-02", 89);
            else if (mode === "Last 12 months")
              draftStart = burnout.boundary("2025-12-01", 364);
            else if (mode === "All time") draftStart = "0000-01-01";
            else {
              draftStart = start;
              draftEnd = null;
            }
            month = new Date(draftEnd + "T12:00:00");
            month.setDate(1);
            calRender();
          }),
      );
      $("#date-apply").onclick = () => {
        start = draftStart;
        end = draftEnd || draftStart;
        $("#date-label").textContent = rangeLabel(start, end);
        pick = null;
        close();
        render();
      };
      $("#date-cancel").onclick = close;
      document.addEventListener("keydown", (e) => {
        if (e.key === "Escape") close();
      });
      document.addEventListener("pointerdown", (e) => {
        if (!e.target.closest(".calendar-wrap")) close();
      });
    }
    const metrics = (items) =>
      '<div class="metrics">' +
      items
        .map(
          ([n, v, d]) =>
            '<div><span class="secondary">' +
            n +
            '</span><div class="metric">' +
            v +
            '</div><span class="meta">' +
            d +
            "</span></div>",
        )
        .join("") +
      "</div>";
    function overview() {
      const ss = sessions(),
        [t, c] = sum(allrows(ss)),
        active = ss.filter((s) => s.state === "Running").length;
      $("#content").innerHTML =
        metrics([
          ["Recorded tokens", tok(t), "All approved projects"],
          ["Estimated credits", fmt(c), "OpenAI standard rates · 2026-12-18"],
          [
            "Sessions",
            String(families.length),
            burnout.live ? "Activity status unavailable" : active + " running",
          ],
          [
            "Projects",
            String(projects.filter((p) => visible(p).length).length),
            "With activity",
          ],
        ]) +
        '<div class="columns"><section class="panel"><div class="row"><h2>Usage over time</h2><span class="meta">Estimated credits</span></div><div id="plot" style="margin-top:20px"></div><p class="section-note">Estimates use local rates, not actual quota deductions.</p></section><section class="panel"><h2>Account allowance</h2><span class="meta">Account-level</span><div class="row" style="margin-top:28px"><span>5-hour window</span><span class="mono">82% left</span></div><div class="mini-bar" style="margin-bottom:8px"><span style="width:82%;background:#99999e"></span></div><small>Resets in 2 hr 18 min</small><div class="row" style="margin-top:24px"><span>Weekly window</span><span class="mono">64% left</span></div><div class="mini-bar" style="margin-bottom:8px"><span style="width:64%;background:#77777d"></span></div><small>Resets on Dec 3</small><p class="section-note">Not attributed to projects or agents.</p></section></div><section class="group"><div class="row"><div><h2 class="subheading">Explore your projects</h2><p class="meta" style="margin-top:4px">Open a project to view its sessions, models and roles.</p></div><a href="#" class="control" data-doop-on="click" data-doop-action="navigate:9odAMehErl">Open projects</a></div></section>';
      let ds = [];
      for (let d = 24; d <= 30; d++) {
        const k = "2026-11-" + d;
        if (k >= start && k <= end)
          ds.push([d, sum(allrows(ss.filter((s) => s.d === d)))[1]]);
      }
      const max = Math.max(5, ...ds.map((x) => x[1])),
        step = 620 / Math.max(1, ds.length);
      $("#plot").innerHTML = ds.length
        ? '<svg width="100%" height="270" viewBox="0 0 680 270" aria-label="Daily credits">' +
          [0, 1, 2, 3]
            .map(
              (i) =>
                '<path d="M42 ' +
                (28 + i * 62) +
                'H670" stroke="var(--line)"/><text x="30" y="' +
                (32 + i * 62) +
                '" text-anchor="end" fill="var(--muted)" font-size="11">' +
                ((max * (3 - i)) / 3).toFixed(0) +
                "</text>",
            )
            .join("") +
          ds
            .map(
              ([d, v], i) =>
                '<g><rect class="chartbar' +
                (i === ds.length - 1 ? " last" : "") +
                '" x="' +
                (48 + i * step + step * 0.2) +
                '" y="' +
                (214 - (v / max) * 186) +
                '" width="' +
                step * 0.58 +
                '" height="' +
                (v / max) * 186 +
                '" rx="4"><title>' +
                fmt(v) +
                ' estimated credits</title></rect><text x="' +
                (48 + i * step + step * 0.49) +
                '" y="242" text-anchor="middle" fill="var(--muted)" font-size="11">Nov ' +
                d +
                "</text></g>",
            )
            .join("") +
          "</svg>"
        : '<div class="empty-state">No activity in this date range</div>';
    }
    function directory() {
      if (burnout.live) {
        burnout.directory(projects, visible, sum, allrows, tok);
        return;
      }
      const query = ($("#search-projects")?.value || "").toLowerCase();
      $("#content").innerHTML =
        '<div class="project-row head"><span>Project</span><span>Sessions</span><span>Tokens</span><span>Est. credits</span><span></span></div>' +
        projects
          .filter((p) => p.name.toLowerCase().includes(query))
          .map((p) => {
            const ss = visible(p),
              [t, c] = sum(allrows(ss));
            return (
              '<a href="#" data-doop-on="click" data-doop-action="navigate:' +
              p.id +
              '" class="project-row"><div style="display:flex;align-items:center;gap:12px;min-width:0"><div class="folder"><svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M3 6h7l2 2h9v12H3z"/></svg></div><div style="min-width:0"><span class="primary">' +
              esc(p.name) +
              '</span><span class="meta">' +
              esc(p.path) +
              '</span></div></div><span class="mono">' +
              ss.length +
              '</span><span class="mono">' +
              tok(t) +
              '</span><span class="mono">' +
              fmt(c) +
              '</span><span class="meta" style="text-align:right">›</span></a>'
            );
          })
          .join("") +
        '<div class="section-note" style="padding:8px 16px">Usage reflects the selected date range. Open a project for its full breakdown.</div><div class="group panel"><div class="row"><div><h2>Monitor this project?</h2><span class="meta"> · Approval required</span></div><div class="filters"><button class="control" id="ignore">Ignore</button><button class="control btn-primary" id="approve">Allow monitoring</button></div></div></div>';
      ["ignore", "approve"].forEach((k) => {
        let b = $("#" + k);
        b.onclick = () => {
          b.closest(".group").innerHTML =
            '<span class="secondary">' +
            (k === "approve" ? "Project approved" : "Project ignored") +
            "</span>";
        };
      });
    }
    const expandedFamilies = new Map();
    let rowScopes = new Map();
    function detail() {
      const ss = visible(project);
      if (pick !== null && !ss.includes(pick)) pick = null;
      if (!ss.length) {
        $("#content").replaceChildren(
          notice(
            "No sessions in this date range",
            "No usage was recorded for these dates.",
            [
              button("Change date range", () => $("#date-trigger").click()),
              link("Back to Projects", "?screen=02"),
            ],
          ),
        );
        return;
      }
      const families = sessionGroups(project.sessions, ss);
      const selectedFamily = families.find(({ root, children }) =>
        root === pick || children.includes(pick),
      );
      const mainThread = selectedFamily?.root;
      const recordedModels = new Map();
      if (mainThread && !mainThread.parentId) {
        for (const row of mainThread.rows) {
          recordedModels.set(row[1], (recordedModels.get(row[1]) ?? 0) + row[3]);
        }
      }
      const modelLabel = selectedFamily?.children.length
        ? "Recorded main-thread models"
        : "Recorded thread models";
      const modelInfo = !pick ? "" : mainThread?.parentId
        ? '<p class="meta">Parent thread not available in this project and period.</p>'
        : '<section class="main-thread-models" aria-label="' + modelLabel + '"><h3>' + modelLabel + '</h3>' +
          (mainThread
            ? '<p class="meta">' + esc(mainThread.n) +
              (mainThread.role ? ' · ' + esc(mainThread.role) : "") + '</p>'
            : "") +
          (recordedModels.size
            ? '<ul>' + [...recordedModels].map(([model, tokens]) => '<li><span>' +
              esc(model || "Unknown model") + '</span><span class="meta">' + esc(tok(tokens)) + ' tokens</span></li>').join("") + '</ul>'
            : '<p class="meta">No model usage recorded for this thread.</p>') +
          '</section>';
      const scoped = usageScope(pick, project.sessions, ss);
      const linked = pick ? scoped.length - 1 : 0;
      const partial = scoped.some((s) => s.state === "Partial telemetry");
      const rows = allrows(scoped),
        [t, c] = sum(rows),
        [pt, pc] = sum(allrows(ss)),
        idx = pick ? ss.indexOf(pick) : -1;
      const icon = (direction) =>
        '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="' +
        (direction === "prev" ? "m15 6-6 6 6 6" : "m9 6 6 6-6 6") +
        '"/></svg>';
      const stateLabel = (s) => {
        const running = s === "Running",
          complete = s === "Complete";
        const glyph = running
          ? '<span class="state-dot"></span>'
          : complete
            ? '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="m3.5 8 3 3 6-6"/></svg>'
            : '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"><circle cx="8" cy="8" r="4"/></svg>';
        return (
          '<span class="session-state ' +
          (running ? "running" : complete ? "complete" : "") +
          '"><span class="state-icon" aria-hidden="true">' +
          glyph +
          "</span>" +
          esc(s) +
          "</span>"
        );
      };
      const sessionButton = (s, i, ownRows = s.rows) =>
        '<button class="session-item ' +
        (pick === s ? "selected" : "") +
        '" data-session="' +
        i +
        '" aria-pressed="' +
        (pick === s) +
        '"><div class="row"><span class="session-title" title="' +
        esc(s.n) +
        '">' +
        esc(s.n) +
        '</span><span class="mono">' +
        fmt(sum(ownRows)[1]) +
        '</span></div><div class="row" style="margin-top:6px"><time class="meta" style="margin:0" datetime="' +
        date(s) +
        "T" +
        s.t +
        '">' +
        new Date(date(s) + "T12:00:00Z").toLocaleDateString("en-GB", {
          month: "short",
          day: "numeric",
          ...(date(s).slice(0, 4) !== "2026" ? { year: "2-digit" } : {}),
          timeZone: "UTC",
        }) +
        ", " +
        s.t +
        "</time>" +
        stateLabel(s.state) +
        "</div></button>";
      const rowIndex = new Map(ss.map((s, i) => [s.id, i]));
      rowScopes = new Map();
      const familyRows = families.map(({ root, children }) => {
        const i = rowIndex.get(root.id);
        const rows = allrows([root, ...children]);
        rowScopes.set(i, rows);
        const expanded = children.includes(pick) || expandedFamilies.get(root.id);
        return '<div class="session-family">' + sessionButton(root, i, rows) +
          (children.length
            ? '<details class="subagent-list" data-family-root="' + esc(root.id) + '"' +
              (expanded ? " open" : "") + '><summary>' + children.length +
              (children.length === 1 ? ' linked subagent' : ' linked subagents') +
              '</summary><div>' +
              children.map(child => sessionButton(child, rowIndex.get(child.id))).join("") +
              '</div></details>'
            : "") + '</div>';
      }).join("");
      $("#content").innerHTML =
        '<div class="project-metrics">' +
        metrics([
          ["Project tokens", tok(pt), "Selected period"],
          [
            "Estimated credits",
            fmt(pc),
            burnout.live
              ? "OpenAI standard rates · 2026-12-18"
              : "Project total",
          ],
          [
            "Sessions",
            String(ss.length),
            burnout.live
              ? "Activity status unavailable"
              : ss.filter((s) => s.state === "Running").length + " running",
          ],
          [
            "Models",
            String(new Set(allrows(ss).map((r) => r[1])).size),
            "Unique models",
          ],
        ]) +
        '</div><div class="inspector"><section class="inspector-list" aria-label="Sessions"><div class="inspector-top"><h2>Sessions</h2></div><div class="session-search"><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 4 4"/></svg><input id="session-query" type="search" placeholder="Search sessions" aria-label="Search sessions"></div><button class="session-item ' +
        (!pick ? "selected" : "") +
        '" data-session="-1" aria-pressed="' +
        !pick +
        '"><div class="row"><span class="session-title">All sessions</span><span class="mono">' +
        fmt(pc) +
        '</span></div><span class="meta">Project total · estimated credits</span></button><div class="list-divider"></div><div class="session-list-body">' +
        familyRows +
        (ss.length
          ? ""
          : '<div class="empty-state">No sessions in this period</div>') +
        '<div class="empty-state" id="session-empty" hidden>No matching sessions</div></div></section><section class="inspector-detail" aria-label="Usage details"><div class="detail-head"><div class="session-heading" id="session-heading"><h2 class="detail-title" id="full-session-title"><span class="title-track">' +
        esc(pick ? pick.n : "All sessions") +
        '</span></h2><div class="title-tooltip" id="session-title-tooltip" role="tooltip" hidden>' +
        esc(pick ? pick.n : "All sessions") +
        '</div></div><div class="detail-nav"><div class="stepper"><button class="icon-control" id="session-prev" title="' +
        (idx === 0 ? "All sessions" : "Previous session") +
        '" aria-label="' +
        (idx === 0 ? "All sessions" : "Previous session") +
        '" ' +
        (!pick ? "disabled" : "") +
        ">" +
        icon("prev") +
        '</button><span class="session-position" aria-label="' +
        (pick ? "Thread " + (idx + 1) + " of " + ss.length : "All sessions") +
        '">' +
        (pick
          ? '<span class="current">' +
            (idx + 1) +
            "</span><span>of</span><span>" +
            ss.length +
            "</span>"
          : "<span>All</span>") +
        '</span><button class="icon-control" id="session-next" title="' +
        (idx === -1 ? "First session" : "Next session") +
        '" aria-label="' +
        (idx === -1 ? "First session" : "Next session") +
        '" ' +
        (idx >= ss.length - 1 ? "disabled" : "") +
        ">" +
        icon("next") +
        '</button></div></div><div class="scope-meta">' +
        (pick
          ? '<time datetime="' +
            date(pick) +
            "T" +
            pick.t +
            '">' +
            new Date(date(pick) + "T12:00:00Z").toLocaleDateString("en-GB", {
              day: "numeric",
              month: "short",
              year: "numeric",
              timeZone: "UTC",
            }) +
            " at " +
            pick.t +
            "</time>" +
            stateLabel(pick.state) +
            ""
          : "<span>" +
            families.length +
            (families.length === 1 ? " session" : " sessions") +
            " in this period</span>" +
            (ss.some((s) => s.state === "Running")
              ? '<span class="scope-live">Live</span>'
              : "")) +
        '</div><div class="detail-cost"><strong class="mono">' +
        fmt(c) +
        '</strong><span class="meta">Est. credits</span></div></div>' +
        (pick
          ? '<div class="detail-facts"><div><span>Recorded tokens</span><strong>' +
            tok(t) +
            "</strong></div><div><span>Roles</span><strong>" +
            new Set(rows.map((r) => r[0])).size +
            "</strong></div><div><span>Models</span><strong>" +
            new Set(rows.map((r) => r[1])).size +
            "</strong></div></div>"
          : "") +
        modelInfo +
        (linked
          ? '<p class="meta">Includes ' + linked + (linked === 1 ? " linked thread" : " linked threads") +
            ' in the selected period · same project.</p>'
          : "") +
        (pick && partial ? '<p class="meta">Incomplete usage. Totals include only recorded usage that can be attributed.</p>' : "") +
        '<div id="usage-body"></div></section></div>';
      if (window.sessionTitleObserver) window.sessionTitleObserver.disconnect();
      if (window.sessionTitleCleanup) window.sessionTitleCleanup();
      const title = $("#full-session-title"),
        heading = $("#session-heading"),
        track = title.querySelector(".title-track"),
        tooltip = $("#session-title-tooltip");
      let motion = null,
        timer = null,
        distance = 0;
      const reduced = () =>
        matchMedia("(prefers-reduced-motion: reduce)").matches;
      function stopTitle() {
        clearTimeout(timer);
        timer = null;
        motion?.cancel();
        motion = null;
        heading.classList.remove("is-scrolling");
        tooltip.hidden = true;
      }
      function measureTitle() {
        stopTitle();
        distance = Math.max(0, title.scrollWidth - title.clientWidth);
        heading.classList.toggle("has-overflow", distance > 1);
        if (distance > 1) {
          title.setAttribute("tabindex", "0");
          title.setAttribute("aria-describedby", "session-title-tooltip");
        } else {
          title.removeAttribute("tabindex");
          title.removeAttribute("aria-describedby");
        }
      }
      function runTitle() {
        if (distance <= 1) return;
        if (reduced()) {
          tooltip.hidden = false;
          return;
        }
        timer = setTimeout(() => {
          if (!title.isConnected) return;
          heading.classList.add("is-scrolling");
          const shift = distance + 18;
          motion = track.animate(
            [
              { transform: "translateX(0)" },
              { transform: "translateX(-" + shift + "px)" },
            ],
            {
              duration: Math.max(900, (shift / 70) * 1000),
              easing: "linear",
              fill: "forwards",
            },
          );
        }, 350);
      }
      heading.addEventListener("pointerenter", runTitle);
      heading.addEventListener("pointerleave", () => {
        stopTitle();
        if (title.matches(":focus-visible") && distance > 1)
          tooltip.hidden = false;
      });
      title.addEventListener("focus", () => {
        if (distance > 1 && title.matches(":focus-visible"))
          tooltip.hidden = false;
      });
      title.addEventListener("blur", stopTitle);
      title.addEventListener("keydown", (e) => {
        if (e.key === "Escape") stopTitle();
      });
      window.sessionTitleCleanup = stopTitle;
      measureTitle();
      document.fonts?.ready.then(() => {
        if (title.isConnected) measureTitle();
      });
      if (typeof ResizeObserver !== "undefined") {
        window.sessionTitleObserver = new ResizeObserver(measureTitle);
        window.sessionTitleObserver.observe(title);
      }
      const annotation = pick?.interrupted
        ? "Codex recorded that the latest turn was interrupted. Saved usage is still available."
        : pick?.state === "Partial telemetry"
          ? "This session has incomplete telemetry. Its final outcome is unknown."
          : ss.some((session) => session.state === "Partial telemetry")
            ? "Some usage records are incomplete. Credits may be unavailable."
            : allrows(ss).some((row) => !Number.isFinite(row[4]))
              ? "Estimated credits are unavailable for some models or records."
              : null;
      if (annotation) {
        const message = document.createElement("p");
        message.className = "meta live-status";
        message.textContent = annotation;
        $("#content").prepend(message);
      }
      const query = $("#session-query");
      query.value = window.sessionQuery || "";
      const filter = () => {
        window.sessionQuery = query.value;
        const term = query.value.toLowerCase();
        let found = 0;
        for (const family of document.querySelectorAll(".session-family")) {
          const root = family.querySelector(":scope > .session-item");
          const group = family.querySelector("details");
          const matches = (button) => button.textContent.toLowerCase().includes(term);
          const rootMatches = matches(root);
          const children = [...family.querySelectorAll("details .session-item")];
          const matched = children.filter(matches);
          family.hidden = !rootMatches && !matched.length;
          found += Number(!family.hidden);
          for (const child of children) child.hidden = !rootMatches && !matched.includes(child);
          if (group) {
            const selectedChild = Boolean(group.querySelector('[aria-pressed="true"]'));
            const open = term && matched.length
              ? true
              : selectedChild || Boolean(expandedFamilies.get(group.dataset.familyRoot));
            if (group.open !== open) group.open = open;
          }
        }
        $("#session-empty").hidden = found > 0 || !ss.length;
      };
      for (const group of document.querySelectorAll(".subagent-list")) {
        group.querySelector("summary").addEventListener("click", () => {
          if (!query.value) expandedFamilies.set(group.dataset.familyRoot, !group.open);
        });
      }
      query.addEventListener("input", filter);
      filter();
      const choose = (i, focusId) => {
        const savedScroll = $(".session-list-body").scrollTop;
        pick = i < 0 ? null : ss[i];
        detail();
        $(".session-list-body").scrollTop = savedScroll;
        if (focusId) {
          let el = $(focusId);
          if (el && !el.disabled) el.focus({ preventScroll: true });
        }
      };
      document
        .querySelectorAll("[data-session]")
        .forEach(
          (b) =>
            (b.onclick = () =>
              choose(
                Number(b.dataset.session),
                `[data-session="${b.dataset.session}"]`,
              )),
        );
      $("#session-prev").onclick = () => choose(idx - 1, "#session-prev");
      $("#session-next").onclick = () => choose(idx + 1, "#session-next");
      usage(rows);
    }
    function usage(rows) {
      const b = $("#usage-body");
      const key = group === "Role" ? 0 : 1,
        sub = key === 0 ? 1 : 0,
        groups = [...new Set(rows.map((r) => r[key]))];
      const [t, c] = sum(rows);
      const percent = (v) => (c > 0 ? ((v / c) * 100).toFixed(1) + "%" : "—");
      const chevron =
        '<svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="m4 2 4 4-4 4"/></svg>';
      const state = window.foldState || (window.foldState = {});
      const scope = group;
      const opened =
        state[scope] || (state[scope] = new Set(groups.slice(0, 1)));
      const nested = window.modelFoldState || (window.modelFoldState = {});
      const modelOpened = nested[scope] || (nested[scope] = new Set());
      const figures = (rr) => {
        const [tt, cc] = sum(rr);
        return (
          "<span>" +
          tok(tt) +
          "</span><span>" +
          fmt(cc) +
          '</span><span class="share">' +
          percent(cc) +
          "</span>"
        );
      };
      b.innerHTML =
        '<div class="row" style="margin:18px 0 10px"><h2>Usage breakdown</h2><div class="seg" aria-label="Group usage">' +
        ["Role", "Model"]
          .map(
            (x) =>
              '<button data-group="' +
              x +
              '" aria-pressed="' +
              (x === group) +
              '" class="' +
              (x === group ? "active" : "") +
              '">' +
              (x === "Role" ? "By role" : "By model") +
              "</button>",
          )
          .join("") +
        '</div></div><div class="data-grid data-head"><span>' +
        group +
        " / " +
        (key === 0 ? "model" : "role") +
        '</span><span>Tokens</span><span>Est. cr</span><span>Share</span></div><div class="usage-groups">' +
        groups
          .map((g, i) => {
            const rs = rows.filter((r) => r[key] === g),
              names = [...new Set(rs.map((r) => r[sub]))],
              n = names.length;
            return (
              '<details class="role-usage" data-fold-index="' +
              i +
              '" ' +
              (opened.has(g) ? "open" : "") +
              '><summary class="data-grid"><span><span class="arrow" aria-hidden="true">' +
              chevron +
              '</span><span style="min-width:0;overflow-wrap:anywhere;font-weight:500">' +
              esc(g) +
              "</span><small>" +
              n +
              " " +
              (key === 0
                ? n === 1
                  ? "model"
                  : "models"
                : n === 1
                  ? "role"
                  : "roles") +
              "</small></span>" +
              figures(rs) +
              '</summary><div class="fold-content">' +
              names
                .map((name, j) => {
                  const mr = rs.filter((r) => r[sub] === name),
                    efforts = [
                      ...new Set(mr.map((r) => r[2] || "Unknown effort")),
                    ],
                    id = i + ":" + j,
                    foldKey = g + "\u001f" + name;
                  const label = "<span>" + esc(name) + "</span>";
                  if (efforts.length === 1)
                    return (
                      '<div class="data-grid fold-model"><span>' +
                      esc(name) +
                      "<small>· " +
                      esc(efforts[0]) +
                      "</small></span>" +
                      figures(mr) +
                      "</div>"
                    );
                  return (
                    '<details class="model-group" data-model-index="' +
                    id +
                    '" ' +
                    (modelOpened.has(foldKey) ? "open" : "") +
                    '><summary class="data-grid fold-model"><span><span class="arrow" aria-hidden="true">' +
                    chevron +
                    "</span>" +
                    label +
                    "<small>" +
                    efforts.length +
                    " levels</small></span>" +
                    figures(mr) +
                    "</summary>" +
                    efforts
                      .map(
                        (e) =>
                          '<div class="data-grid fold-effort"><span>' +
                          esc(e) +
                          "</span>" +
                          figures(
                            mr.filter((r) => (r[2] || "Unknown effort") === e),
                          ) +
                          "</div>",
                      )
                      .join("") +
                    "</details>"
                  );
                })
                .join("") +
              "</div></details>"
            );
          })
          .join("") +
        (!groups.length
          ? '<div class="empty-state">No usage recorded for this selection</div>'
          : "") +
        '</div><div class="data-grid total-row"><span>Total</span><span>' +
        tok(t) +
        "</span><span>" +
        fmt(c) +
        '</span><span class="share">' +
        (c > 0 ? "100%" : "—") +
        '</span></div><p class="section-note">Share of estimated credits. Unidentified roles are listed as Unknown role.</p>';
      b.querySelectorAll("[data-fold-index]").forEach((el) =>
        el.addEventListener("toggle", () => {
          const name = groups[Number(el.dataset.foldIndex)];
          if (el.open) opened.add(name);
          else opened.delete(name);
        }),
      );
      b.querySelectorAll("[data-model-index]").forEach((el) =>
        el.addEventListener("toggle", () => {
          const [i, j] = el.dataset.modelIndex.split(":").map(Number),
            g = groups[i],
            names = [
              ...new Set(rows.filter((r) => r[key] === g).map((r) => r[sub])),
            ],
            k = g + "\u001f" + names[j];
          if (el.open) modelOpened.add(k);
          else modelOpened.delete(k);
        }),
      );
      b.querySelectorAll("[data-group]").forEach(
        (x) =>
          (x.onclick = () => {
            group = x.dataset.group;
            usage(rows);
            $(`[data-group="${group}"]`)?.focus({ preventScroll: true });
          }),
      );
      bindLiveUsage(rows, key, sub, groups);
      refreshLive();
    }
    function render() {
      if (view === "Overview") overview();
      else if (view === "Projects") directory();
      else detail();
    }

    /* Live preview: one ledger increment updates every derived total; no time-based billing. */
    let liveBindings = [],
      liveStep = 0;
    const lastUsage = new WeakMap(),
      previewRates = new WeakMap(),
      valueMotion = new WeakMap();
    const liveNow = () => performance.now(),
      recent = (rr) =>
        rr.some((r) => lastUsage.has(r) && liveNow() - lastUsage.get(r) < 2800);
    /* Rolling-digit interaction adapted from Rare UI Animated Counter (rareui.com/components/animatedcounter). */
    const counterStates = new WeakMap();
    function counterParts(value) {
      const m = String(value).match(/^(\d[\d,]*)(?:\.(\d+))?(.*)$/);
      if (!m) return null;
      const parts = [],
        whole = m[1].replace(/,/g, ""),
        fraction = m[2] || "",
        suffix = m[3] || "";
      let place = whole.length - 1;
      for (const ch of m[1]) {
        if (ch === ",") parts.push({ key: "comma:" + place, ch });
        else parts.push({ key: "whole:" + place--, ch, digit: true });
      }
      if (fraction) {
        parts.push({ key: "decimal", ch: "." });
        for (let i = 0; i < fraction.length; i++)
          parts.push({ key: "fraction:" + i, ch: fraction[i], digit: true });
      }
      if (suffix) parts.push({ key: "suffix", ch: suffix });
      return parts;
    }
    function numericValue(s) {
      const m = String(s)
        .replace(/,/g, "")
        .match(/^(\d+(?:\.\d+)?)([KM])?/);
      return m
        ? Number(m[1]) * (m[2] === "M" ? 1e6 : m[2] === "K" ? 1e3 : 1)
        : NaN;
    }
    function createWheel(ch) {
      const outer = document.createElement("span");
      outer.className = "rare-digit";
      const placeholder = document.createElement("span");
      placeholder.className = "rare-digit-width";
      placeholder.textContent = ch;
      const viewport = document.createElement("span");
      viewport.className = "rare-digit-viewport";
      const track = document.createElement("span");
      track.className = "rare-digit-track";
      for (let i = 0; i < 50; i++) {
        const face = document.createElement("span");
        face.textContent = String(i % 10);
        track.append(face);
      }
      viewport.append(track);
      outer.append(placeholder, viewport);
      return {
        outer,
        placeholder,
        viewport,
        track,
        digit: Number(ch),
        position: 20 + Number(ch),
        animation: null,
      };
    }
    function moveWheel(w, ch, up, animate) {
      const n = Number(ch);
      if (w.digit === n) return;
      const step = w.viewport.clientHeight;
      if (!step || !animate) {
        w.animation?.cancel();
        w.animation = null;
        w.position = 20 + n;
        w.digit = n;
        w.placeholder.textContent = ch;
        w.track.style.transform = "translateY(-" + w.position + "lh)";
        return;
      }
      let pos = w.position;
      if (w.animation) {
        const matrix = getComputedStyle(w.track).transform;
        if (matrix !== "none") {
          const y = new DOMMatrixReadOnly(matrix).m42;
          pos = -y / step;
        }
        w.animation.cancel();
        w.animation = null;
      }
      pos = (((pos % 10) + 10) % 10) + 20;
      let target = 20 + n;
      if (up) {
        while (target < pos) target += 10;
      } else {
        while (target > pos) target -= 10;
      }
      w.digit = n;
      w.placeholder.textContent = ch;
      w.position = target;
      w.track.style.transform = "translateY(-" + target + "lh)";
      w.viewport.classList.add("rolling");
      const a = w.track.animate(
        [
          { transform: "translateY(-" + pos + "lh)" },
          { transform: "translateY(-" + target + "lh)" },
        ],
        { duration: 320, easing: "cubic-bezier(.22,.8,.25,1)" },
      );
      w.animation = a;
      a.onfinish = () => {
        if (w.animation !== a) return;
        w.position = 20 + n;
        w.track.style.transform = "translateY(-" + w.position + "lh)";
        w.animation = null;
        w.viewport.classList.remove("rolling");
      };
    }
    function setLiveValue(el, value, animate = false) {
      if (!el) return;
      animate = false;
      const next = String(value),
        state = counterStates.get(el),
        prev = state ? state.value : el.textContent;
      if (prev === next) return;
      const parts = counterParts(next),
        oldParts = counterParts(prev),
        enabled =
          animate &&
          !matchMedia("(prefers-reduced-motion: reduce)").matches &&
          el.getClientRects().length;
      if (!parts || !oldParts || !enabled) {
        if (state) for (const w of state.wheels.values()) w.animation?.cancel();
        counterStates.delete(el);
        el.textContent = next;
        return;
      }
      let current = state;
      if (!current) {
        const visual = document.createElement("span");
        visual.className = "rare-counter";
        visual.setAttribute("aria-hidden", "true");
        const accessible = document.createElement("span");
        accessible.className = "rare-counter-accessible";
        accessible.textContent = prev;
        const wheels = new Map();
        for (const p of oldParts) {
          if (p.digit) {
            const w = createWheel(p.ch);
            w.track.style.transform = "translateY(-" + w.position + "lh)";
            wheels.set(p.key, w);
            visual.append(w.outer);
          } else {
            const mark = document.createElement("span");
            mark.textContent = p.ch;
            visual.append(mark);
          }
        }
        el.replaceChildren(accessible, visual);
        current = { visual, accessible, wheels, value: prev };
        counterStates.set(el, current);
      }
      const direction = numericValue(next) >= numericValue(prev),
        nodes = [],
        newWheels = new Map();
      for (const p of parts) {
        if (p.digit) {
          let w = current.wheels.get(p.key);
          if (!w) {
            w = createWheel(p.ch);
            w.track.style.transform = "translateY(-" + w.position + "lh)";
          }
          newWheels.set(p.key, w);
          nodes.push(w.outer);
        } else {
          const mark = document.createElement("span");
          mark.className = "rare-counter-mark";
          mark.textContent = p.ch;
          nodes.push(mark);
        }
      }
      for (const [k, w] of current.wheels)
        if (!newWheels.has(k)) w.animation?.cancel();
      current.visual.replaceChildren(...nodes);
      for (const p of parts)
        if (p.digit) moveWheel(newWheels.get(p.key), p.ch, direction, true);
      current.wheels = newWheels;
      current.accessible.textContent = next;
      current.value = next;
    }
    function bindLiveRow(el, rr) {
      if (!el || el.children.length < 4) return;
      el.children[2].classList.add("live-credit-cell");
      liveBindings.push({ el, rr });
    }
    function bindLiveUsage(rows, key, sub, groups) {
      liveBindings = [];
      const body = $("#usage-body");
      if (!body) return;
      const groupNodes = [
        ...body.querySelectorAll(".usage-groups > .role-usage"),
      ];
      groups.forEach((g, i) => {
        const rs = rows.filter((r) => r[key] === g),
          names = [...new Set(rs.map((r) => r[sub]))],
          node = groupNodes[i];
        if (!node) return;
        bindLiveRow(node.querySelector(":scope > summary"), rs);
        const children = [
          ...node.querySelector(":scope > .fold-content").children,
        ];
        names.forEach((name, j) => {
          const mr = rs.filter((r) => r[sub] === name),
            el = children[j];
          if (!el) return;
          if (el.matches("details")) {
            bindLiveRow(el.querySelector(":scope > summary"), mr);
            const efforts = [
              ...new Set(mr.map((r) => r[2] || "Unknown effort")),
            ];
            [...el.querySelectorAll(":scope > .fold-effort")].forEach(
              (row, k) =>
                bindLiveRow(
                  row,
                  mr.filter((r) => (r[2] || "Unknown effort") === efforts[k]),
                ),
            );
          } else bindLiveRow(el, mr);
        });
      });
      bindLiveRow(body.querySelector(".total-row"), rows);
    }
    function refreshLive() {
      if (view !== "Project" || !project || !$("#usage-body")) return;
      const ss = visible(project),
        all = allrows(ss),
        rr = allrows(usageScope(pick, project.sessions, ss)),
        [pt, pc] = sum(all),
        [t, c] = sum(rr),
        projectActive = recent(all),
        scopeActive = recent(rr);
      const metricsNodes = document.querySelectorAll(
        ".project-metrics .metric",
      );
      setLiveValue(metricsNodes[0], tok(pt), projectActive);
      setLiveValue(metricsNodes[1], fmt(pc), projectActive);
      document.querySelectorAll("[data-session]").forEach((el) => {
        const i = Number(el.dataset.session),
          rs = i < 0 ? all : rowScopes.get(i) ?? ss[i]?.rows;
        if (!rs) return;
        setLiveValue(el.querySelector(".mono"), fmt(sum(rs)[1]), recent(rs));
      });
      setLiveValue($(".detail-cost strong"), fmt(c), scopeActive);
      setLiveValue($(".detail-facts strong"), tok(t), scopeActive);
      for (const { el, rr: items } of liveBindings) {
        if (!el.isConnected) continue;
        const [tt, cc] = sum(items),
          active = recent(items);
        setLiveValue(el.children[1], tok(tt), active);
        setLiveValue(el.children[2], fmt(cc), active);
        setLiveValue(
          el.children[3],
          el.classList.contains("total-row")
            ? c > 0
              ? "100%"
              : "—"
            : c > 0
              ? ((cc / c) * 100).toFixed(1) + "%"
              : "—",
        );
      }
    }
    function recordLiveDelta(session, row, tokensK, credits) {
      if (
        session.state !== "Running" ||
        !session.rows.includes(row) ||
        !Number.isFinite(tokensK) ||
        !Number.isFinite(credits) ||
        tokensK < 0 ||
        credits < 0 ||
        (tokensK === 0 && credits === 0)
      )
        return false;
      row[3] += tokensK;
      row[4] = Math.round((row[4] + credits) * 100) / 100;
      lastUsage.set(row, liveNow());
      return true;
    }
    function previewTick(force = false) {
      if (document.hidden && !force) return;
      let changed = false;
      for (const session of project.sessions) {
        if (session.state !== "Running" || !session.rows.length) continue;
        const row = session.rows[liveStep % session.rows.length];
        if (!previewRates.has(row))
          previewRates.set(row, row[3] > 0 ? row[4] / row[3] : 0);
        const delta = 1 + ((liveStep + session.n.length) % 3),
          credit = Math.max(
            0.01,
            Math.round(delta * previewRates.get(row) * 100) / 100,
          );
        changed = recordLiveDelta(session, row, delta, credit) || changed;
      }
      liveStep++;
      refreshLive();
    }
    window.burnoutLiveUsage = {
      applyDelta({
        sessionName,
        date: sessionDate,
        time,
        role,
        model,
        effort,
        tokensK,
        credits,
      } = {}) {
        const s = project.sessions.find(
          (s) => s.n === sessionName && date(s) === sessionDate && s.t === time,
        );
        const r = s?.rows.find(
          (r) => r[0] === role && r[1] === model && r[2] === effort,
        );
        if (!s || !r || !recordLiveDelta(s, r, tokensK, credits)) return false;
        refreshLive();
        return true;
      },
      stopPreview() {
        clearInterval(liveTimer);
      },
    };
    const liveTimer = burnout.live ? null : setInterval(previewTick, 1800);
    window.addEventListener("pagehide", () => clearInterval(liveTimer), {
      once: true,
    });

    if ($("#search-projects"))
      $("#search-projects").addEventListener("input", directory);
    render();
    burnout.ready();
    burnout.watch((next) => {
      const selected = pick?.id;
      if (project) {
        const fresh = next.find((p) => p.id === project.id);
        if (!fresh) {
          location.replace("?screen=02");
          return;
        }
        project.sessions = fresh.sessions;
        pick = project.sessions.find((s) => s.id === selected) || null;
      }
      const active = document.activeElement;
      const searching = active?.id === "session-query";
      const selection = searching ? [active.selectionStart, active.selectionEnd] : null;
      const scroll = $(".session-list-body")?.scrollTop;
      projects.splice(0, projects.length, ...next);
      render();
      if (scroll != null && $(".session-list-body")) $(".session-list-body").scrollTop = scroll;
      const query = $("#session-query");
      if (selection && query) {
        query.focus({ preventScroll: true });
        query.setSelectionRange(...selection);
      }
    });
    if (!burnout.live && demo.calendarOpen && $("#date-trigger"))
      $("#date-trigger").click();
  })();
}
