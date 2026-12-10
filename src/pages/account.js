import accountForm from "../ui/account-form.js";
import { element, heading } from "../ui/dom.js";

export default function accountPage() {
  const account = accountForm();
  const title = heading("Account settings");
  const page = element("section", { className: "page settings-page" }, title, account);
  page.cleanup = () => account.cleanup();
  return page;
}
