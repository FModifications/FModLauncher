import { checkLauncherUpdate, isDesktop, listen, request, startup } from "./api/launcher.js";
import { prefersReducedMotion, systemMotion } from "./api/preferences.js";
import { navigate, onSessionChange, session, updateSession } from "./api/session.js";
import login from "./pages/login.js";
import { element, notify, replace } from "./ui/dom.js";
import { enableFilterHighlights } from "./ui/filter-highlight.js";
import { icon } from "./ui/icons.js";
import { showAvatar } from "./ui/avatar.js";
import { pages } from "./ui/navigation.js";
import { loadingState } from "./ui/page-loader.js";
import windowChrome from "./ui/window-chrome.js";
import downloadNotification from "./ui/download-notification.js";

const app = document.getElementById("app");
const content = element("main", { className: "content", id: "content", tabindex: "-1" });
const navigation = element("nav", { className: "navigation", "aria-label": "Main navigation" });
const navigationGroups = new Set(pages.map((page) => page.group).filter(Boolean));
const navigationLinks = [];
let activePage;
let activeContent;
let ready = false;

for (const title of navigationGroups) {
  const group = pages.filter((page) => page.group === title);
  const links = group.map((page) => {
    const label = element("span", {}, page.title);
    return element(
      "button",
      { className: "nav-link motion-nav", "data-page": page.id, onclick: () => navigate(page.id), title: page.title, "aria-label": page.title },
      icon(page.icon),
      label,
    );
  });
  const groupTitle = element("h2", {}, title);
  navigation.append(element("div", { className: "navigation-group" }, groupTitle, links));
  navigationLinks.push(...links);
}

const profileInitial = element("span", { className: "sidebar-avatar", "aria-hidden": "true" });
const profileName = element("span", { className: "sidebar-account-name" });
const profileHint = element("small");
const profileCopy = element("span", { className: "sidebar-account-copy" }, profileName, profileHint);
const profile = element(
  "button",
  { className: "sidebar-account motion-nav", "data-page": "account", onclick: () => navigate("account") },
  profileInitial,
  profileCopy,
);
const downloadNotice = downloadNotification();
const sidebarBottom = element("div", { className: "sidebar-bottom" }, profile);
const sidebar = element("aside", { className: "sidebar", hidden: true }, navigation, sidebarBottom);
const workspace = element("div", { className: "workspace" }, sidebar, content);
const startupMessage = element("span", {}, "Starting FMod…");
const updateProgress = element("span", { role: "status", hidden: true });
document.body.classList.add("is-locked");
content.append(loadingState(startupMessage));
app.append(windowChrome(updateProgress), workspace);
document.body.append(downloadNotice.dock);
enableFilterHighlights(content);

function showPage(id) {
  if (!ready) {
    return;
  }

  const authenticated = Boolean(session.account);
  const page = pages.find((entry) => entry.id === id) || pages[0];
  const nextPage = authenticated ? page.id : "login";

  if (activePage === nextPage) {
    return;
  }

  activeContent?.cleanup?.();
  activePage = nextPage;
  activeContent = authenticated ? page.render() : login();
  activeContent.classList.add("motion-page");
  const headingCopy = activeContent.querySelector(".page-heading-copy");

  headingCopy?.before(element("span", { className: "page-heading-icon", "aria-hidden": "true" }, icon(page.icon)));
  replace(content, activeContent);
  content.scrollTop = 0;

  for (const link of [...navigationLinks, profile]) {
    const active = link.dataset.page === activePage;
    link.classList.toggle("active", active);

    if (active) {
      link.setAttribute("aria-current", "page");
    } else {
      link.removeAttribute("aria-current");
    }
  }
}

window.addEventListener("navigate", (event) => showPage(event.detail));
let previousAccount;
function refreshProfile() {
  const account = session.account;

  if (!ready || account === previousAccount) {
    return;
  }

  previousAccount = account;
  sidebar.hidden = !account;
  document.body.classList.toggle("is-locked", !account);
  const name = account || "Sign in";
  profileName.textContent = name;
  profileHint.textContent = account ? "Account settings" : "Your FMod account";
  profile.setAttribute("aria-label", account ? `Account settings for ${account}` : name);
  profile.title = name;
  showAvatar(profileInitial, account, account ? account.slice(0, 1).toUpperCase() : icon("user"));
  showPage("launch");
  const focusTarget = account ? content : activeContent.querySelector("button");
  focusTarget?.focus({ preventScroll: true });

  if (isDesktop && account) {
    request("presence").catch(() => {});
  }
}

function refreshMotion() {
  const reducedMotion = prefersReducedMotion();
  document.documentElement.dataset.reducedMotion = String(reducedMotion);
}

function enableEntrances() {
  if (document.hidden || (isDesktop && !document.hasFocus())) {
    return;
  }

  document.documentElement.dataset.motionReady = "true";
  window.removeEventListener("focus", enableEntrances);
  document.removeEventListener("visibilitychange", enableEntrances);
}

// The main webview can render behind the splash before its entrance is visible.
window.addEventListener("focus", enableEntrances);
document.addEventListener("visibilitychange", enableEntrances);
enableEntrances();
systemMotion.addEventListener("change", refreshMotion);
onSessionChange(refreshMotion);
refreshMotion();
onSessionChange(refreshProfile);
refreshProfile();
onSessionChange(() => {
  const message = session.update.status === "deferred" ? session.update.message : "";
  if (updateProgress.textContent !== message) {
    updateProgress.textContent = message;
    updateProgress.hidden = !message;
  }
});

async function connect() {
  let stopStartupProgress = () => {};
  try {
    let expired = false;
    let gameChanged = false;
    let downloadChanged = false;

    if (isDesktop) {
      stopStartupProgress = await listen("startup-progress", ({ message }) => {
        startupMessage.textContent = message;
      });
      request("settings")
        .then((settings) => {
          if (!ready) {
            updateSession({ settings });
          }
        })
        .catch(() => {});
      await listen("session-expired", () => {
        expired = true;
        updateSession({ account: null });
        notify("Your session has expired. Sign in again to continue.");
      });
      await listen("game-status", (value) => {
        gameChanged = true;
        updateSession({ game: value });
      });
      await listen("download-progress", (value) => {
        downloadChanged = true;
        updateSession({ download: value });
      });
      await listen("game-log", (message) => {
        if (session.game.state === "preparing") {
          updateSession({ game: { ...session.game, message } });
        }
      });
    }

    let snapshot;

    try {
      snapshot = await startup();
    } catch (error) {
      snapshot = { account: null };
      notify(error.message);
    }

    if (expired) {
      snapshot.account = null;
    }

    ready = true;
    updateSession(snapshot);

    if (snapshot.update?.status === "deferred") {
      void checkLauncherUpdate();
    }

    const notices = [snapshot.recoveryNotice, snapshot.warning].filter(Boolean);
    if (notices.length) {
      notify(notices.join(" "), "info");
    }

    if (isDesktop) {
      const [game, download] = await Promise.all([request("game"), request("downloadStatus")]);

      if (!gameChanged) {
        updateSession({ game });
      }

      if (!downloadChanged) {
        updateSession({ download });
      }
    }
  } catch (error) {
    if (!ready) {
      ready = true;
      updateSession({ account: null });
    }

    notify(error.message);
  } finally {
    stopStartupProgress();
  }
}

window.setInterval(() => {
  if (!isDesktop) {
    return;
  }

  const action = session.account ? "presence" : "status";
  request(action)
    .then(() => updateSession({ backendOnline: true }))
    .catch(() => updateSession({ backendOnline: false }));
}, 30000);

await connect();
