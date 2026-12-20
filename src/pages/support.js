import { artworkUrl, request } from "../api/launcher.js";
import { session } from "../api/session.js";
import { loadContent } from "../ui/page-loader.js";
import { element, emptyState, heading, runTask } from "../ui/dom.js";
import { icon } from "../ui/icons.js";
import { integrityCauses } from "./support-integrity.js";
import { supportTopics } from "./support-topics.js";

function opens(button, target) {
  button.addEventListener("click", () => runTask(button, () => request("external", { target })));
  return button;
}

function videoCard(video) {
  const thumbnailUrl = `https://i.ytimg.com/vi/${video.id}/mqdefault.jpg`;
  const thumbnail = element("img", { src: artworkUrl(thumbnailUrl), alt: "", loading: "lazy", decoding: "async" });
  const art = element("span", { className: "support-video-art" }, thumbnail, element("span", { className: "support-video-play" }, icon("play")));
  const copy = element("span", { className: "support-video-copy" }, element("strong", {}, video.title), element("small", {}, `${video.channel} · YouTube`));
  const button = element("button", { className: "support-video motion-hover", type: "button", title: `Watch "${video.title}" on YouTube` }, art, copy);
  return opens(button, `video:${video.id}`);
}

function topicSection(section) {
  const list = element(
    section.ordered ? "ol" : "ul",
    {},
    section.items.map((item) => element("li", {}, item)),
  );
  const commands = section.commands && element("pre", { className: "support-command" }, section.commands.join("\n"));
  return element("section", { className: "support-section" }, element("h3", {}, section.title), list, commands);
}

function actionButton(action, index) {
  const button = element("button", { className: index === 0 ? "button primary" : "button", type: "button" }, icon("external"), action.label);
  return opens(button, action.target);
}

function integrityResult(diagnosis, openGuide) {
  const cause = integrityCauses[diagnosis.cause];
  const body = element(
    "div",
    { className: "support-topic-body support-check-result" },
    element("h3", { className: `support-check-title is-${diagnosis.cause}` }, cause.title),
    element("p", { className: "support-intro" }, cause.intro),
    cause.sections.map(topicSection),
  );

  if (cause.note) {
    body.append(element("p", { className: "support-note" }, cause.note));
  }

  const actions = cause.actions.map(actionButton);

  if (cause.guide) {
    actions.push(element("button", { className: "text-button", type: "button", onclick: () => openGuide(cause.guide) }, "Read the full guide", icon("arrow")));
  }

  if (actions.length) {
    body.append(element("div", { className: "support-actions" }, actions));
  }

  return body;
}

function integrityCheck(openGuide) {
  const result = element("div");
  const run = () =>
    loadContent(
      result,
      () => request("memoryIntegrity"),
      (diagnosis) => integrityResult(diagnosis, openGuide),
    );
  const again = element("button", { className: "button", type: "button", onclick: run }, "Check again");
  const title = element("div", { className: "support-check-heading" }, element("h2", {}, "Memory Integrity check"), again);
  queueMicrotask(run);
  return element("section", { className: "panel support-check" }, title, result);
}

function topicCard(topic) {
  const titles = element("span", { className: "support-topic-title" }, element("strong", {}, topic.title), element("small", {}, topic.summary));
  const panelId = `support-${topic.id}-panel`;
  const trigger = element(
    "button",
    { className: "support-topic-toggle motion-nav", type: "button", "aria-expanded": "false", "aria-controls": panelId },
    titles,
    element("span", { className: "support-chevron", "aria-hidden": "true" }),
  );
  const body = element("div", { className: "support-topic-body" }, element("p", { className: "support-intro" }, topic.intro), topic.sections.map(topicSection));

  if (topic.note) {
    body.append(element("p", { className: "support-note" }, topic.note));
  }

  if (topic.actions.length) {
    body.append(element("div", { className: "support-actions" }, topic.actions.map(actionButton)));
  }

  if (topic.videos.length) {
    body.append(
      element("h3", { className: "support-videos-title" }, "Video guides"),
      element("div", { className: "support-videos" }, topic.videos.map(videoCard)),
    );
  }

  const searchText = `${topic.title} ${topic.summary} ${topic.keywords} ${topic.intro}`.toLowerCase();
  const inner = element("div", { className: "motion-disclosure-content" }, body);
  const panel = element("div", { className: "motion-disclosure-panel", id: panelId, inert: true }, inner);

  trigger.addEventListener("click", () => {
    const expanded = trigger.getAttribute("aria-expanded") !== "true";
    trigger.setAttribute("aria-expanded", String(expanded));
    panel.dataset.expanded = String(expanded);
    panel.toggleAttribute("inert", !expanded);
  });

  return element("div", { className: "support-topic", id: `support-${topic.id}`, "data-search": searchText }, trigger, panel);
}

export default function supportPage() {
  const discord = opens(element("button", { className: "text-button", type: "button" }, "Ask on Discord", icon("external")), "discord");
  const contact = element("p", { className: "support-contact" }, "Still need help? ", discord);
  const title = heading("Support");
  const search = element("input", {
    className: "field support-search",
    type: "search",
    placeholder: "Try an error message or a setting",
  });
  const searchLabel = element("label", { className: "panel support-search-label" }, "Search the guides", search);
  const topics = supportTopics.map(topicCard);
  const clear = element("button", { className: "button", type: "button" }, "Show all guides");
  const empty = emptyState("No guides match your search", "Try another search or show all guides.", clear);
  empty.hidden = true;
  const guides = element("div", { className: "panel support-topics motion-list" }, topics);

  function filterGuides() {
    const words = search.value.toLowerCase().split(/\s+/).filter(Boolean);
    let shown = 0;

    for (const topic of topics) {
      const matches = words.every((word) => topic.dataset.search.includes(word));
      topic.hidden = !matches;
      shown += matches ? 1 : 0;
    }

    empty.hidden = shown > 0;
    guides.hidden = shown === 0;
  }

  function openGuide(id) {
    search.value = "";
    filterGuides();
    const topic = topics.find((card) => card.id === `support-${id}`);
    const trigger = topic.querySelector(".support-topic-toggle");

    if (trigger.getAttribute("aria-expanded") !== "true") {
      trigger.click();
    }

    topic.scrollIntoView({ block: "start" });
  }

  search.addEventListener("input", filterGuides);
  clear.addEventListener("click", () => {
    search.value = "";
    filterGuides();
    search.focus();
  });

  const check = session.platform === "windows" ? integrityCheck(openGuide) : null;
  const content = element("div", { className: "support-content" }, check, searchLabel, guides, empty, contact);
  return element("section", { className: "page support-page" }, title, content);
}
