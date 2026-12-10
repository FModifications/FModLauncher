import { element } from "./dom.js";

export function downloadActive(status) {
  return status.state === "downloading" || status.state === "verifying";
}

export default function downloadProgress() {
  const primary = progressRow();
  const verification = progressRow();
  const view = element("section", { className: "panel download-progress motion-item", hidden: true }, primary, verification);

  view.update = (status) => {
    const overlapping = status.state === "downloading" && status.verification?.phase === "verifying";
    const verifying = Boolean(status.verification) && !overlapping;
    const checking = status.verification?.phase === "checking";
    const progress = verifying ? status.verification : status;
    const verificationLabel = checking ? "Build check progress" : "File verification progress";
    const suffix = checking ? "checked" : "verified";
    const bytesPerSecond = Math.max(0, Number(status.speedBytesPerSecond) || 0);
    const rate = bytesPerSecond > 0 && status.state === "downloading" ? `${formatBytes(bytesPerSecond)}/s` : "";
    const primaryOptions = {
      message: status.message || "Checking game files…",
      label: verifying ? verificationLabel : "Game files progress",
      suffix: verifying ? suffix : "",
      fractional: verifying,
      active: downloadActive(status),
      rate,
    };
    view.hidden = status.state === "idle";
    view.dataset.state = status.state;
    primary.update(progress, primaryOptions);
    verification.hidden = !overlapping;

    if (overlapping) {
      const verificationOptions = {
        message: status.verification.message || "Verifying completed files…",
        label: "File verification progress",
        suffix: "verified",
        fractional: true,
        active: true,
        rate: "",
      };
      verification.update(status.verification, verificationOptions);
    }
  };

  return view;
}

function progressRow() {
  const message = element("p", { className: "download-progress-message", role: "status" });
  const percentage = element("span", { className: "download-percentage" });
  const heading = element("div", { className: "download-progress-heading" }, message, percentage);
  const meter = element("progress", { className: "meter", max: 100, "aria-label": "Game files progress" });
  const amount = element("span");
  const speed = element("span");
  const details = element("div", { className: "download-progress-details" }, amount, speed);
  const view = element("div", { className: "download-progress-group" }, heading, meter, details);

  view.update = (progress, options) => {
    const total = Math.max(0, Number(progress.totalBytes) || 0);
    const completed = Math.min(total, Math.max(0, Number(progress.completedBytes) || 0));
    const measurable = total > 0 || options.fractional;
    const percent = total > 0 ? (completed / total) * 100 : 100;
    const percentageLabel = options.fractional ? (Math.floor(percent * 10) / 10).toFixed(1) : Math.floor(percent);
    const amountLabel = `${formatBytes(completed)} / ${formatBytes(total)}`;
    message.textContent = options.message;
    percentage.textContent = measurable ? `${percentageLabel}%` : "";
    amount.textContent = options.suffix ? `${amountLabel} ${options.suffix}` : amountLabel;
    amount.hidden = !measurable;
    speed.textContent = options.rate;
    meter.setAttribute("aria-label", options.label);

    if (measurable) {
      meter.value = percent;
    } else {
      meter.removeAttribute("value");
    }

    meter.hidden = !options.active && !measurable;
    details.hidden = !measurable && !options.rate;
  };

  return view;
}

function formatBytes(value) {
  if (value >= 1024 ** 3) {
    return `${(value / 1024 ** 3).toFixed(2)} GiB`;
  }

  if (value >= 1024 ** 2) {
    return `${(value / 1024 ** 2).toFixed(1)} MiB`;
  }

  if (value >= 1024) {
    return `${(value / 1024).toFixed(1)} KiB`;
  }

  return `${Math.round(value)} B`;
}
