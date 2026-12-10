const panelAnimation = "filter-panel-arrive";

function revealPanel(previous, selected) {
  const panelId = selected.getAttribute("aria-controls");
  const panel = panelId ? document.getElementById(panelId) : null;

  if (!panel) {
    return;
  }

  // The new panel moves as one surface, so its cards don't replay their entrance.
  for (const animation of panel.getAnimations({ subtree: true })) {
    if (animation.id === panelAnimation || (animation instanceof CSSAnimation && animation.animationName === "card-arrive")) {
      animation.cancel();
    }
  }

  const movesForward = (previous.compareDocumentPosition(selected) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
  const offset = movesForward ? 12 : -12;
  const easing = getComputedStyle(panel).getPropertyValue("--motion-ease").trim();
  panel.animate(
    [
      { opacity: 0.7, transform: `translateX(${offset}px)` },
      { opacity: 1, transform: "none" },
    ],
    { id: panelAnimation, duration: 200, easing },
  );
}

function slideHighlight(group, previous, selected) {
  const moving = group.querySelector(":scope > .filter-highlight");
  const start = (moving ?? previous).getBoundingClientRect();
  const bounds = group.getBoundingClientRect();
  const { offsetLeft: left, offsetTop: top, offsetWidth: width, offsetHeight: height } = selected;

  moving?.remove();

  if (!width || !height || !start.width || !start.height) {
    return;
  }

  const x = start.left - bounds.left - group.clientLeft - left;
  const y = start.top - bounds.top - group.clientTop - top;
  const startTransform = `translate(${x}px, ${y}px) scale(${start.width / width}, ${start.height / height})`;
  const highlight = document.createElement("span");
  highlight.className = "filter-highlight";
  highlight.setAttribute("aria-hidden", "true");
  highlight.style.left = `${left}px`;
  highlight.style.top = `${top}px`;
  highlight.style.width = `${width}px`;
  highlight.style.height = `${height}px`;
  highlight.style.setProperty("--filter-highlight-start", startTransform);
  highlight.addEventListener("animationend", () => highlight.remove(), { once: true });
  highlight.addEventListener("animationcancel", () => highlight.remove(), { once: true });
  group.append(highlight);
}

export function enableFilterHighlights(root) {
  const motionRoot = document.documentElement;
  const observer = new MutationObserver((changes) => {
    if (motionRoot.dataset.reducedMotion === "true") {
      if (changes.some(({ target }) => target === motionRoot)) {
        root.querySelectorAll(".filter-group > .filter-highlight").forEach((highlight) => highlight.remove());
        const transitions = root.getAnimations({ subtree: true }).filter((animation) => animation.id === panelAnimation);
        transitions.forEach((animation) => animation.cancel());
      }

      return;
    }

    const previousTabs = new Map();

    for (const { target, oldValue } of changes) {
      if (!(target instanceof HTMLButtonElement) || oldValue !== "true") {
        continue;
      }

      const group = target.parentElement;

      if (group?.classList.contains("filter-group") && !previousTabs.has(group)) {
        previousTabs.set(group, target);
      }
    }

    for (const [group, previous] of previousTabs) {
      const selected = group.querySelector(':scope > button[aria-pressed="true"]');

      if (group.isConnected && selected && selected !== previous) {
        slideHighlight(group, previous, selected);
        revealPanel(previous, selected);
      }
    }
  });

  observer.observe(root, { subtree: true, attributeFilter: ["aria-pressed"], attributeOldValue: true });
  observer.observe(motionRoot, { attributeFilter: ["data-reduced-motion"] });
}
