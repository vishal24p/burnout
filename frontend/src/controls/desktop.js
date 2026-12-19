import {
  button,
  hideLoading,
  notice,
  showFailure,
  showLoading,
  showPermissions,
  showRefreshFailure,
} from "./live-states.js";
import { el, daysAgo, basename } from "./dom.js";
import { projectRows } from "./usage-data.js";
import { showAccountLimits } from "./account-limits.js";
import { createProfile } from "./profile.js";
import { wireNotifications } from "./notifications.js";
import { wireWindowControls } from "./window-controls.js";

export function initializeDesktop(screens, page, state, livePages) {
  "use strict";
  const invoke = window.__TAURI_INTERNALS__?.invoke;
  const params = new URLSearchParams(location.search);
  const desktop = Boolean(invoke);
  const live = desktop;
  const root = document.documentElement;
  if (desktop) {
    if (["01", "02", "03"].includes(page))
      root.classList.add("burnout-loading");
    root.classList.add("burnout-native");
    try {
      root.classList.toggle(
        "burnout-collapsed",
        localStorage.getItem("burnout.sidebarCollapsed") === "true",
      );
    } catch {}
  }
  const route = (number, project) => {
    if (live && !livePages.includes(number)) return;
    const url = new URL(number + ".html", location.href);
    if (!desktop && params.has("demo")) url.searchParams.set("demo", "");
    if (project) url.searchParams.set("project", project);
    location.assign(url.href);
  };
  let snapshot;
  const get = () =>
    (snapshot ||= invoke("snapshot").then((data) => {
      window.burnoutStatus?.(data);
      return data;
    }));
  let lastData;
  let refreshRender;
  let projectTemplate;
  const fail = () =>
    showFailure(page, () => invoke("change", { op: "open", path: null }));
  const mutate = async (op, path) => {
    await invoke("change", { op, path: path ?? null });
    snapshot = null;
  };
  const action = async (op, path) => {
    try {
      await mutate(op, path);
      return true;
    } catch {
      showFailure(page);
      return false;
    }
  };
  let approvalHandlers;
  function approval(path) {
    const modal = document.querySelector("#project-approval-dialog");
    if (!modal || !window.burnoutProjectApproval) return;
    approvalHandlers?.abort();
    approvalHandlers = new AbortController();
    window.burnoutProjectApproval.show({ id: path, name: basename(path) });
    modal.querySelector("#approval-project-copy").textContent =
      "Allow Burnout to track recorded token usage for this project?";
    ["#approval-approve", "#approval-ignore"].forEach((id, i) => {
      const button = modal.querySelector(id);
      button.addEventListener(
        "click",
        async (event) => {
          event.stopImmediatePropagation();
          const buttons = modal.querySelectorAll(
            "#approval-approve, #approval-ignore",
          );
          if (button.disabled) return;
          buttons.forEach((control) => {
            control.disabled = true;
          });
          const status = modal.querySelector("#approval-result");
          status.hidden = true;
          try {
            await mutate(i ? "ignore" : "approve", path);
            route(page === "25" ? "25" : "02");
          } catch {
            status.hidden = false;
            status.textContent =
              "Couldn't save your choice. Try again or decide later.";
          } finally {
            buttons.forEach((control) => {
              control.disabled = false;
            });
          }
        },
        { capture: true, signal: approvalHandlers.signal },
      );
    });
  }

  window.burnout = {
    live,
    ready() {
      hideLoading();
    },
    loadSwitzer() {
      // The designer's licensed webfont provider remains the source; no Switzer binary is shipped.
      // Desktop stays offline and can use Switzer installed by its owner.
      if (live) return;
      const link = el("link");
      link.rel = "stylesheet";
      link.href =
        "https://api.fontshare.com/v2/css?f[]=switzer@400,500,600&display=swap";
      document.head.append(link);
    },
    boundary(demo, days) {
      return live ? daysAgo(days) : demo;
    },
    async setup(demo) {
      if (!live) return demo;
      showLoading(page, state);
      let data;
      try {
        data = await get();
      } catch {
        fail();
        return new Promise(() => {});
      }
      lastData = data;
      const projects = projectRows(data);
      const index = projects.findIndex((p) => p.path === params.get("project"));
      if (demo.view === "Project") {
        const project = projects[index];
        if (!project) {
          showFailure("03");
          return new Promise(() => {});
        }
        for (const node of document.querySelectorAll("h1"))
          node.textContent = project.name;
        document
          .querySelector(".crumb span:last-child, .breadcrumb span:last-child")
          ?.replaceChildren(project.name);
        document.title = project.name + " · Burnout";
        // This command checks only the selected local project, not the Codex index.
        invoke("project_folder_available", { path: project.path })
          .then((available) => {
            if (available !== false) return;
            const warning = notice(
              "Project folder unavailable",
              "The original folder is missing. Saved usage remains available.",
            );
            warning.classList.add("live-notice");
            document.querySelector("#content")?.before(warning);
          })
          .catch(() => {});
      }
      if (demo.view === "Overview") {
        // The reference includes illustrative allowance and prices. Never present them as live.
        const mo = new MutationObserver(() => {
          const account = [...document.querySelectorAll("h2")].find((n) =>
            ["Account allowance", "Usage limits"].includes(
              n.textContent.trim(),
            ),
          );
          if (account && !account.parentElement.dataset.liveQuota) {
            const panel = account.parentElement;
            panel.dataset.liveQuota = "true";
            showAccountLimits(panel, account, invoke);
          }
          const trend = document.getElementById("trend-title");
          if (trend && trend.textContent !== "Usage over time")
            trend.textContent = "Usage over time";
          const plot = document.getElementById("plot");
          if (plot && !plot.dataset.liveNote) {
            plot.dataset.liveNote = "true";
            plot.parentElement
              .querySelector(".section-note")
              ?.replaceChildren(
                "Recorded locally. Account charges are not inferred.",
              );
          }
        });
        const c = document.querySelector("#content");
        if (c) mo.observe(c, { childList: true, subtree: true });
      }
      const label = document.querySelector("#date-label");
      if (label) label.textContent = daysAgo(6) + " – " + daysAgo(0);
      return { ...demo, projects, projectIndex: index, calendarOpen: false };
    },
    reviewFirstPending() {
      const path = lastData?.usage.pending[0];
      if (path) approval(path);
    },
    watch(apply) {
      if (!live || lastData?.paused) return;
      refreshRender = apply;
      let lastSuccess = new Date();
      let refreshing = false;
      const refresh = async () => {
        if (document.hidden || !refreshRender || refreshing) return;
        refreshing = true;
        try {
          const data = await invoke("snapshot");
          document.querySelector(".refresh-failure")?.remove();
          lastSuccess = new Date();
          window.burnoutStatus?.(data);
          const old = lastData;
          lastData = data;
          snapshot = Promise.resolve(data);
          if (
            JSON.stringify(data.usage.projects) !==
              JSON.stringify(old.usage.projects) ||
            JSON.stringify(data.usage.pending) !==
              JSON.stringify(old.usage.pending)
          ) {
            refreshRender(projectRows(data));
          }
        } catch {
          showRefreshFailure(lastSuccess, refresh);
        } finally {
          refreshing = false;
        }
      };
      const timer = setInterval(refresh, 20000);
      window.addEventListener(
        "pagehide",
        () => {
          clearInterval(timer);
          refreshRender = null;
        },
        { once: true },
      );
    },
    directory(projects, visible, sum, allrows, tok) {
      const list = document.querySelector("#content > .project-list");
      projectTemplate ||= list.querySelector("a.project-row").cloneNode(true);
      const empty = list.querySelector("#project-empty");
      const noProjects = list.querySelector("#no-monitored-projects");
      const query =
        document.querySelector("#search-projects")?.value.toLowerCase() || "";
      const rows = [];
      for (const p of projects.filter((p) =>
        (p.name + " " + p.path).toLowerCase().includes(query),
      )) {
        const sessions = visible(p);
        const row = projectTemplate.cloneNode(true);
        row.removeAttribute("data-doop-on");
        row.removeAttribute("data-doop-action");
        row.href = "03.html?project=" + encodeURIComponent(p.path);
        row.title = p.path;
        row.querySelector(".primary").textContent = p.name;
        row.querySelector(".meta").textContent = p.path;
        row.querySelector('[data-val="sessions"]').textContent =
          sessions.length;
        row.querySelector('[data-val="tokens"]').textContent = tok(
          sum(allrows(sessions))[0],
        );
        const credits = sum(allrows(sessions))[1];
        row.querySelector('[data-val="credits"]').textContent = Number.isFinite(
          credits,
        )
          ? credits.toFixed(2)
          : "—";
        rows.push(row);
      }
      for (const path of lastData.usage.pending) {
        if (query && !path.toLowerCase().includes(query)) continue;
        const row = el("div", "panel row");
        row.append(el("div", "primary", basename(path)));
        const review = el("button", "control", "Review monitoring");
        review.onclick = () => approval(path);
        row.append(review);
        rows.push(row);
      }
      const undated = projects
        .flatMap((p) =>
          p.sessions
            .filter((s) => s.date === "Unknown date")
            .map((s) => ({ p, s })),
        )
        .filter(
          ({ p }) =>
            !query || (p.name + " " + p.path).toLowerCase().includes(query),
        );
      if (undated.length) {
        const section = el("section", "panel");
        section.append(el("h2", "subheading", "Sessions with unknown date"));
        section.append(el("p", "meta", "Excluded from date-range totals."));
        for (const { p, s } of undated) {
          const details = el("details", "role-usage");
          details.append(
            el(
              "summary",
              null,
              `${p.name} · ${s.n} · ${tok(sum(s.rows)[0])} · Unknown date · ${s.state}`,
            ),
          );
          for (const [role, model, effort, tokens] of s.rows) {
            details.append(
              el(
                "p",
                "model-row",
                `${role} · ${model} · ${effort} · ${tok(tokens)}`,
              ),
            );
          }
          section.append(details);
        }
        rows.push(section);
      }
      empty.textContent = query
        ? "No matching projects"
        : "No approved projects yet";
      const noMonitoredProjects = !query && rows.length === 0;
      empty.hidden = rows.length !== 0 || noMonitoredProjects;
      if (noProjects) noProjects.hidden = !noMonitoredProjects;
      const heading = document.querySelector("#content > .project-row.head");
      if (heading) heading.hidden = noMonitoredProjects;
      list.replaceChildren(...rows, ...(noProjects ? [noProjects] : []), empty);
    },
  };

  const { wireProfile, ensureName, needsName } = createProfile(invoke, page);
  document.addEventListener("burnout:ready", () => {
    wireWindowControls();
    if (!desktop) return;
    const toggle = document.querySelector(".burnout-sidebar-toggle");
    if (toggle) {
      const sync = () => {
        const collapsed = root.classList.contains("burnout-collapsed");
        const label = collapsed ? "Expand sidebar" : "Collapse sidebar";
        toggle.setAttribute("aria-expanded", String(!collapsed));
        toggle.setAttribute("aria-label", label);
        toggle.title = label;
      };
      toggle.addEventListener("click", () => {
        const collapsed = root.classList.toggle("burnout-collapsed");
        try {
          localStorage.setItem("burnout.sidebarCollapsed", String(collapsed));
        } catch {}
        sync();
      });
      sync();
    }
    const theme = document.querySelector(".sidebar-theme-wrap");
    if (theme) document.querySelector(".burnout-theme")?.append(theme);
    const logo = document.querySelector(
      '#burnout-navigation img[alt="Burnout logo"]',
    );
    if (logo) {
      const sync = () => {
        logo.src =
          root.dataset.theme === "light"
            ? "../assets/burnout-logo-light.svg"
            : "../assets/burnout-logo.svg";
      };
      sync();
      new MutationObserver(sync).observe(root, {
        attributes: true,
        attributeFilter: ["data-theme"],
      });
    }
    if (live) {
      wireProfile();
      wireNotifications(invoke);
    } else {
      document.querySelector(".burnout-account-button").hidden = true;
      root.classList.add("burnout-demo");
    }
    const label = document.querySelector(".burnout-version");
    const app = window.__TAURI__?.app;
    if (!label || !app) return;
    app
      .getVersion()
      .then((version) => {
        label.textContent = "v" + version;
        label.hidden = false;
      })
      .catch((error) =>
        console.error("Could not read the running app version:", error),
      );
  });

  document.addEventListener(
    "click",
    async (event) => {
      if (live && page === "24" && event.target.closest("#delete-action")) {
        event.preventDefault();
        event.stopImmediatePropagation();
        const button = event.target.closest("#delete-action");
        if (button.disabled) return;
        button.disabled = true;
        try {
          await invoke("change", { op: "forget", path: null });
          snapshot = null;
          sessionStorage.setItem("burnout.historyResult", "40");
          route("40");
        } catch {
          sessionStorage.setItem("burnout.historyResult", "41");
          route("41");
        }
        return;
      }
      const target = event.target.closest("[data-doop-action]");
      if (!target) return;
      const [kind, id] = (target.dataset.doopAction || "").split(":");
      if (kind !== "navigate") return;
      event.preventDefault();
      if (live) {
        const label = target.textContent.trim();
        if (
          needsName() &&
          [
            "Start monitoring",
            "Continue without monitoring",
            "Choose folder",
            "Retry detection",
          ].includes(label)
        ) {
          if (!(await ensureName())) return;
        }
        if (page === "21" && label === "Start monitoring") {
          const info = await get().catch(fail);
          if (info?.sourceAvailable && (await action("start"))) route("02");
          else if (info) route("39");
          return;
        }
        if (label === "Pause monitoring" || label === "Resume monitoring") {
          if (await action(label === "Pause monitoring" ? "pause" : "resume"))
            route(label === "Pause monitoring" ? "23" : "06");
          return;
        }
        if (page === "41" && label === "Try again") {
          route("24");
          return;
        }
        if (page === "39" && label === "Choose folder") {
          if (await action("choose")) {
            const info = await get().catch(fail);
            if (info?.sourceAvailable && (await action("start"))) route("02");
          }
          return;
        }
        if (page === "39" && label === "Continue without monitoring") {
          if (await action("skip")) route("02");
          return;
        }
        if (page === "39" && label === "Retry detection") {
          snapshot = null;
          const info = await get().catch(fail);
          if (info?.sourceAvailable && (await action("start"))) route("02");
          return;
        }
        if (label === "Manage projects") {
          route("25");
          return;
        }
        if (label === "Projects") {
          route("02");
          return;
        }
      }
      // Native actions above can originate from preview-only Doop routes.
      if (screens[id]) route(screens[id]);
    },
    true,
  );

  document.addEventListener("burnout:ready", async () => {
    if (!live) return;
    if (page === "21") {
      try {
        const data = await get();
        if (data.setup) {
          route("02");
          return;
        }
        const status = document.querySelector("#setup-source-status");
        const description = document.querySelector("#setup-source-description");
        if (status)
          status.textContent = data.sourceAvailable ? "Found" : "Not found";
        if (description)
          description.textContent = data.sourceAvailable
            ? "Local directory detected"
            : "No readable session directory found.";
      } catch {
        fail();
      }
      return;
    }
    if (page === "25") {
      const refresh = async () =>
        showPermissions(await get(), {
          mutate,
          review: approval,
          refresh,
        });
      showLoading(page, state);
      try {
        await refresh();
        hideLoading();
      } catch {
        showFailure(page);
      }
      return;
    }
    if (page === "26") {
      const toggle = document.querySelector("#tray-toggle");
      const label = document.querySelector("#tray-status");
      const quit = document.querySelector("#tray-quit");
      const refresh = async () => {
        const data = await get();
        label.textContent = !data.setup
          ? "Monitoring has not been set up."
          : data.paused
            ? "Monitoring paused"
            : data.sourceAvailable
              ? "Monitoring"
              : "Source unavailable";
        toggle.textContent = data.paused
          ? "Resume monitoring"
          : "Pause monitoring";
        toggle.disabled = !data.setup;
        toggle.onclick = async () => {
          toggle.disabled = true;
          try {
            await mutate(data.paused ? "resume" : "pause");
            await refresh();
          } catch {
            label.textContent = "Couldn't save monitoring state. Try again.";
            toggle.disabled = false;
          }
        };
      };
      quit.onclick = () =>
        invoke("quit_burnout").catch(() => {
          label.textContent = "Could not quit Burnout.";
        });
      try {
        await refresh();
      } catch {
        showFailure(page);
      }
      return;
    }
    if (["06", "22", "23", "24", "40", "41"].includes(page)) {
      showLoading("06", state);
      const s = await get().catch(() => showFailure("06"));
      if (!s) return;
      hideLoading();
      if (
        (page === "23" && !s.paused) ||
        (page === "22" && s.sourceAvailable)
      ) {
        route("06");
        return;
      }
      if (page === "06" && s.paused) {
        route("23");
        return;
      }
      const toggles = {
        "Start with Windows": ["startWithWindows", "startup"],
        "Keep running in the tray": ["keepInTray", "tray"],
        Notifications: ["notificationsEnabled", "notifications"],
        "Project detection": ["autoTrackProjects", "auto-track", true],
      };
      for (const b of document.querySelectorAll(".toggle")) {
        const setting = toggles[b.getAttribute("aria-label")];
        if (!setting) {
          b.setAttribute("aria-checked", "false");
          b.disabled = true;
          b.title = "Not available in this build";
          b.insertAdjacentElement(
            "afterend",
            el("span", "meta", "Not available"),
          );
          continue;
        }
        const [field, operation, inverted] = setting;
        b.setAttribute(
          "aria-checked",
          String(inverted ? !s[field] : Boolean(s[field])),
        );
        b.addEventListener(
          "click",
          async (event) => {
            event.preventDefault();
            event.stopImmediatePropagation();
            if (b.disabled) return;
            b.disabled = true;
            const next = b.getAttribute("aria-checked") !== "true";
            try {
              await invoke("change", {
                op:
                  operation +
                  (inverted ? (next ? "-off" : "-on") : next ? "_on" : "_off"),
                path: null,
              });
              snapshot = null;
              b.setAttribute("aria-checked", String(next));
              b.parentElement.querySelector(".settings-save-error")?.remove();
            } catch {
              let message = b.parentElement.querySelector(
                ".settings-save-error",
              );
              if (!message) {
                message = el("span", "meta live-error settings-save-error");
                message.setAttribute("role", "status");
                b.insertAdjacentElement("afterend", message);
              }
              message.textContent = "Could not save this change. Try again.";
            } finally {
              b.disabled = false;
            }
          },
          true,
        );
      }
      const source = document.querySelector(".settings-layout .source-setting");
      if (source) {
        source.querySelector("p").textContent = s.sourceAvailable
          ? "Connected to local session files"
          : "Session folder cannot be read.";
        const controls = el("div", "burnout-source-controls");
        const choose = el("button", "control", "Choose folder");
        choose.addEventListener("click", async () => {
          if (await action("choose")) location.reload();
        });
        if (!s.sourceAvailable)
          controls.append(
            el("span", "meta burnout-source-unavailable", "Unavailable"),
          );
        controls.append(choose);
        if (!s.sourceAvailable) {
          const retry = el("button", "control", "Retry");
          retry.onclick = () => location.reload();
          controls.append(retry);
        }
        source.replaceChildren(source.firstElementChild, controls);
      }
      const open = document.querySelector("#open-local-folder");
      if (open) {
        const details = open.closest(".setting")?.firstElementChild;
        if (details) {
          details.querySelector("span").textContent = "Local storage";
          details.querySelector("p").textContent = "Stored on this device";
        }
        open.addEventListener(
          "click",
          (event) => {
            event.stopImmediatePropagation();
            action("open");
          },
          true,
        );
      }
    }
  });
}
