import { navigate, onSessionChange, session } from "../api/session.js";
import { element, replace } from "./dom.js";
import { downloadActive } from "./download-progress.js";
import { icon } from "./icons.js";

export default function downloadNotification() {
  const ring = progressRing();
  const center = element("span", { className: "download-indicator-center", "aria-hidden": "true" });
  const indicator = element("button", { className: "download-indicator", type: "button" }, ring, center);
  const title = element("strong", { className: "download-notice-title", role: "status" });
  const detail = element("span", { className: "download-notice-detail" });
  const copy = element("span", { className: "download-notice-copy" }, title, detail);
  const mark = element("span", { className: "download-notice-mark", "aria-hidden": "true" });
  const open = element("button", { className: "download-notice-open", type: "button", onclick: () => navigate("download") }, mark, copy);
  const close = element("button", { className: "download-notice-close", type: "button", "aria-label": "Dismiss download notification" }, icon("close"));
  const header = element("div", { className: "download-notice-header" }, open, close);
  const meter = element("progress", { className: "meter download-notice-meter", max: 100, "aria-label": "Download progress" });
  const notice = element("section", { className: "download-notice", id: "download-notice", "aria-label": "Download status" }, header, meter);
  const activity = element("div", { className: "download-activity" }, notice, indicator);
  const dock = element("div", { className: "notification-dock" }, document.getElementById("notifications"), activity);
  let previous;
  let dismissed = false;
  let revealed = false;
  let hovered = false;
  let hideTimer;
  let completionTimer;

  function updateVisibility() {
    const state = session.download.state;
    const complete = state === "complete";
    const expanded = !dismissed && (complete || revealed);
    activity.hidden = state === "idle" || (complete && dismissed);
    activity.dataset.expanded = String(expanded);
    indicator.hidden = state === "idle" || complete;
    notice.inert = !expanded;
    notice.setAttribute("aria-hidden", String(!expanded));
    indicator.setAttribute("aria-expanded", String(expanded && !complete));
    indicator.setAttribute("aria-controls", "download-notice");
  }

  function reveal() {
    window.clearTimeout(hideTimer);

    if (session.download.state === "complete") {
      return;
    }

    dismissed = false;
    revealed = true;
    updateVisibility();
  }

  function conceal() {
    window.clearTimeout(hideTimer);
    hideTimer = window.setTimeout(() => {
      if (hovered || notice.contains(document.activeElement) || indicator === document.activeElement) {
        return;
      }

      revealed = false;
      updateVisibility();
    }, 150);
  }

  function refresh() {
    const status = session.download;

    if (status === previous) {
      return;
    }

    const active = downloadActive(status);
    const started = active && (!previous || !downloadActive(previous));
    const completed = status.state === "complete" && previous?.state !== "complete";

    if (started || completed) {
      dismissed = false;
      window.clearTimeout(completionTimer);
    }

    if (completed) {
      revealed = false;
      completionTimer = window.setTimeout(() => {
        dismissed = true;
        updateVisibility();
      }, 8000);
    }

    const summary = downloadSummary(status);
    const label = `${summary.title}${summary.percentage ? ` · ${summary.percentage}` : ""}`;
    indicator.dataset.state = status.state;
    indicator.title = label;
    indicator.setAttribute("aria-label", `${label}. Open Download`);
    open.setAttribute("aria-label", `${label}. Open Download`);
    ring.setAttribute("data-indeterminate", String(summary.indeterminate));
    ring.progress.setAttribute("stroke-dashoffset", String(100 - summary.percent));
    notice.dataset.state = status.state;
    activity.dataset.state = status.state;
    close.hidden = status.state !== "complete";
    meter.hidden = status.state === "complete" || status.state === "error";
    meter.setAttribute("aria-label", summary.title);

    if (summary.indeterminate) {
      meter.removeAttribute("value");
    } else {
      meter.value = summary.percent;
    }

    if (title.textContent !== summary.title) {
      title.textContent = summary.title;
    }

    detail.textContent = summary.detail;
    copy.classList.toggle("is-inline", active && Boolean(summary.percentage));
    const symbol = status.state === "complete" ? "check" : "download";

    if (status.state !== previous?.state) {
      replace(mark, icon(symbol));
    }

    if (status.state === "idle" || status.state === "complete") {
      replace(center, icon(symbol));
    } else if (status.state === "error") {
      center.textContent = "!";
    } else {
      center.textContent = summary.indeterminate ? "" : `${Math.floor(summary.percent)}%`;
    }

    previous = status;
    updateVisibility();
  }

  close.addEventListener("click", () => {
    dismissed = true;
    window.clearTimeout(completionTimer);
    updateVisibility();
  });
  indicator.addEventListener("click", () => navigate("download"));

  activity.addEventListener("pointerenter", () => {
    hovered = true;
    reveal();
  });
  activity.addEventListener("pointerleave", () => {
    hovered = false;
    conceal();
  });
  activity.addEventListener("focusin", reveal);
  activity.addEventListener("focusout", conceal);
  activity.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      dismissed = true;
      revealed = false;
      updateVisibility();
    }
  });

  refresh();
  const unsubscribe = onSessionChange(refresh);
  const cleanup = () => {
    unsubscribe();
    window.clearTimeout(hideTimer);
    window.clearTimeout(completionTimer);
  };
  return { indicator, dock, cleanup };
}

function downloadSummary(status) {
  const checking = status.verification?.phase === "checking";
  const progress = status.state === "downloading" ? status : status.verification || status;
  const total = Math.max(0, Number(progress.totalBytes) || 0);
  const completed = Math.max(0, Number(progress.completedBytes) || 0);
  const complete = status.state === "complete";
  const emptyVerification = Boolean(status.verification) && total === 0;
  let percent = 0;

  if (complete || emptyVerification) {
    percent = 100;
  } else if (total > 0) {
    percent = Math.min(100, (completed / total) * 100);
  }

  const indeterminate = downloadActive(status) && total === 0 && !emptyVerification;
  const percentage = indeterminate || status.state === "idle" ? "" : `${(Math.floor(percent * 10) / 10).toFixed(1)}%`;
  let title = "Downloading FMod";
  let detail = percentage || "Preparing game files…";

  if (status.state === "idle") {
    title = "Download";
  } else if (complete) {
    const titles = { install: "Download complete", repair: "Repair complete", custom: "Update complete" };
    title = titles[status.operation] || titles.install;
    detail = "Game files are ready to play.";
  } else if (status.state === "paused") {
    title = "Download paused";
    detail = `${percentage} · Open Download to resume`;
  } else if (status.state === "error") {
    title = "Download interrupted";
    detail = "Open Download for details.";
  } else if (checking) {
    title = "Checking files";
  } else if (status.state === "verifying") {
    title = "Verifying files";
  }

  return { title, detail, percent, percentage, indeterminate };
}

function progressRing() {
  const namespace = "http://www.w3.org/2000/svg";
  const ring = document.createElementNS(namespace, "svg");
  ring.setAttribute("class", "download-indicator-ring");
  ring.setAttribute("viewBox", "0 0 36 36");
  ring.setAttribute("aria-hidden", "true");

  for (const name of ["track", "progress"]) {
    const circle = document.createElementNS(namespace, "circle");
    circle.setAttribute("class", `download-ring-${name}`);
    circle.setAttribute("cx", "18");
    circle.setAttribute("cy", "18");
    circle.setAttribute("r", "15.5");
    circle.setAttribute("pathLength", "100");
    ring.append(circle);

    if (name === "progress") {
      circle.setAttribute("stroke-dasharray", "100");
      ring.progress = circle;
    }
  }

  return ring;
}
