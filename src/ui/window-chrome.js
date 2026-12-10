import { request } from "../api/launcher.js";
import { element, notify } from "./dom.js";
import { icon } from "./icons.js";

export default function windowChrome(status) {
  const controls = element("div", { className: "window-controls" });

  for (const action of ["minimize", "close"]) {
    const label = `${action[0].toUpperCase()}${action.slice(1)} window`;
    const click = () => request("window", { action }).catch((error) => notify(error.message));
    controls.append(element("button", { className: `window-button ${action}`, "aria-label": label, onclick: click }, icon(action)));
  }

  const title = element("span", { className: "window-title", "data-tauri-drag-region": true }, "FMod Launcher", status);
  const drag = (event) => {
    if (event.button === 0 && !event.target.closest("button")) {
      request("window", { action: "drag" }).catch(() => {});
    }
  };
  const maximize = (event) => {
    if (!event.target.closest("button")) {
      request("window", { action: "maximize" }).catch(() => {});
    }
  };
  return element("header", { className: "titlebar", onmousedown: drag, ondblclick: maximize }, title, controls);
}
