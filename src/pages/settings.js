import { checkLauncherUpdate, listen, request } from "../api/launcher.js";
import { prefersReducedMotion, savePreferences, systemMotion } from "../api/preferences.js";
import { onSessionChange, session } from "../api/session.js";
import { element, heading, notify, runTask } from "../ui/dom.js";
import { icon } from "../ui/icons.js";

const preferences = [
  { key: "reducedMotion", title: "Reduced motion", description: "Turn off interface animations and animated effects." },
  { key: "minimizeOnLaunch", title: "Minimize when the game starts", description: "Keep the launcher out of the way while you play." },
];

export default function settings() {
  const preferencePanel = element("section", { className: "panel preferences-panel motion-list" });
  const preferenceInputs = [];
  const preferenceListeners = new AbortController();

  for (const preference of preferences) {
    const readSetting = preference.key === "reducedMotion" ? () => prefersReducedMotion() : () => session.settings[preference.key];
    const label = element("div", {}, element("strong", {}, preference.title), element("p", {}, preference.description));
    const input = element("input", {
      type: "checkbox",
      role: "switch",
      checked: readSetting(),
      "aria-label": preference.title,
    });
    input.addEventListener("change", () => {
      for (const control of preferenceInputs) {
        control.disabled = true;
      }

      runTask(input, async () => {
        try {
          await savePreferences({ [preference.key]: input.checked });
        } catch (error) {
          input.checked = readSetting();
          throw error;
        }
      }).finally(() => {
        for (const control of preferenceInputs) {
          control.disabled = false;
        }
      });
    });
    if (preference.key === "reducedMotion") {
      systemMotion.addEventListener(
        "change",
        () => {
          if (!input.disabled) {
            input.checked = readSetting();
          }
        },
        { signal: preferenceListeners.signal },
      );
    }

    preferenceInputs.push(input);
    const toggle = element("span", { className: "toggle" }, input, element("span", { className: "toggle-track" }));
    preferencePanel.append(element("label", { className: "setting-row" }, label, toggle));
  }

  const updateLabel = element("strong", {}, "Launcher updates");
  const updateMessage = element("p", { className: "update-message", role: "status" });
  const check = element("button", { className: "button" }, icon("refresh"), "Check for updates");
  const install = element("button", { className: "button primary", hidden: true }, "Install update & restart");
  const actions = element("div", { className: "form-actions update-actions" }, check, install);
  const updateDetails = element("div", {}, updateLabel, updateMessage);
  const updates = element("section", { className: "panel update-panel motion-item" }, updateDetails, actions);
  let disposed = false;
  let unsubscribe = () => {};
  listen("update-progress", ({ received, total }) => {
    if (total) {
      const percent = Math.min(100, Math.round((received / total) * 100));
      updateMessage.textContent = `Downloading the launcher update… ${percent}%`;
    }
  })
    .then((stop) => {
      if (disposed) {
        stop();
      } else {
        unsubscribe = stop;
      }
    })
    .catch((error) => notify(error.message));

  let installing = false;
  function showUpdate(update) {
    const busy = session.game.state !== "idle";
    install.disabled = installing || busy;
    install.hidden = update.status !== "available";

    if (installing) {
      return;
    }

    if (update.status === "available" && busy) {
      updateMessage.textContent = "Close the game and finish or pause file operations to install the update.";
    } else if (update.status === "available") {
      updateMessage.textContent = `Version ${update.version} is ready to install.`;
    } else if (update.status === "current") {
      updateMessage.textContent = "You're running the latest version.";
    } else {
      updateMessage.textContent = update.message || "Updates haven't been checked yet.";
    }
  }

  function checkForUpdates() {
    runTask(check, async () => {
      showUpdate({ status: "checking", message: "Checking for updates…" });
      const update = await checkLauncherUpdate();

      if (disposed) {
        return;
      }

      showUpdate(update);
      if (update.status === "error") {
        notify(update.message);
      }
    });
  }

  check.addEventListener("click", checkForUpdates);
  install.addEventListener("click", () => {
    installing = true;
    runTask(install, async () => {
      updateMessage.textContent = "Downloading the launcher update…";
      await request("installUpdate");
    }).finally(() => {
      installing = false;
      showUpdate(session.update);
    });
  });

  const stopSession = onSessionChange(() => showUpdate(session.update));
  showUpdate(session.update);
  if (session.update.status === "deferred" || session.update.status === "checking") {
    checkForUpdates();
  }

  const page = element("section", { className: "page settings-page" }, heading("Settings"));
  page.append(preferencePanel);
  page.append(element("h2", { className: "section-label" }, "Launcher"), updates);
  page.append(element("p", { className: "version-note" }, `FMod Launcher ${session.version}`));
  page.cleanup = () => {
    disposed = true;
    preferenceListeners.abort();
    unsubscribe();
    stopSession();
  };
  return page;
}
