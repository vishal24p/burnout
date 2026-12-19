import { link, notice } from "../controls/live-states.js";

export default function init() {
  const burnout = window.burnout;
  const demo = {
    projects: [],
    view: "Overview",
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
    function quotaGauge(label, remaining, reset) {
      const value = Math.max(0, Math.min(100, Number(remaining)));
      const state = value <= 5 ? "critical" : value <= 20 ? "low" : "normal";
      const status =
        state === "critical" ? "Critical" : state === "low" ? "Low" : "";
      return (
        '<div class="quota-window" data-quota-state="' +
        state +
        '"><div class="quota-heading">' +
        esc(label) +
        '</div><div class="quota-value"><strong class="mono">' +
        value +
        '%</strong><span>left</span></div><div class="quota-meter" role="meter" aria-label="' +
        esc(label) +
        ' allowance remaining" aria-valuemin="0" aria-valuemax="100" aria-valuenow="' +
        value +
        '" aria-valuetext="' +
        value +
        "% remaining" +
        (status ? ", " + status.toLowerCase() : "") +
        '"><span style="height:' +
        value +
        '%"></span></div><div class="quota-meta"><span>' +
        esc(reset) +
        "</span></div></div>"
      );
    }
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
        '<div class="columns"><section class="panel trend-panel" aria-labelledby="trend-title"><div class="row"><h2 id="trend-title">Usage over time</h2><span class="chart-unit" id="chart-period"></span></div><div id="plot"></div><p class="section-note">Estimates use local rates, not actual quota deductions.</p></section><section class="panel quota-panel" aria-label="Usage limits"><h2>Usage limits</h2></section></div>';
      if (!ss.length) {
        $("#plot").append(
          notice(
            "No usage in this date range",
            "Choose a wider range or start a monitored Codex session.",
            [link("Open Projects", "02.html")],
          ),
        );
        return;
      }
      const plot = $("#plot");
      plot.classList.add("hover-plot");
      const dayMs = 86400000,
        toMs = (s) => Date.parse(s + "T00:00:00Z"),
        toISO = (t) => new Date(t).toISOString().slice(0, 10),
        short = (s) =>
          new Date(toMs(s)).toLocaleDateString("en-US", {
            month: "short",
            day: "numeric",
            timeZone: "UTC",
          }),
        monthLabel = (s) =>
          new Date(toMs(s)).toLocaleDateString("en-US", {
            month: "short",
            year: "2-digit",
            timeZone: "UTC",
          });
      const earliest =
          projects.flatMap((p) => p.sessions.map(date)).sort()[0] || end,
        from = start === "0000-01-01" ? earliest : start,
        span = Math.max(1, Math.round((toMs(end) - toMs(from)) / dayMs) + 1),
        unit =
          span <= 31
            ? "Day"
            : span <= 120
              ? "Week"
              : span <= 730
                ? "Month"
                : span <= 2922
                  ? "Quarter"
                  : "Year",
        unitLabel = {
          Day: "Daily",
          Week: "Weekly",
          Month: "Monthly",
          Quarter: "Quarterly",
          Year: "Yearly",
        }[unit];
      let ds = [],
        cur = toMs(from),
        finish = toMs(end);
      while (cur <= finish && ds.length < 500) {
        const dt = new Date(cur);
        let next;
        if (unit === "Day") next = cur + dayMs;
        else if (unit === "Week")
          next = cur + ((8 - dt.getUTCDay()) % 7 || 7) * dayMs;
        else if (unit === "Month")
          next = Date.UTC(dt.getUTCFullYear(), dt.getUTCMonth() + 1, 1);
        else if (unit === "Quarter")
          next = Date.UTC(
            dt.getUTCFullYear(),
            Math.floor(dt.getUTCMonth() / 3) * 3 + 3,
            1,
          );
        else next = Date.UTC(dt.getUTCFullYear() + 1, 0, 1);
        const a = toISO(cur),
          b = toISO(Math.min(finish, next - dayMs)),
          bucket = ss.filter((s) => date(s) >= a && date(s) <= b),
          [tokens, credits] = sum(allrows(bucket));
        const range =
          a === b
            ? short(a)
            : rangeLabel(a, b).replace(
                a.slice(0, 4) === b.slice(0, 4) ? /, \d{4}$/ : /$^/,
                "",
              );
        const label =
          unit === "Month"
            ? monthLabel(a)
            : unit === "Quarter"
              ? "Q" +
                (Math.floor(dt.getUTCMonth() / 3) + 1) +
                " ’" +
                String(dt.getUTCFullYear()).slice(-2)
              : unit === "Year"
                ? String(dt.getUTCFullYear())
                : short(a);
        ds.push({
          a,
          b,
          tokens,
          credits: burnout.live ? tokens : credits,
          count: bucket.length,
          range,
          label,
        });
        cur = next;
      }
      const maxValue = Math.max(0, ...ds.map((d) => d.credits)),
        raw = Math.max(1, maxValue / 4),
        magnitude = 10 ** Math.floor(Math.log10(raw)),
        tick =
          [1, 2, 2.5, 5, 10].map((n) => n * magnitude).find((n) => n >= raw) ||
          raw,
        max = tick * 4;
      const W = 680,
        L = 40,
        R = 12,
        B = 244,
        T = 16,
        step = (W - L - R) / Math.max(1, ds.length),
        barWidth = Math.min(54, step * (ds.length > 20 ? 0.68 : 0.62)),
        labelEvery =
          unit === "Month" && ds.length <= 12
            ? 1
            : Math.max(1, Math.ceil(ds.length / 7)),
        compact = (v) =>
          Number.isInteger(v) ? String(v) : String(Number(v.toFixed(1)));

      $("#chart-period").textContent =
        unitLabel + (burnout.live ? " · Recorded tokens" : " · Est. credits");
      const axis = [0, 1, 2, 3, 4]
        .map((i) => {
          const yy = B - ((B - T) * i) / 4;
          return (
            '<text class="chart-axis-label" x="30" y="' +
            (yy + 4) +
            '" text-anchor="end">' +
            compact(tick * i) +
            "</text>" +
            (i === 0
              ? '<path d="M' +
                L +
                " " +
                yy +
                "H" +
                (W - R) +
                '" class="chart-baseline"/>'
              : "")
          );
        })
        .join("");
      plot.innerHTML = ds.length
        ? '<svg width="100%" height="280" viewBox="0 0 680 280" aria-label="' +
          unitLabel +
          (burnout.live ? " recorded tokens" : " estimated credits") +
          '">' +
          axis +
          ds
            .map((d, i) => {
              const x = L + i * step,
                y = B - (d.credits / max) * (B - T),
                showLabel =
                  i === 0 ||
                  i === ds.length - 1 ||
                  (i % labelEvery === 0 &&
                    (labelEvery === 1 || i < ds.length - 2));
              return (
                '<g class="inspect-day" data-day-index="' +
                i +
                '" tabindex="0" role="img" aria-label="' +
                esc(d.range) +
                ", " +
                (burnout.live
                  ? tok(d.tokens) + " recorded tokens"
                  : fmt(d.credits) + " estimated credits") +
                ", " +
                d.count +
                " sessions, " +
                tok(d.tokens) +
                ' recorded tokens"><rect x="' +
                x +
                '" y="' +
                T +
                '" width="' +
                step +
                '" height="' +
                (B - T + 28) +
                '" fill="transparent"/><rect class="chartbar' +
                (i === ds.length - 1 ? " last" : "") +
                '" x="' +
                (x + (step - barWidth) / 2) +
                '" y="' +
                (d.credits ? y : B - 1) +
                '" width="' +
                barWidth +
                '" height="' +
                (d.credits ? B - y : 1) +
                '" rx="' +
                Math.min(4, barWidth / 3) +
                '"/>' +
                (showLabel
                  ? '<text class="chart-day-label" x="' +
                    (x + step / 2) +
                    '" y="269" text-anchor="middle">' +
                    esc(d.label) +
                    "</text>"
                  : "") +
                "</g>"
              );
            })
            .join("") +
          '</svg><div class="chart-tip" id="chart-tip" role="tooltip" hidden><div class="tip-period" id="tip-period"></div><div class="tip-row"><span class="tip-label">Est. credits</span><strong class="tip-credit mono" id="tip-credit"></strong></div><div class="tip-rule"></div><div class="tip-row"><span class="tip-label">Sessions</span><span class="mono" id="tip-sessions"></span></div><div class="tip-row"><span class="tip-label">Recorded tokens</span><span class="mono" id="tip-tokens"></span></div></div>'
        : '<div class="empty-state">No activity in this date range</div>';
      const tip = $("#chart-tip");
      if (tip) {
        const groups = [...plot.querySelectorAll(".inspect-day")];
        function hide() {
          plot.classList.remove("inspecting");
          groups.forEach((g) => g.classList.remove("is-inspected"));
          tip.hidden = true;
        }
        function show(g) {
          const d = ds[Number(g.dataset.dayIndex)];
          if (!d) return;
          if (burnout.live)
            tip.querySelector(".tip-row").style.display = "none";
          const first = tip.hidden;
          groups.forEach((x) => x.classList.toggle("is-inspected", x === g));
          plot.classList.add("inspecting");
          $("#tip-period").textContent = rangeLabel(d.a, d.b);
          $("#tip-credit").textContent = burnout.live
            ? tok(d.tokens)
            : fmt(d.credits);
          $("#tip-sessions").textContent = d.count;
          $("#tip-tokens").textContent = tok(d.tokens);
          tip.hidden = false;
          const p = plot.getBoundingClientRect(),
            bar = g.querySelector(".chartbar").getBoundingClientRect(),
            w = tip.offsetWidth,
            h = tip.offsetHeight;
          const right = bar.right - p.left + 10,
            left = bar.left - p.left - w - 10;
          const x = right + w <= p.width ? right : Math.max(0, left);
          const y = Math.max(
            0,
            Math.min(p.height - h - 4, bar.top - p.top - 6),
          );
          tip.style.left = x + "px";
          tip.style.top = y + "px";
          if (
            first &&
            document.activeElement !== g &&
            !matchMedia("(prefers-reduced-motion: reduce)").matches
          )
            tip.animate?.(
              [
                { opacity: 0, transform: "scale(.97)" },
                { opacity: 1, transform: "scale(1)" },
              ],
              { duration: 125, easing: "cubic-bezier(.23,1,.32,1)" },
            );
        }
        groups.forEach((g) => {
          g.addEventListener("pointerenter", () => show(g));
          g.addEventListener("focus", () => show(g));
          g.addEventListener("blur", () => {
            if (!g.matches(":hover")) hide();
          });
          g.addEventListener("keydown", (e) => {
            if (e.key === "Escape") {
              hide();
              g.blur();
            }
            if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
              e.preventDefault();
              groups[
                groups.indexOf(g) + (e.key === "ArrowRight" ? 1 : -1)
              ]?.focus();
            }
          });
        });
        plot.addEventListener("pointerleave", () => {
          const focused = groups.find((g) => g === document.activeElement);
          if (focused) show(focused);
          else hide();
        });
      }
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
    function render() {
      if (view === "Overview") overview();
      else if (view === "Projects") directory();
    }
    if ($("#search-projects"))
      $("#search-projects").addEventListener("input", directory);
    render();
    const params = new URLSearchParams(location.search);
    if (
      ["approval", "approvalFailed"].includes(
        document.documentElement.dataset.designState,
      ) ||
      params.has("review")
    ) {
      burnout.reviewFirstPending();
    }
    burnout.ready();
    burnout.watch((next) => {
      const selected = pick?.id;
      if (project) {
        const fresh = next.find((p) => p.id === project.id);
        if (!fresh) {
          location.replace("02.html");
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
