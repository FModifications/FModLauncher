export function element(tag, attributes = {}, ...children) {
  const node = document.createElement(tag);

  for (const [key, value] of Object.entries(attributes)) {
    if (value === undefined || value === null || value === false) {
      continue;
    }

    if (key.startsWith("on")) {
      node.addEventListener(key.slice(2).toLowerCase(), value);
    } else if (key === "className") {
      node.className = value;
    } else if (key === "checked" || key === "disabled" || key === "hidden" || key === "value") {
      node[key] = value;
    } else {
      node.setAttribute(key, value === true ? "" : value);
    }
  }

  node.append(...children.flat().filter((child) => child !== null && child !== undefined));
  return node;
}

export function replace(node, ...children) {
  node.replaceChildren(...children.flat().filter((child) => child !== null && child !== undefined));
}

export function heading(title, description, action) {
  const text = element("div", { className: "page-heading-copy" }, element("h1", {}, title));

  if (description) {
    text.append(element("p", { className: "page-description" }, description));
  }

  const main = element("div", { className: "page-heading-main" }, text);
  return element("header", { className: "page-heading" }, main, action);
}

export function emptyState(title, description, action) {
  return element("div", { className: "empty-state motion-item" }, element("h3", {}, title), element("p", {}, description), action);
}

export function notify(message, tone = "error") {
  const container = document.getElementById("notifications");

  if (!container) {
    return;
  }

  const close = element("button", { className: "toast-close", "aria-label": "Dismiss notification", onclick: () => toast.remove() }, "×");
  const toast = element("div", { className: `toast motion-item ${tone}` }, element("span", {}, message), close);
  container.replaceChildren(toast);
  window.setTimeout(() => toast.remove(), 8000);
}

export async function runTask(control, operation) {
  control.disabled = true;
  control.setAttribute("aria-busy", "true");

  try {
    await operation();
  } catch (error) {
    notify(error.message);
  } finally {
    control.disabled = false;
    control.removeAttribute("aria-busy");
  }
}

export function dateLabel(value) {
  const date = new Date(value);

  if (Number.isNaN(date.getTime())) {
    return "";
  }

  return date.toLocaleDateString("en-US", { month: "numeric", day: "numeric", year: "numeric" });
}

export function numberLabel(value) {
  return Number(value || 0).toLocaleString();
}
