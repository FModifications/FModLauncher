import { artworkUrl, request } from "../api/launcher.js";
import { dateLabel, element, emptyState, heading, replace, runTask } from "../ui/dom.js";
import { icon } from "../ui/icons.js";
import { loadContent } from "../ui/page-loader.js";

const pollMilliseconds = 4000;
const pollingLimitMilliseconds = 35 * 60 * 1000;

function capitalize(text) {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

function perks(description) {
  const [first, ...rest] = String(description || "").split(". ");
  const [leading, last] = first.split(", and ");
  const items = [...leading.split(", "), last]
    .filter(Boolean)
    .map((item) => item.replace(/\.$/, "").trim())
    .map(capitalize);
  return { items, finePrint: rest.join(". ") };
}

function offerArt(offer) {
  if (!offer.image) {
    return null;
  }

  const image = element("img", { src: artworkUrl(offer.image), alt: "", loading: "lazy", decoding: "async" });
  const art = element("div", { className: "store-art", "aria-hidden": "true" }, image);
  image.addEventListener("error", () => art.remove(), { once: true });
  return art;
}

function buyButton(offer, buy) {
  const label = offer.subscription ? "Subscribe" : "Buy now";
  const button = element("button", { className: "button primary store-buy", type: "button", disabled: !offer.available }, label);
  button.addEventListener("click", () => runTask(button, () => buy(offer)));
  return button;
}

function offerCard(offer, buy) {
  const periodStart = offer.subscription ? offer.price.indexOf(" / ") : -1;
  const amount = periodStart < 0 ? offer.price : offer.price.slice(0, periodStart);
  let period = periodStart < 0 ? "" : offer.price.slice(periodStart);

  if (!offer.subscription) {
    period = " · One-time purchase";
  }

  const price = element("p", { className: "store-price" }, amount, element("span", { className: "store-price-period" }, period));
  const title = element("header", {}, element("h3", {}, offer.title), price);
  const actions = element("div", { className: "store-offer-actions" });
  let details = element("p", {}, offer.description);

  if (offer.subscription) {
    const { items, finePrint } = perks(offer.description);
    const rows = items.map((perk) => element("li", {}, icon("check"), perk));
    details = element("ul", { className: "store-perks" }, rows);

    if (finePrint) {
      actions.append(element("p", { className: "store-fine" }, finePrint));
    }
  }

  if (offer.note) {
    actions.append(element("p", { className: "store-note" }, offer.note));
  }

  actions.append(buyButton(offer, buy));
  const body = element("div", { className: "store-card-body" }, title, details, actions);
  return element("article", { className: "panel store-card motion-hover" }, offerArt(offer), body);
}

function currentPlan(plan) {
  if (!plan) {
    return null;
  }

  const date = dateLabel(plan.periodEnd);
  const status = plan.renews ? `Renews on ${date}.` : `Ends on ${date} and won't renew.`;
  const manage = element("button", { className: "button", type: "button" }, icon("external"), "Manage subscription");
  manage.addEventListener("click", () => runTask(manage, () => request("external", { target: "store" })));
  const copy = element("div", {}, element("h2", {}, `Your plan · ${plan.title || "FMod plan"}`), element("p", {}, status));
  return element("section", { className: "panel store-plan motion-item", "aria-label": "Your plan" }, copy, manage);
}

function offerSection(title, detail, offers, buy) {
  const label = element("div", { className: "section-heading" }, element("h2", {}, title), detail ? element("span", {}, detail) : null);
  const cards = element(
    "div",
    { className: "store-offers motion-list" },
    offers.map((offer) => offerCard(offer, buy)),
  );
  return element("section", {}, label, cards);
}

function storeContent(store, buy) {
  const offers = Array.isArray(store.offers) ? store.offers : [];
  const plans = offers.filter((offer) => offer.subscription);
  const bundles = offers.filter((offer) => !offer.subscription);
  const sections = element("div", { className: "store-catalog" }, currentPlan(store.plan));

  if (plans.length) {
    sections.append(offerSection("Monthly plans", "Cancel anytime", plans, buy));
  }

  if (bundles.length) {
    sections.append(offerSection("Bundles", "", bundles, buy));
  }

  if (!offers.length) {
    sections.append(emptyState("The store is empty right now", "Check back soon."));
  }

  return sections;
}

export default function storePage() {
  const content = element("div", { className: "page-content" });
  const status = element("div", { className: "store-checkout", hidden: true, role: "status", "aria-live": "polite" });
  const title = heading("Store", "Pay securely with Stripe. Purchases are added the next time you start FMod on PC.");
  const page = element("section", { className: "page store-page" }, title, status, content);
  let checkout = null;
  let openingCheckout = null;
  let timer = 0;

  const reload = () =>
    loadContent(
      content,
      () => request("store"),
      (store) => storeContent(store, buy),
      true,
    );

  function clearCheckout() {
    window.clearTimeout(timer);
    timer = 0;
    checkout = null;
  }

  function dismissCheckout() {
    clearCheckout();
    status.hidden = true;
    replace(status);
  }

  function showStatus(tone, headline, message, actions = []) {
    status.hidden = false;
    status.className = `store-checkout motion-item is-${tone}`;
    const copy = element("div", { className: "store-checkout-copy" }, element("strong", {}, headline), element("p", {}, message));
    const statusIcon = icon(tone === "done" ? "check" : "store");

    statusIcon.classList.toggle("motion-pulse", tone === "waiting");
    replace(status, statusIcon, copy, element("div", { className: "store-checkout-actions" }, actions));
  }

  function dismissButton(label = "Dismiss") {
    const button = element("button", { className: "button", type: "button" }, label);
    button.addEventListener("click", dismissCheckout);
    return button;
  }

  function showWaiting(current, processing = false) {
    const reopen = element("button", { className: "button", type: "button" }, icon("external"), "Open checkout again");
    const session = current.session;
    reopen.addEventListener("click", () => runTask(reopen, () => request("openCheckout", { session })));

    if (processing) {
      showStatus("waiting", "Payment processing…", "Stripe is confirming your payment. This usually takes a few seconds.", [dismissButton("Stop waiting")]);
      return;
    }

    const message = "Stripe Checkout opened in your browser. Pay there and this page updates by itself. To cancel, just close the browser tab.";
    showStatus("waiting", `Finish buying ${current.title} in your browser`, message, [reopen, dismissButton("Stop waiting")]);
  }

  function schedulePoll(current) {
    timer = window.setTimeout(() => poll(current), pollMilliseconds);
  }

  async function poll(current) {
    if (checkout !== current || !page.isConnected) {
      return;
    }

    timer = 0;
    let lastStatus;

    try {
      const result = await request("checkout", { session: current.session });

      if (checkout !== current) {
        return;
      }

      if (result.status === "succeeded") {
        const message = `${current.title} is added to your account the next time you start FMod on PC. If the game is open, close it and launch again.`;
        showStatus("done", "Payment complete. Thank you!", message, [dismissButton()]);
        clearCheckout();
        reload();
        return;
      }

      if (result.status === "expired") {
        showStatus("closed", "Checkout closed", "The checkout was closed without a payment. Choose an offer to try again.", [dismissButton()]);
        clearCheckout();
        return;
      }

      lastStatus = result.status;
      showWaiting(current, lastStatus === "processing");
    } catch {
      if (checkout !== current) {
        return;
      }
    }

    if (Date.now() - current.started < pollingLimitMilliseconds) {
      schedulePoll(current);
      return;
    }

    const retry = element("button", { className: "button", type: "button" }, "Check payment");
    retry.addEventListener("click", () => runTask(retry, () => poll(current)));
    let headline = "Payment could not be verified";
    if (lastStatus === "processing") {
      headline = "Payment processing…";
    } else if (lastStatus === "open") {
      headline = "Checkout is still open";
    }

    const message = "Check this payment again or contact support before starting another checkout.";
    showStatus("closed", headline, message, [retry, dismissButton()]);
  }

  async function buy(offer) {
    const current = { title: offer.title };
    openingCheckout = current;

    try {
      const result = await request("startCheckout", { offer: offer.id });

      if (openingCheckout !== current) {
        return;
      }

      current.session = result.session;
      current.started = Date.now();
      await request("openCheckout", { session: current.session });
    } catch (error) {
      if (openingCheckout === current) {
        openingCheckout = null;
        throw error;
      }

      return;
    }

    if (openingCheckout === current) {
      openingCheckout = null;
      clearCheckout();
      checkout = current;
      showWaiting(current);
      schedulePoll(current);
    }
  }

  page.cleanup = () => {
    openingCheckout = null;
    clearCheckout();
  };
  queueMicrotask(reload);
  return page;
}
