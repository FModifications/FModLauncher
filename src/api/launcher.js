import { defaultSettings, session, updateSession } from "./session.js";

export const isDesktop = Boolean(window.__TAURI__);

const commands = {
  startup: "startup",
  status: "get_status",
  settings: "get_settings",
  saveSettings: "save_settings",
  loginBrowser: "login_browser",
  cancelLogin: "cancel_login",
  logout: "logout",
  account: "get_account",
  shop: "get_shop",
  store: "get_store",
  startCheckout: "start_checkout",
  checkout: "get_checkout",
  openCheckout: "open_checkout",
  quests: "get_quests",
  leaderboard: "get_leaderboard",
  arenaLeaderboard: "get_arena_leaderboard",
  friends: "get_friends",
  friend: "update_friend",
  presence: "send_presence",
  news: "get_news",
  servers: "get_servers",
  updates: "check_updates",
  installUpdate: "install_update",
  finishStartup: "finish_startup",
  window: "window_action",
  external: "open_external",
  chooseFolder: "choose_game_folder",
  validate: "validate_installation",
  verify: "verify_installation",
  install: "start_download",
  pauseDownload: "pause_download",
  downloadStatus: "download_status",
  launch: "launch_game",
  stop: "stop_game",
  game: "game_status",
  memoryIntegrity: "memory_integrity",
};

export function artworkUrl(source) {
  if (!isDesktop || !source) {
    return undefined;
  }

  const endpoint = window.__TAURI__.core.convertFileSrc("image", "artwork");
  return `${endpoint}?${new URLSearchParams({ url: source })}`;
}

export async function request(action, payload = {}) {
  if (!isDesktop) {
    throw new Error("Open the desktop launcher to use this feature.");
  }

  try {
    return await window.__TAURI__.core.invoke(commands[action], payload);
  } catch (error) {
    throw new Error(typeof error === "string" ? error : error?.message || "Something went wrong. Please try again.");
  }
}

export async function listen(event, handler) {
  if (!isDesktop) {
    return () => {};
  }

  return window.__TAURI__.event.listen(event, (message) => handler(message.payload));
}

export async function startup() {
  if (isDesktop) {
    return request("startup");
  }

  return {
    version: "Preview",
    platform: "browser",
    backendOnline: false,
    account: null,
    settings: { ...defaultSettings },
    update: { status: "unavailable", message: "Update checks run in the desktop launcher." },
  };
}

let pendingUpdateCheck;

export function checkLauncherUpdate() {
  if (!pendingUpdateCheck) {
    pendingUpdateCheck = request("updates")
      .catch((error) => ({ status: "error", message: error.message }))
      .then((update) => {
        updateSession({ update });
        return update;
      })
      .finally(() => {
        pendingUpdateCheck = undefined;
      });

    if (session.update.status !== "deferred") {
      updateSession({ update: { status: "checking" } });
    }
  }

  return pendingUpdateCheck;
}
