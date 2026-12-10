import accountForm from "../ui/account-form.js";
import { element } from "../ui/dom.js";

export default function login() {
  const mark = element("img", { className: "login-mark", src: "./assets/mark.svg", alt: "" });
  const title = element("h1", {}, "FMod Launcher");
  const description = element("p", {}, "Sign in to access your game, friends, and quests.");
  const brand = element("div", { className: "login-brand motion-item" }, mark, title, description);
  const account = accountForm();
  const page = element("section", { className: "login-page", "aria-label": "Sign in to FMod" }, brand, account);
  page.cleanup = account.cleanup;
  return page;
}
