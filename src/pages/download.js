import { request } from "../api/launcher.js";
import { refreshPreferences, savePreferences } from "../api/preferences.js";
import { defaultDownload, navigate, onSessionChange, session, updateSession } from "../api/session.js";
import { element, heading, notify, runTask } from "../ui/dom.js";
import downloadProgress, { downloadActive } from "../ui/download-progress.js";

export default function download() {
  const path = element("p", { className: "download-path" });
  const pathCopy = element("div", { className: "download-row-copy" }, element("h2", {}, "Game Path"), path);
  const browse = element("button", { className: "button", type: "button" }, "Change Install Path");
  const pathRow = element("div", { className: "panel download-row" }, pathCopy, browse);
  const validation = element("p", { className: "download-validation", role: "status", hidden: true });
  const verify = element("button", { className: "text-button", type: "button" }, "Verify & Repair");
  const installedActions = element("div", { className: "download-install-actions" }, verify);
  const download = element("button", { className: "button primary", type: "button" }, "Start Download");
  const pause = element("button", { className: "button", type: "button", hidden: true }, "Pause");
  const actions = element("div", { className: "download-actions" }, download, pause);
  const downloadCopy = element(
    "div",
    { className: "download-row-copy" },
    element("h2", {}, "Download Game Content"),
    element("p", {}, "Interrupted downloads resume where they left off."),
  );
  const downloadRow = element("div", { className: "panel download-row" }, downloadCopy, actions);
  const progress = downloadProgress();
  const installPath = element("div", {}, pathRow, validation);
  const rows = element("div", { className: "download-rows motion-list" }, installPath, downloadRow);
  const page = element("section", { className: "page download-page" }, heading("Download"), rows, progress, installedActions);
  let changingPath = false;
  let taskPending = false;
  let pausing = false;

  function showValidation(message, valid) {
    validation.textContent = message;
    validation.hidden = !message;
    validation.classList.toggle("success-text", valid);
  }

  function refresh() {
    const savedPath = session.settings.gamePath;
    const status = session.download;
    const active = downloadActive(status);
    const gameBusy = session.game.state !== "idle";
    const busy = active || gameBusy || taskPending || changingPath;
    const resumable = status.state === "paused" || status.state === "error";
    path.textContent = savedPath || "Choose a folder to install the game";
    path.title = savedPath;
    browse.disabled = busy;
    download.disabled = !savedPath || busy;
    download.hidden = active;
    pause.hidden = !active;
    pause.disabled = pausing;
    verify.disabled = !savedPath || busy;
    installedActions.hidden = !savedPath;

    if (resumable && status.operation === "custom") {
      download.textContent = "Resume on Play";
    } else if (resumable && status.operation === "repair") {
      download.textContent = "Resume Repair";
    } else if (resumable) {
      download.textContent = "Resume Download";
    } else if (status.state === "complete") {
      download.textContent = "Check Download";
    } else {
      download.textContent = "Start Download";
    }

    progress.update(status);
  }

  async function refreshNativeStatus() {
    const previous = session.download;
    const status = await request("downloadStatus");

    if (session.download === previous) {
      updateSession({ download: status });
    }
  }

  async function installOrRepair(action) {
    taskPending = true;
    showValidation("", false);
    refresh();

    try {
      await request(action);
      await refreshPreferences();
      await refreshNativeStatus();

      if (session.download.state === "complete") {
        const result = await request("validate", { path: session.settings.gamePath });
        showValidation(result.message, result.valid);
      }
    } finally {
      taskPending = false;
      refresh();
    }
  }

  browse.addEventListener("click", () => {
    changingPath = true;
    refresh();
    runTask(browse, async () => {
      const selected = await request("chooseFolder");

      if (!selected) {
        return;
      }

      await savePreferences({ gamePath: selected });
      updateSession({ download: { ...defaultDownload } });
      showValidation("", true);
      notify("Install folder saved.", "success");
    }).finally(() => {
      changingPath = false;
      refresh();
    });
  });
  download.addEventListener("click", () => {
    const status = session.download;
    const resumable = status.state === "paused" || status.state === "error";

    if (resumable && status.operation === "custom") {
      navigate("launch");
      return;
    }

    const action = resumable && status.operation === "repair" ? "verify" : "install";
    runTask(download, () => installOrRepair(action)).finally(refresh);
  });
  verify.addEventListener("click", () => {
    runTask(verify, () => installOrRepair("verify")).finally(refresh);
  });
  pause.addEventListener("click", () => {
    pausing = true;
    refresh();
    runTask(pause, async () => {
      await request("pauseDownload");
      await refreshNativeStatus();
    }).finally(() => {
      pausing = false;
      refresh();
    });
  });

  refresh();
  page.cleanup = onSessionChange(refresh);
  return page;
}
