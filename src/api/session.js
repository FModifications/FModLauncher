const changes = new EventTarget();

export const defaultSettings = Object.freeze({ gamePath: "", minimizeOnLaunch: false, reducedMotion: null });
export const defaultDownload = Object.freeze({
  state: "idle",
  operation: "install",
  message: "",
  completedBytes: 0,
  totalBytes: 0,
  downloadedBytes: 0,
  speedBytesPerSecond: 0,
});

export const session = {
  version: "",
  platform: "",
  backendOnline: false,
  account: null,
  settings: { ...defaultSettings },
  update: { status: "checking" },
  game: { state: "idle", pid: null, message: "Ready to play" },
  download: { ...defaultDownload },
};

export function updateSession(values) {
  Object.assign(session, values);
  changes.dispatchEvent(new Event("change"));
}

export function onSessionChange(handler) {
  changes.addEventListener("change", handler);
  return () => changes.removeEventListener("change", handler);
}

export function navigate(page) {
  window.dispatchEvent(new CustomEvent("navigate", { detail: page }));
}
