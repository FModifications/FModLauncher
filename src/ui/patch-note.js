import { element } from "./dom.js";

export default function patchNote(body) {
  const content = element("div", { className: "news-body" });
  let list;

  for (const value of String(body || "").split("\n")) {
    const line = value.trim();

    if (!line) {
      list = undefined;
      continue;
    }

    if (/^[-*•]\s/.test(line)) {
      if (!list) {
        list = element("ul");
        content.append(list);
      }

      list.append(element("li", {}, line.slice(2)));
      continue;
    }

    list = undefined;
    const isHeading = /^#{1,3}\s/.test(line) || /^[A-Z][A-Z\s]{2,40}$/.test(line);
    const tag = isHeading ? "h4" : "p";
    const text = line.replace(/^#{1,3}\s/, "");
    content.append(element(tag, {}, text));
  }

  return content;
}
