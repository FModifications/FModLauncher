import { element, emptyState } from "../ui/dom.js";

function divisionBadge(division) {
  return element("img", { className: "division-badge", src: `./assets/arena/division-${division}.png`, alt: "", draggable: "false" });
}

function hypeAmount(hype) {
  const icon = element("span", { className: "hype-icon", role: "img", "aria-label": "Hype" });
  return element("span", { className: "hype-amount" }, icon, hype.toLocaleString());
}

function playerCard(player, divisionFloors, divisionOf) {
  const { hype, rank } = player;
  const division = divisionOf(hype);
  const floor = divisionFloors[division - 1];
  const nextFloor = divisionFloors[division];
  const goal = nextFloor ? `${(nextFloor - hype).toLocaleString()} Hype to Division ${division + 1}` : "Top division reached";
  const progress = element("progress", {
    className: "meter",
    max: nextFloor ? nextFloor - floor : 1,
    value: nextFloor ? hype - floor : 1,
    "aria-label": "Progress to the next division",
  });

  const title = element("div", { className: "arena-player-title" }, element("h2", {}, `Division ${division}`), hypeAmount(hype));
  const footer = element(
    "div",
    { className: "arena-player-goal" },
    element("span", {}, goal),
    element("span", {}, "Your rank ", element("strong", {}, `#${rank.toLocaleString()}`)),
  );
  const details = element("div", { className: "arena-player-details" }, title, progress, footer);
  return element("div", { className: "panel arena-player motion-item" }, divisionBadge(division), details);
}

export default function arenaStandings({ divisionFloors, entries }) {
  if (!entries.length) {
    return emptyState("No Arena players yet", "Earn Hype in Late Game Arena to claim a spot.");
  }

  const divisionOf = (hype) => divisionFloors.findLastIndex((floor) => hype >= floor) + 1;
  const player = entries.find((entry) => entry.you);
  const leaders = entries.slice(0, 3).map((entry) => {
    const medal = element("span", { className: "podium-medal" }, entry.rank);
    const name = element("strong", { title: entry.name }, entry.name);
    const score = element("span", { className: "podium-score" }, hypeAmount(entry.hype));
    return element("li", { className: "panel podium-place", "data-rank": entry.rank }, medal, name, score);
  });

  const headers = ["Rank", "Player", "Division", "Hype"].map((label) => element("th", { scope: "col" }, label));
  const rows = entries.map((entry) => {
    const division = divisionOf(entry.hype);
    const place = element("td", { className: "ranking-place" }, entry.rank.toLocaleString());
    const name = element("th", { scope: "row" }, entry.name, entry.you ? element("small", {}, "You") : null);
    const badge = element("span", { className: "arena-division" }, divisionBadge(division), `Division ${division}`);
    const cells = [element("td", { "data-label": "Division" }, badge), element("td", { "data-label": "Hype" }, hypeAmount(entry.hype))];
    return element("tr", { "data-rank": entry.rank, className: entry.you ? "ranking-you" : undefined }, place, name, cells);
  });

  const table = element(
    "table",
    { "aria-label": "Arena players ranked by Hype" },
    element("thead", {}, element("tr", {}, headers)),
    element("tbody", {}, rows),
  );

  const unranked = player ? null : element("span", { role: "status" }, "Your rank ", element("strong", {}, "Unranked"));

  return [
    player ? playerCard(player, divisionFloors, divisionOf) : null,
    element("ol", { className: "podium motion-list", "aria-label": "Leaders by Hype" }, leaders),
    element("div", { className: "ranking-summary" }, element("h2", {}, "Top 100"), unranked),
    element("div", { className: "panel ranking-list arena-list motion-item" }, table),
  ];
}
