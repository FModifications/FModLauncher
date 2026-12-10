import { session, navigate } from "../api/session.js";
import { element, emptyState, replace } from "./dom.js";

export function signInState(title = "Sign in to continue", description = "Sign in to your FMod account to see this page.") {
  const signIn = element("button", { className: "button primary", onclick: () => navigate("settings") }, "Sign in");
  return emptyState(title, description, signIn);
}

export function loadingState(message = "Loading…") {
  const spinner = element("span", { className: "spinner", "aria-hidden": "true" });
  return element("div", { className: "loading-state", role: "status" }, spinner, message);
}

export async function loadContent(container, load, render, requiresAccount = false) {
  if (requiresAccount && !session.account) {
    replace(container, signInState());
    return;
  }

  replace(container, loadingState());

  try {
    const data = await load();

    if (container.isConnected) {
      const content = render(data);
      replace(container, content);
    }
  } catch (error) {
    if (!container.isConnected) {
      return;
    }

    const retry = element("button", { className: "button", onclick: () => loadContent(container, load, render, requiresAccount) }, "Try again");
    replace(container, emptyState("Couldn't load this page", error.message, retry));
  }
}
