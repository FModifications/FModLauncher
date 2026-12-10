import { request } from "../api/launcher.js";
import { onSessionChange, session, updateSession } from "../api/session.js";
import { element, notify, replace, runTask } from "./dom.js";
import copyValue from "./copy-value.js";
import { icon } from "./icons.js";
import { accountDetails } from "./avatar.js";

export default function accountForm() {
  const panel = element("section");
  let disposed = false;
  let signingIn = false;
  let currentAccount = session.account;
  const unsubscribe = onSessionChange(() => {
    if (currentAccount !== session.account && !disposed) {
      currentAccount = session.account;
      render();
    }
  });

  function signedIn(account) {
    signingIn = false;
    updateSession({ account, backendOnline: true });

    if (!disposed) {
      notify(`Signed in as ${account}.`, "success");
    }
  }

  async function loadDetails(container, account) {
    replace(container, element("p", { className: "muted", role: "status" }, "Loading account details…"));

    try {
      const details = await accountDetails(account);

      if (disposed || session.account !== account || !panel.contains(container)) {
        return;
      }

      const fields = [
        ["Player name", account, false],
        ["Sign-in email", details.email, false],
        ["Account ID", details.accountId, true],
        ["Discord ID", details.discordId, true],
      ];
      const rows = fields.map(([label, value, copyable]) => {
        const content = copyable && value ? copyValue(value, label) : value || "Not available";
        return element("div", {}, element("dt", {}, label), element("dd", {}, content));
      });
      const list = element("dl", { className: "panel account-details motion-item" }, rows);
      const hint = element("p", { className: "account-sign-in-note" }, "Sign in with Discord or your email and password. Both connect to this account.");
      replace(container, list, hint);
    } catch (error) {
      if (disposed || session.account !== account || !panel.contains(container)) {
        return;
      }

      const message = element("p", { className: "muted", role: "alert" }, error.message);
      const retry = element("button", { className: "button", onclick: () => loadDetails(container, account) }, "Try again");
      replace(container, message, retry);
    }
  }

  function render() {
    panel.querySelectorAll(".copy-value").forEach((button) => button.cleanup());

    if (session.account) {
      panel.className = "account-overview";
      const signOut = element("button", { className: "button" }, icon("logout"), "Sign out");
      signOut.addEventListener("click", () => {
        runTask(signOut, async () => {
          await request("logout");
          updateSession({ account: null });
        });
      });
      const details = element("div", { className: "account-detail-content" });
      replace(panel, details, signOut);
      void loadDetails(details, session.account);
      return;
    }

    panel.className = "panel account-panel motion-item";
    const signIn = element("button", { className: "button primary", type: "button" }, "Sign in", icon("external"));
    const createAccount = element("button", { className: "text-button", type: "button" }, "Create an account", icon("external"));
    const cancel = element("button", { className: "text-button", type: "button", hidden: true }, "Cancel sign in");
    const retry = element("button", { className: "text-button", type: "button", hidden: true }, "Try again");
    const hint = element(
      "p",
      { className: "field-hint browser-login-status", role: "status", "aria-live": "polite" },
      "Your browser opens to the FMod website.",
    );
    let lastIntent = "login";

    async function startLogin(intent) {
      if (signingIn || disposed) {
        return;
      }

      lastIntent = intent;
      signingIn = true;
      signIn.disabled = true;
      createAccount.disabled = true;
      cancel.disabled = false;
      cancel.hidden = false;
      retry.hidden = true;
      hint.classList.remove("error-text");
      hint.textContent = "Finish signing in or creating your account in your browser. This window will continue automatically.";
      signIn.setAttribute("aria-busy", "true");

      try {
        const result = await request("loginBrowser", { intent });

        if (!disposed) {
          signedIn(result.account);
        }
      } catch (error) {
        if (!disposed) {
          hint.textContent = error.message;
          hint.classList.toggle("error-text", error.message !== "Sign-in cancelled.");
          retry.hidden = false;
        }
      } finally {
        signingIn = false;
        signIn.disabled = false;
        createAccount.disabled = false;
        cancel.hidden = true;
        signIn.removeAttribute("aria-busy");
      }
    }

    signIn.addEventListener("click", () => startLogin("login"));
    createAccount.addEventListener("click", () => startLogin("register"));
    retry.addEventListener("click", () => startLogin(lastIntent));
    cancel.addEventListener("click", async () => {
      cancel.disabled = true;
      hint.textContent = "Cancelling sign in…";

      try {
        await request("cancelLogin");
      } catch (error) {
        hint.textContent = error.message;
        cancel.disabled = false;
      }
    });

    const actions = element("div", { className: "form-actions" }, cancel, retry);
    const signup = element("div", { className: "account-signup" }, element("p", {}, "New to FMod?"), createAccount);
    const description = element("p", { className: "muted" }, "Use your FMod account to access the launcher. Sign in with email or Discord on the website.");
    replace(panel, element("h3", {}, "Welcome to FMod"), description, signIn, hint, actions, signup);
  }

  panel.cleanup = () => {
    disposed = true;
    panel.querySelectorAll(".copy-value").forEach((button) => button.cleanup());
    unsubscribe();

    if (signingIn) {
      request("cancelLogin").catch(() => {});
    }
  };
  render();
  return panel;
}
