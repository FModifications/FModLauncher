import { request } from "../api/launcher.js";
import { navigate, onSessionChange, session, updateSession } from "../api/session.js";
import { element, emptyState, heading, runTask } from "../ui/dom.js";
import { loadContent } from "../ui/page-loader.js";
import { icon } from "../ui/icons.js";
import patchNote from "../ui/patch-note.js";
import downloadProgress, { downloadActive } from "../ui/download-progress.js";

const launchStates = {
  idle: { title: "Launch game", description: "Ready to launch." },
  preparing: { title: "Launching FMod", description: "Preparing the game. Keep this window open." },
  running: { title: "Game running", description: "FMod is running on this device." },
};
const setupState = { title: "Set up game", description: "Choose a folder to install FMod or locate an existing copy." };
const downloadTitles = { install: "Downloading FMod", repair: "Repairing FMod", custom: "Updating FMod" };

export default function launch() {
  const homeHeading = heading("Home");
  const welcome = homeHeading.querySelector("h1");
  const gameTitle = element("h2", { id: "launch-heading" }, "FMod Game");
  const description = element("p", { className: "launch-description" });
  const title = element("span");
  const launchMark = element("span", { className: "launch-mark", "aria-hidden": "true" });
  const button = element("button", { className: "button primary launch-button" }, launchMark, title);
  const stop = element("button", { className: "button", hidden: true }, "Stop game");
  const progress = downloadProgress();
  const viewDownload = element("button", { className: "button", onclick: () => navigate("download"), hidden: true }, "View download");
  const actions = element("div", { className: "launch-actions" }, button, viewDownload, stop);
  const copy = element("div", { className: "launch-copy" }, gameTitle, description, actions);
  const scene = element("div", { className: "launch-scene motion-artwork", "aria-hidden": "true" });
  const hero = element("section", { className: "launch-hero panel motion-item", "aria-labelledby": "launch-heading" }, scene, copy);
  const openUpdate = element("button", { className: "text-button", onclick: () => navigate("settings") }, "View update", icon("arrow"));
  const updateNotice = element(
    "div",
    { className: "update-notice motion-item", hidden: true },
    element("span", {}, "A new version of FMod Launcher is available."),
    openUpdate,
  );

  function refresh() {
    welcome.textContent = `Welcome back, ${session.account || "player"}`;
    const running = session.game.state === "running";
    const preparing = session.game.state === "preparing";
    const downloading = downloadActive(session.download);
    const idle = session.settings.gamePath ? launchStates.idle : setupState;
    const stateText = running || preparing ? launchStates[session.game.state] : idle;
    title.textContent = downloading ? downloadTitles[session.download.operation] || stateText.title : stateText.title;

    if (downloading) {
      description.textContent = "Game files are being prepared.";
    } else if (preparing) {
      description.textContent = session.game.message || stateText.description;
    } else {
      description.textContent = stateText.description;
    }

    button.disabled = session.game.state !== "idle" || downloading;
    button.classList.toggle("is-running", running);
    button.classList.toggle("is-preparing", preparing);
    button.setAttribute("aria-busy", String(preparing));
    button.title = preparing ? description.textContent : "";
    stop.hidden = !running;
    progress.update(session.download);
    progress.hidden = !downloading && !(preparing && session.download.operation === "custom");
    viewDownload.hidden = !downloading;
    updateNotice.hidden = session.update.status !== "available";
  }

  button.addEventListener("click", () => {
    if (!session.settings.gamePath) {
      navigate("download");
      return;
    }

    if (!session.account) {
      navigate("settings");
      return;
    }

    runTask(button, async () => {
      const game = await request("launch");
      updateSession({ game });
    }).finally(refresh);
  });
  stop.addEventListener("click", () => {
    runTask(stop, async () => {
      const game = await request("stop");
      updateSession({ game });
    });
  });

  const news = element("div", { className: "news-list motion-list" });
  const newsTitle = element("h2", { id: "patch-notes-heading" }, "Patch notes");
  const notes = element("section", { className: "panel launch-news motion-item", "aria-labelledby": "patch-notes-heading" }, newsTitle, news);
  const page = element("section", { className: "page launch-page" }, homeHeading, hero, progress, updateNotice, notes);
  const refreshNews = () => loadContent(news, () => request("news"), renderNews);
  queueMicrotask(refreshNews);
  refresh();
  page.cleanup = onSessionChange(refresh);
  return page;
}

function renderNews(entries) {
  if (!entries?.length) {
    return emptyState("No patch notes yet", "Updates from the FMod team will appear here.");
  }

  return entries.map((entry) => {
    const published = new Date(entry.publishedAt);
    const date = Number.isNaN(published.getTime())
      ? null
      : element("time", { datetime: entry.publishedAt }, published.toLocaleDateString(undefined, { month: "short", day: "numeric", year: "numeric" }));
    const title = element("div", { className: "news-heading" }, element("h3", {}, entry.title), date);
    const body = patchNote(entry.body);
    return element("article", { className: "list-row news-card" }, title, body);
  });
}
