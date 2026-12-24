import { request } from "../api/launcher.js";
import combobox from "../ui/combobox.js";
import { element, emptyState, heading, replace } from "../ui/dom.js";
import { icon } from "../ui/icons.js";
import { loadingState } from "../ui/page-loader.js";
import arenaStandings from "./leaderboard-arena.js";

const periods = [
  { value: "daily", label: "Daily" },
  { value: "weekly", label: "Weekly" },
  { value: "monthly", label: "Monthly" },
];

const arena = { value: "arena", label: "Arena" };

const metrics = [
  { value: "wins", label: "Wins", singular: "Win" },
  { value: "kills", label: "Kills", singular: "Kill" },
  { value: "kd", label: "K/D" },
  { value: "winRate", label: "Win rate" },
  { value: "matches", label: "Matches", singular: "Match" },
];

function nextReset(period, now) {
  const date = new Date(now);
  const year = date.getUTCFullYear();
  const month = date.getUTCMonth();

  if (period === "monthly") {
    return Date.UTC(year, month + 1, 1);
  }

  const daysUntilMonday = 8 - (date.getUTCDay() || 7);
  const days = period === "weekly" ? daysUntilMonday : 1;
  return Date.UTC(year, month, date.getUTCDate() + days);
}

function resetLabel(remaining) {
  const seconds = Math.ceil(remaining / 1000);
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const prefix = days ? `${days}d ` : "";
  return `Resets in ${prefix}${hours}h ${minutes}m ${seconds % 60}s`;
}

function score(entry, metric) {
  const value = entry[metric.value];

  if (metric.value === "kd") {
    return value.toFixed(2);
  }

  if (metric.value === "winRate") {
    return `${value.toFixed(1)}%`;
  }

  return value.toLocaleString();
}

function standings(entries, metric) {
  if (!entries.length) {
    return emptyState("No ranked players yet", "Finish a Battle Royale match to claim a spot.");
  }

  const player = entries.find((entry) => entry.you);
  const position = player ? `#${player.rank.toLocaleString()}` : "Unranked";
  const leaders = entries.slice(0, 3).map((entry) => {
    const medal = element("span", { className: "podium-medal" }, entry.rank);
    const name = element("strong", { title: entry.name }, entry.name);
    const label = entry[metric.value] === 1 && metric.singular ? metric.singular : metric.label;
    const stat = element("span", { className: "podium-score" }, score(entry, metric), " ", element("small", {}, label));
    return element("li", { className: "panel podium-place", "data-rank": entry.rank }, medal, name, stat);
  });

  const podium = element("ol", { className: "podium motion-list", "aria-label": `Leaders by ${metric.label}` }, leaders);
  const rank = element("span", { role: "status" }, "Your rank ", element("strong", {}, position));
  const summary = element("div", { className: "ranking-summary" }, element("h2", {}, "Top 100"), rank);
  const headers = metrics.map((item) => element("th", { scope: "col", "aria-sort": item === metric ? "descending" : undefined }, item.label));
  const header = element("tr", {}, element("th", { scope: "col" }, "Rank"), element("th", { scope: "col" }, "Player"), headers);
  const rows = entries.map((entry) => {
    const cells = metrics.map((item) => {
      const className = item === metric ? "ranked-stat" : undefined;
      return element("td", { className, "data-label": item.label }, score(entry, item));
    });

    const place = element("td", { className: "ranking-place" }, entry.rank.toLocaleString());
    const name = element("th", { scope: "row" }, entry.name, entry.you ? element("small", {}, "You") : null);
    return element("tr", { "data-rank": entry.rank, className: entry.you ? "ranking-you" : undefined }, place, name, cells);
  });

  const table = element("table", { "aria-label": `Players ranked by ${metric.label}` }, element("thead", {}, header), element("tbody", {}, rows));
  return [podium, summary, element("div", { className: "panel ranking-list motion-item" }, table)];
}

export default function leaderboard() {
  let period = periods[0];
  let metric = metrics[0];
  let generation = 0;
  const refreshLabel = element("span", {}, "Refresh");
  const refresh = element(
    "button",
    { className: "button ranking-refresh", "aria-label": "Refresh leaderboard", onclick: reload },
    icon("refresh"),
    refreshLabel,
  );
  const description = element("span", { role: "timer" });
  let deadline = nextReset(period.value, Date.now());
  let timer;

  function tick() {
    if (period === arena) {
      description.textContent = "All-time Hype from Late Game Arena";
      return;
    }

    const now = Date.now();
    if (now >= deadline) {
      deadline = nextReset(period.value, now);
      void reload();
    }

    description.textContent = resetLabel(deadline - now);
    timer = window.setTimeout(tick, 1000 - (now % 1000));
  }

  const title = heading("Leaderboard", description, refresh);
  const tabs = element("div", { className: "filter-group", role: "group", "aria-label": "Leaderboard period" });
  const results = element("section", { id: "rankings", "aria-label": "Standings" });

  for (const item of [...periods, arena]) {
    const button = element("button", { type: "button", "aria-controls": "rankings", "aria-pressed": String(period === item) }, item.label);
    button.addEventListener("click", () => {
      if (period === item) {
        return;
      }

      period = item;
      sort.hidden = period === arena;
      deadline = nextReset(period.value, Date.now());
      window.clearTimeout(timer);
      tick();

      for (const tab of tabs.querySelectorAll("button")) {
        tab.setAttribute("aria-pressed", String(tab === button));
      }

      void reload();
    });

    tabs.append(button);
  }

  function changeMetric(value) {
    metric = metrics.find((item) => item.value === value) ?? metrics[0];
    void reload();
  }

  const select = combobox({ label: "Rank by", value: metric.value, options: metrics, onchange: changeMetric });
  const sort = element("div", { className: "ranking-sort" }, "Rank by", select);
  const toolbar = element("div", { className: "ranking-toolbar" }, tabs, sort);
  const page = element("section", { className: "page leaderboard-page" }, title, toolbar, results);

  async function reload() {
    const revision = ++generation;
    refresh.disabled = true;
    results.setAttribute("aria-busy", "true");
    replace(results, loadingState("Loading rankings…"));

    try {
      const isArena = period === arena;
      const data = isArena ? await request("arenaLeaderboard") : await request("leaderboard", { period: period.value, sort: metric.value });
      if (revision === generation) {
        replace(results, isArena ? arenaStandings(data) : standings(data, metric));
      }
    } catch (error) {
      if (revision === generation) {
        const retry = element("button", { className: "button", onclick: reload }, "Try again");
        replace(results, emptyState("Couldn't load the leaderboard", error.message, retry));
      }
    } finally {
      if (revision === generation) {
        refresh.disabled = false;
        results.setAttribute("aria-busy", "false");
      }
    }
  }

  page.cleanup = () => {
    generation++;
    window.clearTimeout(timer);
  };

  tick();
  void reload();
  return page;
}
