import { isDesktop, listen, request, startup } from "./api/launcher.js";

import { systemMotion } from "./api/preferences.js";

let reducedMotion = null;

function updateMotion() {
  document.documentElement.dataset.reducedMotion = String(reducedMotion ?? systemMotion.matches);
}

updateMotion();
systemMotion.addEventListener("change", updateMotion);

const status = document.getElementById("status");
const caption = document.getElementById("caption");
const splash = document.querySelector(".splash");
const continueButton = document.getElementById("continue");
let unsupportedPlatform = false;

function reportError(error) {
  caption.textContent = error.message;
  continueButton.hidden = false;
  splash.setAttribute("aria-busy", "false");
}

async function openLauncher() {
  if (!isDesktop) {
    window.location.href = "./index.html";
    return;
  }

  try {
    if (unsupportedPlatform) {
      await request("window", { action: "close" });
      return;
    }

    await request("finishStartup");
  } catch (error) {
    reportError(error);
  }
}

continueButton.addEventListener("click", openLauncher);

const unsubscribe = await listen("startup-progress", ({ message }) => {
  status.textContent = message;
});
if (isDesktop) {
  request("settings")
    .then((settings) => {
      reducedMotion = settings.reducedMotion;
      updateMotion();
    })
    .catch(() => {});
}

try {
  const snapshot = await startup();
  unsupportedPlatform = snapshot.unsupported === true;

  if (unsupportedPlatform) {
    document.querySelector("h1").textContent = "macOS support";
    caption.textContent = "Not supported yet. macOS support is a work in progress.";
    status.textContent = caption.textContent;
    continueButton.textContent = "Quit";
    continueButton.hidden = false;
    splash.setAttribute("aria-busy", "false");
    continueButton.focus();
  } else {
    status.textContent = snapshot.starting ? "Continuing in the launcher…" : "Ready to launch.";
    splash.setAttribute("aria-busy", "false");
    await openLauncher();
  }
} catch (error) {
  reportError(error);
} finally {
  unsubscribe();
}
