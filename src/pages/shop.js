import { artworkUrl, request } from "../api/launcher.js";
import { element, emptyState, heading, numberLabel } from "../ui/dom.js";
import { icon } from "../ui/icons.js";
import { loadContent } from "../ui/page-loader.js";

function itemCard(item) {
  const rarity = String(item.rarity || "unknown").toLowerCase();
  const fallback = icon("shop");
  const image = item.imageUrl ? element("img", { src: artworkUrl(item.imageUrl), alt: "", loading: "lazy", decoding: "async" }) : fallback;

  if (item.imageUrl) {
    image.addEventListener("error", () => image.replaceWith(fallback), { once: true });
  }

  const art = element("div", { className: "shop-item-art", "aria-hidden": "true" }, image);
  const details = element("div", { className: "shop-item-details" }, element("h3", {}, item.name));

  if (item.rarity) {
    details.append(element("span", { className: "shop-rarity" }, item.rarity));
  }

  if (item.owned) {
    details.append(element("span", { className: "shop-item-owned" }, icon("check"), "Owned"));
  } else {
    details.append(element("span", { className: "shop-item-price" }, `${numberLabel(item.price)} V-Bucks`));
  }

  return element("article", { className: "panel shop-item motion-hover", "data-rarity": rarity }, art, details);
}

function shopSection(title, items) {
  const sectionHeading = element("div", { className: "section-heading" }, element("h2", {}, title));

  const className = title === "Featured" ? "shop-featured" : "shop-daily";

  if (!items.length) {
    return element("section", { className }, sectionHeading, emptyState("Nothing here today", "Check back after the next shop rotation."));
  }

  const cards = element("div", { className: "shop-grid motion-list" }, items.map(itemCard));
  return element("section", { className }, sectionHeading, cards);
}

function updateReset(label) {
  const deadline = Number(label.dataset.expires);
  const remaining = Math.max(0, Math.ceil((deadline - Date.now()) / 1000));
  const hours = Math.floor(remaining / 3600);
  const minutes = Math.floor((remaining % 3600) / 60);
  const seconds = remaining % 60;
  label.textContent = remaining > 0 ? `Shop refreshes in ${hours}h ${minutes}m ${seconds}s.` : "Shop refreshes soon.";
}

function shopContent(shop, description) {
  const sections = element("div", { className: "shop-sections" });
  const expires = new Date(shop.expires);

  description.hidden = Number.isNaN(expires.getTime());

  if (!description.hidden) {
    description.dataset.expires = String(expires.getTime());
    updateReset(description);
  }

  sections.append(shopSection("Featured", shop.featured), shopSection("Daily", shop.daily));
  return sections;
}

export default function shopPage() {
  const content = element("div", { className: "page-content" });
  const title = heading("Item Shop");
  const description = element("p", { className: "page-description", hidden: true });
  title.querySelector(".page-heading-copy").append(description);
  let nextRefresh = Infinity;
  const render = (shop) => {
    const expires = Date.parse(shop.expires);
    nextRefresh = Number.isFinite(expires) ? Math.max(Date.now() + 5000, expires) : Infinity;
    return shopContent(shop, description);
  };
  const reload = () => loadContent(content, () => request("shop"), render, true);
  const page = element("section", { className: "page shop-page" }, title, content);
  const timer = window.setInterval(() => {
    if (!description.hidden) {
      updateReset(description);
    }

    if (!document.hidden && Date.now() >= nextRefresh) {
      nextRefresh = Infinity;
      void reload();
    }
  }, 1000);
  page.cleanup = () => window.clearInterval(timer);
  queueMicrotask(reload);
  return page;
}
