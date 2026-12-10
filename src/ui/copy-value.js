import { element, notify } from "./dom.js";

export default function copyValue(value, label) {
  const description = `Copy ${label}`;
  const shortValue = value.length > 18 ? `${value.slice(0, 8)}…${value.slice(-6)}` : value;
  const button = element("button", { className: "copy-value", type: "button", title: `${description}: ${value}`, "aria-label": description }, value);
  const context = document.createElement("canvas").getContext("2d");
  let disposed = false;
  function measure() {
    const parent = button.parentElement;

    if (disposed || !parent || !context) {
      return;
    }

    context.font = getComputedStyle(button).font;
    button.textContent = context.measureText(value).width > parent.clientWidth ? shortValue : value;
  }

  const observer = new ResizeObserver(measure);
  queueMicrotask(() => {
    if (!disposed && button.parentElement) {
      observer.observe(button.parentElement);
      measure();
    }
  });
  void document.fonts.ready.then(measure);
  button.cleanup = () => {
    disposed = true;
    observer.disconnect();
  };
  button.addEventListener("click", async () => {
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(value);
      } else {
        const input = element("textarea", { className: "clipboard-input", readonly: true }, value);
        document.body.append(input);
        input.select();
        let copied;

        try {
          copied = document.execCommand("copy");
        } finally {
          input.remove();
          button.focus();
        }

        if (!copied) {
          throw new Error("Clipboard unavailable");
        }
      }

      notify(`${label} copied.`, "success");
    } catch {
      notify("Could not copy. Select and copy the ID manually.");
    }
  });
  return button;
}
