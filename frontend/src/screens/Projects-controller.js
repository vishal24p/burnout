export default function init() {
  const burnout = window.burnout;
  const demo = {
    projects: [],
    view: "Projects",
    projectIndex: -1,
    calendarOpen: false,
  };
  (async function app() {
    const { projects, view, projectIndex } = await burnout.setup(demo);
    const project = projects[projectIndex];
    let start = burnout.boundary("2026-11-24", 6),
      end = burnout.boundary("2026-11-30", 0),
      draftStart = start,
      draftEnd = end,
      month = new Date(2026, 10, 1),
      mode = "Last 7 days",
      pick = null,
      group = "Role";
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
            String(ss.length),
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
      const q = ($("#search-projects")?.value || "").toLowerCase();
      document.querySelectorAll("[data-project]").forEach((e) => {
        const p = projects[Number(e.dataset.project)],
          ss = visible(p),
          [t, c] = sum(allrows(ss));
        e.style.display = (p.name + " " + p.path).toLowerCase().includes(q)
          ? ""
          : "none";
        e.querySelector('[data-val="sessions"]').textContent = ss.length;
        e.querySelector('[data-val="tokens"]').textContent = tok(t);
        e.querySelector('[data-val="credits"]').textContent = fmt(c);
      });
      const empty = $("#project-empty");
      if (empty)
        empty.hidden = [...document.querySelectorAll("[data-project]")].some(
          (e) => e.style.display !== "none",
        );
    }
    function render() {
      if (view === "Overview") overview();
      else if (view === "Projects") directory();
    }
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
      projects.splice(0, projects.length, ...next);
      render();
    });
    if (!burnout.live && demo.calendarOpen && $("#date-trigger"))
      $("#date-trigger").click();
  })();
}
