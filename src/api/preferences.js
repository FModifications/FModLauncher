import { request } from "./launcher.js";
import { session, updateSession } from "./session.js";

export const systemMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

let pending = Promise.resolve();

export function prefersReducedMotion(settings = session.settings) {
  return settings.reducedMotion ?? systemMotion.matches;
}

function updatePreferences(load) {
  async function update() {
    const settings = await load();
    updateSession({ settings });
    return settings;
  }

  pending = pending.then(update, update);
  return pending;
}

export function savePreferences(changes) {
  return updatePreferences(() => request("saveSettings", { changes }));
}

export function refreshPreferences() {
  return updatePreferences(() => request("settings"));
}
