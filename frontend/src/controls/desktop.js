import {
  hideRefreshFailure,
  hideLoading,
  showFailure,
  showLoading,
  showPermissions,
  showRefreshFailure,
} from "./live-states.js";
import { daysAgo, basename } from "./dom.js";
import { projectRows } from "./usage-data.js";
import { configureProfile } from "./profile.js";
import { configureSetupTray } from "./setup-tray-bridge.js";
import { settingsState } from "./settings-state.js";

export function initializeDesktop(page, livePages, failurePage) {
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
    const url = new URL("?screen=" + number, location.href);
    if (!desktop && params.has("demo")) url.searchParams.set("demo", "");
    if (project) url.searchParams.set("project", project);
    location.assign(url.href);
  };
  let snapshot;
  const get = () =>
    (snapshot ||= invoke("snapshot").then((data) => {
      if (data.setup === false && !["21", "39"].includes(page)) {
        route("21");
        return new Promise(() => {});
      }
      window.burnoutStatus?.(data);
      return data;
    }));
  let lastData;
  let refreshRender;
  const fail = () =>
    showFailure(failurePage === "42" ? "42" : page, () => invoke("change", { op: "open", path: null }));
  const mutate = async (op, path) => {
    const result = await invoke("change", { op, path: path ?? null });
    if (result === false) return false;
    snapshot = null;
    return true;
  };
  function approval(path) {
    window.burnoutProjectApproval?.show({ id: path, name: basename(path) }, async (approved) => {
      await mutate(approved ? "approve" : "ignore", path);
      route(page === "25" ? "25" : "02");
    });
  }

  window.burnout = {
    live,
    ready() {
      hideLoading();
    },
    boundary(demo, days) {
      return live ? daysAgo(days) : demo;
    },
    async setup(demo) {
      if (!live) return demo;
      showLoading();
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
      if (demo.view === "Project" && index < 0) {
        showFailure("03");
        return new Promise(() => {});
      }
      return { ...demo, projects, projectIndex: index, calendarOpen: false };
    },
    reviewFirstPending() {
      const path = lastData?.usage.pending[0];
      if (path) approval(path);
    },
    async loadProjects() {
      lastData = await get();
      return projectRows(lastData);
    },
    pendingProjects() {
      return lastData?.usage.pending ?? [];
    },
    reviewProject: approval,
    async decideProject(approved, path) {
      if (!path) return false;
      const ok = await mutate(approved ? "approve" : "ignore", path);
      if (!ok) return false;
      snapshot = null;
      try {
        lastData = await get();
        window.burnoutStatus?.(lastData);
        if (refreshRender) refreshRender(projectRows(lastData));
      } catch {
        /* mutate succeeded; UI reconciles on next snapshot */
      }
      window.dispatchEvent(new CustomEvent("burnout:project-approval-decision", { detail: { approved, path } }));
      return true;
    },
    watch(apply, { onError, onRefresh } = {}) {
      if (!live || lastData?.paused) return;
      refreshRender = apply;
      let lastSuccess = new Date();
      let refreshing = false;
      const refresh = async () => {
        if (document.hidden || !refreshRender || refreshing) return;
        refreshing = true;
        try {
          const data = await invoke("snapshot");
          if (onRefresh) onRefresh();
          else hideRefreshFailure();
          lastSuccess = new Date();
          window.burnoutStatus?.(data);
          const old = lastData;
          lastData = data;
          snapshot = Promise.resolve(data);
          if (JSON.stringify(data.usage) !== JSON.stringify(old.usage)) {
            refreshRender(projectRows(data));
          }
        } catch {
          if (onError) onError(lastSuccess, refresh);
          else showRefreshFailure(lastSuccess, refresh);
        } finally {
          refreshing = false;
        }
      };
      window.burnout.refreshUsage = refresh;
      const timer = setInterval(refresh, 20000);
      const stop = () => {
        clearInterval(timer);
        refreshRender = null;
        delete window.burnout.refreshUsage;
        window.removeEventListener("pagehide", stop);
      };
      window.addEventListener("pagehide", stop, { once: true });
      return stop;
    },

  };

  configureProfile(invoke);
  if (desktop && ["21", "39", "26"].includes(page)) {
    configureSetupTray({
      load: async () => {
        showLoading();
        try {
          return await get();
        } catch {
          fail();
          return null;
        } finally {
          hideLoading();
        }
      },
      read: (fresh) => {
        if (fresh) snapshot = null;
        return get();
      },
      route,
      mutate,
      quit: () => invoke("quit_burnout"),
    });
  }
  document.addEventListener("burnout:ready", async () => {
    if (!live) return;
    if (page === "25") {
      const refresh = async () =>
        showPermissions(await get(), {
          mutate,
          review: approval,
          refresh,
        });
      showLoading();
      try {
        await refresh();
        hideLoading();
      } catch {
        showFailure(page);
      }
      return;
    }
    if (["06", "22", "23", "24", "40", "41"].includes(page)) {
      showLoading();
      const data = await get().catch(() => showFailure("06"));
      if (!data) return;
      if ((page === "23" && !data.paused) || (page === "22" && data.sourceAvailable)) {
        route("06");
        return;
      }
      settingsState.set({ data, mutate, route });
      hideLoading();
    }
  });
}
