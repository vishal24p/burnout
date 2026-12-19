(() => {
  "use strict";
  const invoke = window.__TAURI_INTERNALS__?.invoke;
  const params = new URLSearchParams(location.search);
  const page = location.pathname.match(/(\d\d)\.html$/)?.[1];
  const desktop = Boolean(invoke);
  const live = desktop;
  const livePages = ["01", "02", "03", "06", "21", "22", "23", "24", "39", "40", "41"];
  if (live && page && !livePages.includes(page)) {
    location.replace("02.html");
    return;
  }
  const root = document.documentElement;
  if (live && ["01", "02", "03", "04", "05", "07", "08", "09", "10"].includes(page)) {
    root.classList.add("burnout-loading");
    const style = document.createElement("style");
    style.textContent = ".burnout-loading .window-shell > main{visibility:hidden}.burnout-loading .window-shell::after{content:'Loading local usage…';position:absolute;top:90px;left:110px;color:#aaa;font:14px sans-serif}";
    document.head.append(style);
  }
  if (desktop) {
    root.classList.add("burnout-native");
    try {
      root.classList.toggle("burnout-collapsed", localStorage.getItem("burnout.sidebarCollapsed") === "true");
    } catch {}
  }
  const screens = window.burnoutRoutes;
  const route = (number, project) => {
    if (live && !livePages.includes(number)) return;
    const url = new URL(number + ".html", location.href);
    if (!desktop && params.has("demo")) url.searchParams.set("demo", "");
    if (project) url.searchParams.set("project", project);
    location.assign(url.href);
  };
  const el = (tag, cls, value) => {
    const node = document.createElement(tag);
    if (cls) node.className = cls;
    if (value != null) node.textContent = value;
    return node;
  };
  const daysAgo = days => {
    const d = new Date();
    d.setDate(d.getDate() - days);
    return [d.getFullYear(), String(d.getMonth()+1).padStart(2,"0"),String(d.getDate()).padStart(2,"0")].join("-");
  };
  const basename = path => path.split(/[\\/]/).filter(Boolean).at(-1) || path;
  let snapshot;
  const get = () => snapshot ||= invoke("snapshot").then(data => { window.burnoutStatus?.(data); return data; });
  let lastData;
  let refreshRender;
  let projectTemplate;
  const hasDate = timestamp => {
    const match = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2})(?:\.\d+)?)?(?:Z|[+-]\d{2}:\d{2})?$/.exec(timestamp);
    if (!match || Number(match[4]) > 23 || Number(match[5]) > 59 || Number(match[6] || 0) > 59 || !Number.isFinite(Date.parse(timestamp))) return false;
    const date = new Date(Date.UTC(Number(match[1]), Number(match[2]) - 1, Number(match[3])));
    return date.getUTCFullYear() === Number(match[1]) && date.getUTCMonth() === Number(match[2]) - 1 && date.getUTCDate() === Number(match[3]);
  };
  const projectRows = data => Object.entries(data.usage.projects).map(([path, sessions]) => ({
    name: basename(path), path, id: path,
    sessions: sessions.map(s => ({
      id:s.id, n: typeof s.title === "string" && s.title.trim() ? s.title : "Session " + s.id.slice(0, 8), date: hasDate(s.timestamp) ? s.timestamp.slice(0,10) : "Unknown date", t: hasDate(s.timestamp) ? s.timestamp.slice(11,16) : "",
      state: s.partial ? "Partial telemetry" : "Recorded",
      rows: s.usage.map(u => [s.role || "Unknown role", u.model, u.effort, u.tokens / 1000, Number.isFinite(u.estimated_credits) ? u.estimated_credits : NaN])
    }))
  }));
  const fail = error => {
    const node = el("div","panel","Burnout could not load local usage. " + String(error));
    node.setAttribute("role","alert");
    (document.querySelector("main") || document.body).replaceChildren(node);
    root.classList.remove("burnout-loading");
  };
  const action = async (op, path) => {
    try { await invoke("change", {op, path: path ?? null}); snapshot = null; return true; }
    catch (e) { fail(e); return false; }
  };
  function showAccountLimits(panel, account) {
    const title = panel.querySelector("h2");
    const body = el("div", "account-limits-body");
    body.append(el("p", "section-note", "Loading current account usage…"));
    panel.replaceChildren(title, body);
    let active = true;
    const refresh = async () => {
      try {
        const data = await invoke("account_limits");
        if (!active) return;
        const parts = [];
        if (data.plan) parts.push(el("p", "section-note", `Plan: ${data.plan}`));
        const windows = el("div", "quota-windows");
        for (const [index, window] of [data.primary, data.secondary].entries()) {
          if (!window || !Number.isFinite(window.used_percent)) continue;
          const minutes = window.window_minutes;
          const label = minutes === 300 ? "5-hour window" : minutes === 10080 ? "Weekly window" : minutes === 43200 ? "Monthly window" : Number.isFinite(minutes) ? `${minutes}-minute window` : `Usage window ${index + 1}`;
          const remaining = Math.max(0, Math.min(100, 100 - window.used_percent));
          const text = `${remaining.toFixed(1)}%`;
          const item = el("div", "quota-window");
          item.dataset.quotaState = remaining <= 10 ? "critical" : remaining <= 25 ? "low" : "normal";
          item.append(el("div", "quota-heading", label));
          const value = el("div", "quota-value");
          value.append(el("strong", "mono", text), el("span", null, "left"));
          item.append(value);
          const meter = el("div", "quota-meter");
          meter.setAttribute("role", "meter");
          meter.setAttribute("aria-label", `${label} allowance remaining`);
          meter.setAttribute("aria-valuemin", "0");
          meter.setAttribute("aria-valuemax", "100");
          meter.setAttribute("aria-valuenow", String(remaining));
          meter.setAttribute("aria-valuetext", `${text} remaining`);
          const fill = el("span");
          fill.style.height = `${remaining}%`;
          meter.append(fill);
          item.append(meter);
          const meta = el("div", "quota-meta");
          if (window.resets_at) meta.append(el("span", null, `Resets ${new Date(window.resets_at * 1000).toLocaleString()}`));
          item.append(meta);
          windows.append(item);
        }
        if (windows.children.length) parts.push(windows);
        else parts.push(el("p", "section-note", "Usage limits unavailable."));
        if (data.checked_at) parts.push(el("p", "section-note", `Checked ${new Date(data.checked_at * 1000).toLocaleString()}`));
        body.replaceChildren(...parts);
      } catch (_) {
        if (active) body.replaceChildren(el("p", "section-note", "Current account limits unavailable. Check Codex sign-in and try again."));
      }
    };
    refresh();
    const timer = setInterval(() => { if (!document.hidden) refresh(); }, 60000);
    window.addEventListener("pagehide", () => { active = false; clearInterval(timer); }, {once:true});
  }

  let approvalHandlers;
  function approval(path) {
    const modal = document.querySelector("#project-approval-dialog");
    if (!modal || !window.burnoutProjectApproval) return;
    approvalHandlers?.abort();
    approvalHandlers = new AbortController();
    window.burnoutProjectApproval.show({id:path, name:basename(path)});
    modal.querySelector("#approval-project-copy").textContent = "Allow Burnout to track recorded token usage for this project?";
    ["#approval-approve", "#approval-ignore"].forEach((id, i) => {
      const button = modal.querySelector(id);
      button.addEventListener("click", async event => {
        event.stopImmediatePropagation();
        const buttons = modal.querySelectorAll("#approval-approve, #approval-ignore");
        if (button.disabled) return;
        buttons.forEach(control => { control.disabled = true; });
        try {
          if (await action(i ? "ignore" : "approve", path)) route("02");
        } finally {
          buttons.forEach(control => { control.disabled = false; });
        }
      }, {capture: true, signal:approvalHandlers.signal});
    });
  }

  window.burnout = {
    live,
    ready() { root.classList.remove("burnout-loading"); },
    loadSwitzer() {
      // The designer's licensed webfont provider remains the source; no Switzer binary is shipped.
      // Desktop stays offline and can use Switzer installed by its owner.
      if (live) return;
      const link = el("link");
      link.rel = "stylesheet";
      link.href = "https://api.fontshare.com/v2/css?f[]=switzer@400,500,600&display=swap";
      document.head.append(link);
    },
    boundary(demo, days) { return live ? daysAgo(days) : demo; },
    async setup(demo) {
      if (!live) return demo;
      const data = await get().catch(e => { fail(e); throw e; });
      lastData = data;
      const projects = projectRows(data);
      let index = projects.findIndex(p => p.path === params.get("project"));
      if (demo.view === "Project") {
        const project = projects[index];
        if (!project) { route("02"); return new Promise(() => {}); }
        for (const node of document.querySelectorAll("h1")) node.textContent = project.name;
        document.querySelector(".crumb span:last-child, .breadcrumb span:last-child")?.replaceChildren(project.name);
        document.title = project.name + " · Burnout";
      }
      if (demo.view === "Overview") {
        // The reference includes illustrative allowance and prices. Never present them as live.
        const mo = new MutationObserver(() => {
          const account = [...document.querySelectorAll("h2")].find(n=>["Account allowance","Usage limits"].includes(n.textContent.trim()));
          if (account && !account.parentElement.dataset.liveQuota) {
            const panel = account.parentElement;
            panel.dataset.liveQuota = "true";
            showAccountLimits(panel, account);
          }
          const trend = document.getElementById("trend-title");
          if (trend && trend.textContent !== "Usage over time") trend.textContent = "Usage over time";
          const plot = document.getElementById("plot");
          if (plot && !plot.dataset.liveNote) {
            plot.dataset.liveNote = "true";
            plot.parentElement.querySelector(".section-note")?.replaceChildren("Recorded locally. Account charges are not inferred.");
          }
        });
        const c = document.querySelector("#content");
        if (c) mo.observe(c, {childList:true, subtree:true});
      }
      const label = document.querySelector("#date-label");
      if (label) label.textContent = daysAgo(6) + " – " + daysAgo(0);
      return {...demo, projects, projectIndex:index, calendarOpen:false};
    },
    watch(apply) {
      if (!live || lastData?.paused) return;
      refreshRender = apply;
      const refresh = async () => {
        if (document.hidden || !refreshRender) return;
        try {
          const data = await invoke("snapshot");
          window.burnoutStatus?.(data);
          const old = lastData;
          lastData = data;
          snapshot = Promise.resolve(data);
          if(JSON.stringify(data.usage.projects)!==JSON.stringify(old.usage.projects) ||
             JSON.stringify(data.usage.pending)!==JSON.stringify(old.usage.pending)) {
            refreshRender(projectRows(data));
          }
        } catch (error) { console.warn("Could not refresh local snapshot",error); }
      };
      const timer=setInterval(refresh,20000);
      window.addEventListener("pagehide",()=>{clearInterval(timer);refreshRender=null},{once:true});
    },
    directory(projects, visible, sum, allrows, tok) {
      const list = document.querySelector("#content > .project-list");
      projectTemplate ||= list.querySelector("a.project-row").cloneNode(true);
      const empty = list.querySelector("#project-empty");
      const noProjects = list.querySelector("#no-monitored-projects");
      const query = document.querySelector("#search-projects")?.value.toLowerCase() || "";
      const rows = [];
      for (const p of projects.filter(p=>(p.name+" "+p.path).toLowerCase().includes(query))) {
        const sessions = visible(p);
        const row = projectTemplate.cloneNode(true);
        row.removeAttribute("data-doop-on");
        row.removeAttribute("data-doop-action");
        row.href = "03.html?project="+encodeURIComponent(p.path);
        row.title = p.path;
        row.querySelector(".primary").textContent = p.name;
        row.querySelector(".meta").textContent = p.path;
        row.querySelector('[data-val="sessions"]').textContent = sessions.length;
        row.querySelector('[data-val="tokens"]').textContent = tok(sum(allrows(sessions))[0]);
        const credits = sum(allrows(sessions))[1];
        row.querySelector('[data-val="credits"]').textContent = Number.isFinite(credits) ? credits.toFixed(2) : "—";
        rows.push(row);
      }
      for (const path of lastData.usage.pending) {
        if (query && !path.toLowerCase().includes(query)) continue;
        const row = el("div","panel row");
        row.append(el("div","primary",basename(path)));
        const review = el("button","control","Review monitoring");
        review.onclick = () => approval(path);
        row.append(review);
        rows.push(row);
      }
      const undated = projects.flatMap(p => p.sessions.filter(s => s.date === "Unknown date").map(s => ({p, s})))
        .filter(({p}) => !query || (p.name + " " + p.path).toLowerCase().includes(query));
      if (undated.length) {
        const section = el("section", "panel");
        section.append(el("h2", "subheading", "Sessions with unknown date"));
        section.append(el("p", "meta", "Excluded from date-range totals."));
        for (const {p, s} of undated) {
          const details = el("details", "role-usage");
          details.append(el("summary", null, `${p.name} · ${s.n} · ${tok(sum(s.rows)[0])} · Unknown date · ${s.state}`));
          for (const [role, model, effort, tokens] of s.rows) {
            details.append(el("p", "model-row", `${role} · ${model} · ${effort} · ${tok(tokens)}`));
          }
          section.append(details);
        }
        rows.push(section);
      }
      empty.textContent = query ? "No matching projects" : "No approved projects yet";
      const noMonitoredProjects = !query && rows.length === 0;
      empty.hidden = rows.length !== 0 || noMonitoredProjects;
      if (noProjects) noProjects.hidden = !noMonitoredProjects;
      const heading = document.querySelector('#content > .project-row.head');
      if (heading) heading.hidden = noMonitoredProjects;
      list.replaceChildren(...rows, ...(noProjects ? [noProjects] : []), empty);
    }
  };

  let profile;
  let setupName;
  const loadProfile = () => profile ||= invoke("profile_name", {name: null}).catch(error => {
    profile = null;
    throw error;
  });

  function nameForm(onSaved, inline = false) {
    const form = el("form", "burnout-name-form");
    const field = el("label", null, inline ? null : "Your name");
    const input = el("input");
    input.required = true;
    if (inline) input.setAttribute("aria-label", "Your name");
    input.autocomplete = "name";
    input.name = "name";
    field.append(input);
    const save = el("button", null, "Save name");
    save.type = "submit";
    const status = el("span", "burnout-name-status");
    const message = (text, error = false) => {
      status.setAttribute("role", error ? "alert" : "status");
      status.textContent = text;
    };
    const commit = async () => {
      if (save.disabled) return false;
      if (!input.value.trim()) {
        message("Enter your name.", true);
        input.focus();
        return false;
      }
      save.disabled = input.readOnly = true;
      try {
        const name = await invoke("profile_name", {name: input.value});
        profile = Promise.resolve(name);
        input.value = name;
        onSaved(name);
        message("Name saved.");
        return true;
      } catch {
        message("Could not save your name. Use 1–60 characters and try again.", true);
        return false;
      } finally {
        save.disabled = input.readOnly = false;
      }
    };
    form.addEventListener("submit", event => { event.preventDefault(); void commit(); });
    form.append(field, save, status);
    const ready = inline ? Promise.resolve(null) : loadProfile().then(name => {
      if (name && !input.value && !input.readOnly) input.value = name;
      return name;
    }).catch(() => null);
    return {form, input, save, status, commit, ready};
  }

  function wireProfile() {
    const account = document.querySelector("#burnout-account");
    const identity = account.querySelector(".burnout-account-identity");
    const nameText = identity.querySelector(".burnout-account-name");
    const pencil = identity.querySelector(".burnout-edit-name");
    const tooltip = document.querySelector("#burnout-account-tooltip");
    let savedName;
    let edit;
    const showName = name => {
      savedName = name;
      nameText.textContent = name || "Add your name";
      tooltip.textContent = name || "Account";
    };
    const stopEditing = focus => {
      if (!edit || edit.save.disabled && !focus) return;
      edit.form.hidden = true;
      identity.hidden = false;
      if (focus && account.matches(":popover-open")) pencil.focus();
    };
    const refreshName = () => loadProfile().then(showName).catch(() => {});
    void refreshName();
    pencil.addEventListener("click", () => {
      if (!edit) {
        edit = nameForm(name => { showName(name); stopEditing(true); }, true);
        const cancel = el("button", null, "Cancel");
        cancel.type = "button";
        cancel.onclick = () => { if (!edit.save.disabled) stopEditing(true); };
        edit.form.insertBefore(cancel, edit.status);
        edit.form.addEventListener("keydown", event => {
          if (event.key !== "Escape") return;
          event.preventDefault();
          event.stopPropagation();
          if (!edit.save.disabled) stopEditing(true);
        });
        identity.after(edit.form);
      }
      edit.status.textContent = "";
      edit.input.value = savedName || "";
      identity.hidden = true;
      edit.form.hidden = false;
      edit.input.focus();
      edit.input.select();
    });
    account.addEventListener("beforetoggle", ({newState}) => {
      if (newState === "closed") stopEditing(false);
      else if (!profile) void refreshName();
    });
    if (page === "21" || page === "39") {
      setupName = nameForm(showName);
      document.querySelector(".op-panel").before(setupName.form);
    }
  }

  async function ensureName() {
    try { if (await loadProfile()) return true; } catch {}
    return setupName?.commit();
  }

  function wireNotifications() {
    const panel = document.querySelector("#burnout-notifications");
    const summary = panel.querySelector(".burnout-notice-summary");
    const details = panel.querySelector(".burnout-notice-detail");
    const projects = panel.querySelector(".burnout-notice-projects");
    let request = 0;
    panel.addEventListener("beforetoggle", async ({newState}) => {
      const run = ++request;
      if (newState !== "open") return;
      summary.textContent = "Checking notifications…";
      details.textContent = "";
      projects.hidden = true;
      try {
        const {usage} = await invoke("snapshot");
        if (run !== request) return;
        const count = usage.pending.length;
        summary.textContent = count === 0 ? "You're all caught up!" :
          count === 1 ? "1 project needs approval" : count + " projects need approval";
        details.textContent = count ? "Review which projects Burnout can monitor." :
          "Project approvals will appear here when they need your attention.";
        projects.hidden = count === 0;
      } catch {
        if (run !== request) return;
        summary.textContent = "Notifications are unavailable";
        details.textContent = "Reopen this panel to try again.";
      }
    });
  }

  function wireWindowControls() {
    const win = window.__TAURI__?.window?.getCurrentWindow();
    const bar = document.querySelector(".burnout-titlebar");
    if (!win || !bar) return;
    const max = bar.querySelector('[data-window-action="maximize"]');
    const syncMaximize = async () => {
      const maximized = await win.isMaximized();
      max.dataset.maximized = String(maximized);
      max.title = maximized ? "Restore" : "Maximize";
      max.setAttribute("aria-label", max.title);
    };
    const actions = {minimize: () => win.minimize(), maximize: async () => {
      await win.toggleMaximize();
      await syncMaximize();
    }, close: () => win.close()};
    bar.addEventListener("click", event => {
      const action = event.target.closest("button")?.dataset.windowAction;
      if (Object.hasOwn(actions, action)) actions[action]().catch(error => console.error("Window control:", error));
    });
    let resize;
    window.addEventListener("resize", () => {
      clearTimeout(resize);
      resize = setTimeout(() => syncMaximize().catch(console.error), 120);
    });
    syncMaximize().catch(console.error);
  }
  document.addEventListener("DOMContentLoaded", () => {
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
        try { localStorage.setItem("burnout.sidebarCollapsed", String(collapsed)); } catch {}
        sync();
      });
      sync();
    }
    const theme = document.querySelector(".sidebar-theme-wrap");
    if (theme) document.querySelector(".burnout-theme")?.append(theme);
    const logo = document.querySelector('#burnout-navigation img[alt="Burnout logo"]');
    if (logo) {
      const sync = () => {
        logo.src = root.dataset.theme === "light" ? "../assets/burnout-logo-light.svg" : "../assets/burnout-logo.svg";
      };
      sync();
      new MutationObserver(sync).observe(root, {attributes: true, attributeFilter: ["data-theme"]});
    }
    if (live) {
      wireProfile();
      wireNotifications();
    } else {
      document.querySelector(".burnout-account-button").hidden = true;
      root.classList.add("burnout-demo");
    }
    const label = document.querySelector(".burnout-version");
    const app = window.__TAURI__?.app;
    if (!label || !app) return;
    app.getVersion().then(version => {
      label.textContent = "v" + version;
      label.hidden = false;
    }).catch(error => console.error("Could not read the running app version:", error));
  });

  document.addEventListener("click", async event => {
    if (live && page === "24" && event.target.closest("#delete-action")) {
      event.preventDefault();
      event.stopImmediatePropagation();
      const button = event.target.closest("#delete-action");
      if (button.disabled) return;
      button.disabled = true;
      try {
        await invoke("change", {op:"forget", path:null});
        snapshot = null;
        route("40");
      } catch (error) {
        fail(error);
      }
      return;
    }
    const target = event.target.closest("[data-doop-action]");
    if (!target) return;
    const [kind,id] = (target.dataset.doopAction || "").split(":");
    if (kind!=="navigate" || !screens[id]) return;
    event.preventDefault();
    if (live) {
      const label = target.textContent.trim();
      if (setupName && ["Start monitoring", "Continue without monitoring", "Choose folder", "Retry detection"].includes(label)) {
        if (!await ensureName()) return;
      }
      if (page==="21" && label==="Start monitoring") {
        const info = await get().catch(fail);
        if (info?.sourceAvailable && await action("start")) route("02"); else if(info) route("39");
        return;
      }
      if (label==="Pause monitoring" || label==="Resume monitoring") {
        if (await action(label==="Pause monitoring"?"pause":"resume")) route(label==="Pause monitoring"?"23":"06");
        return;
      }
      if (page==="41" && label==="Try again") { route("24"); return; }
      if (page==="39" && label==="Choose folder") {
        if (await action("choose")) {
          const info=await get().catch(fail);
          if(info?.sourceAvailable && await action("start")) route("02");
        }
        return;
      }
      if (page==="39" && label==="Continue without monitoring") {
        if (await action("skip")) route("02");
        return;
      }
      if (page==="39" && label==="Retry detection") {
        const info = await get().catch(fail);
        if(info?.sourceAvailable && await action("start")) route("02");
        return;
      }
      if (label==="Manage projects") { route("02"); return; }
      if (label==="Projects") { route("02"); return; }
    }
    route(screens[id]);
  }, true);

  document.addEventListener("DOMContentLoaded", async () => {
    if (!live) return;
    if (page==="21") {
      try { if ((await get()).setup) route("02"); } catch (e) { fail(e); }
      return;
    }
    if (["06","22","23","24","40","41"].includes(page)) {
      const s = await get().catch(fail);
      if (!s) return;
      if (page==="06" && s.paused) { route("23"); return; }
      const toggles = {
        "Start with Windows": ["startWithWindows", "startup"],
        "Keep running in the tray": ["keepInTray", "tray"],
        "Notifications": ["notificationsEnabled", "notifications"],
        "Project detection": ["autoTrackProjects", "auto-track", true]
      };
      for (const b of document.querySelectorAll(".toggle")) {
        const setting = toggles[b.getAttribute("aria-label")];
        if (!setting) {
          b.setAttribute("aria-checked", "false"); b.disabled = true; b.title = "Not available in this build";
          b.insertAdjacentElement("afterend", el("span", "meta", "Not available"));
          continue;
        }
        const [field, operation, inverted] = setting;
        b.setAttribute("aria-checked", String(inverted ? !s[field] : Boolean(s[field])));
        b.addEventListener("click", async event => {
          event.preventDefault(); event.stopImmediatePropagation();
          if (b.disabled) return;
          b.disabled = true;
          const next = b.getAttribute("aria-checked") !== "true";
          try {
            await invoke("change", {op: operation + (inverted ? (next ? "-off" : "-on") : (next ? "_on" : "_off")), path: null});
            snapshot = null;
            b.setAttribute("aria-checked", String(next));
          } catch (error) {
            b.title = "Could not save setting: " + String(error);
            b.insertAdjacentElement("afterend", el("span", "meta", b.title));
          } finally { b.disabled = false; }
        }, true);
      }
      const source = document.querySelector(".settings-layout .source-setting");
      if (source) {
        source.querySelector("p").textContent = s.sourceAvailable
          ? "Connected to local session files"
          : "Session folder cannot be read.";
        const controls = el("div","burnout-source-controls");
        const choose = el("button","control","Choose folder");
        choose.addEventListener("click",async()=>{ if(await action("choose")) location.reload(); });
        if (!s.sourceAvailable) controls.append(el("span","meta burnout-source-unavailable","Unavailable"));
        controls.append(choose);
        if (!s.sourceAvailable) {
          const retry = el("button","control","Retry");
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
        open.addEventListener("click",event=>{event.stopImmediatePropagation();action("open");},true);
      }
    }
  });
})();
