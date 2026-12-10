import { request } from "../api/launcher.js";
import { onSessionChange, session } from "../api/session.js";
import combobox from "../ui/combobox.js";
import { element, emptyState, heading, numberLabel, replace } from "../ui/dom.js";
import { icon } from "../ui/icons.js";
import { loadingState, signInState } from "../ui/page-loader.js";

function progressMeter(value, maximum, label) {
  const percent = maximum > 0 ? Math.min(100, Math.max(0, (value / maximum) * 100)) : 0;
  return element("progress", { className: "meter", max: 100, value: percent, "aria-label": label });
}

function seasonOverview(overview) {
  const maximum = Math.max(0, Number(overview.xpPerLevel) || 0);
  const stars = Math.min(maximum, Math.max(0, Number(overview.levelXp) || 0));
  const progressText = maximum > 0 ? `${numberLabel(stars)} / ${numberLabel(maximum)} Battle Stars to the next tier` : "Maximum tier reached";
  const pass = element(
    "div",
    {},
    element("h2", {}, `Battle Pass · Tier ${numberLabel(overview.level)}`),
    element("p", {}, progressText),
    progressMeter(stars, maximum, "Battle Stars toward the next tier"),
  );
  const statistics = [
    ["V-Bucks", overview.vbucks],
    ["Wins", overview.wins],
    ["Eliminations", overview.stats?.kills],
  ];
  const stats = statistics.map(([label, value]) => element("div", {}, element("dt", {}, label), element("dd", {}, numberLabel(value))));
  return element("section", { className: "panel battle-pass", "aria-label": "Battle Pass progress" }, pass, element("dl", { className: "stat-grid" }, stats));
}

function questCard(quest) {
  const maximum = Math.max(0, Number(quest.goal) || 0);
  const current = Math.min(maximum, Math.max(0, Number(quest.progress) || 0));
  const progressText = quest.done ? "Completed" : `${numberLabel(current)} / ${numberLabel(maximum)}`;
  const status = element("span", { className: "quest-status" }, progressText);

  if (quest.done) {
    status.prepend(icon("check"));
  }

  const top = element("div", { className: "quest-card-heading" }, element("h3", {}, quest.title), status);
  const rewards = [];
  const amounts = [
    [quest.reward?.stars, "Battle Stars"],
    [quest.reward?.vbucks, "V-Bucks"],
    [quest.reward?.xp, "XP"],
  ];

  for (const [amount, label] of amounts) {
    if (Number(amount) > 0) {
      rewards.push(element("span", { className: "quest-reward" }, `+${numberLabel(amount)} ${label}`));
    }
  }

  if (!rewards.length) {
    rewards.push(element("span", { className: "quest-reward" }, "No reward"));
  }

  const rewardRow = element("div", { className: "quest-rewards" }, rewards);
  const percent = quest.done ? 100 : current;
  const goal = quest.done ? 100 : maximum;
  const meter = progressMeter(percent, goal, `${quest.title}: ${progressText}`);
  const className = quest.done ? "list-row quest-card is-complete" : "list-row quest-card";
  return element("article", { className }, top, meter, rewardRow);
}

function resetDescription(value, prefix = "New quests in", soon = "New quests arriving soon") {
  const reset = new Date(value);

  if (!value || Number.isNaN(reset.getTime())) {
    return "";
  }

  const minutes = Math.ceil((reset.getTime() - Date.now()) / 60000);

  if (minutes <= 0) {
    return soon;
  }

  const days = Math.floor(minutes / 1440);
  const hours = Math.floor((minutes % 1440) / 60);
  const remainingMinutes = minutes % 60;

  if (days > 0) {
    return `${prefix} ${days}d ${hours}h`;
  }

  return `${prefix} ${hours}h ${remainingMinutes}m`;
}

export default function questsPage() {
  const content = element("div", { className: "quest-content" });
  const feedback = element("p", { className: "quest-feedback", role: "status", hidden: true });
  const title = heading("Quests");
  const page = element("section", { className: "page quests-page" }, title, feedback, content);
  const list = element("div", { className: "quest-list motion-list" });
  const counter = element("span", { className: "quest-counter" });
  const resetLabel = element("span", { className: "quest-reset" });
  const tabs = element("div", { className: "filter-group", role: "group", "aria-label": "Quest period" });
  const tabButtons = [];
  let overview;
  let battlePass;
  let selectedGroup = "daily";
  let selectedStatus = "all";
  let account = session.account;
  let generation = 0;
  let disposed = false;
  let loading = false;

  function renderQuests(animate = true) {
    list.toggleAttribute("data-motion-quiet", !animate);
    const entries = overview[selectedGroup] || [];
    const completed = entries.filter((quest) => quest.done).length;
    const filtered = entries.filter((quest) => {
      if (selectedStatus === "active") {
        return !quest.done;
      }

      return selectedStatus !== "completed" || quest.done;
    });
    list.classList.toggle("panel", filtered.length > 0);
    counter.textContent = `${completed} of ${entries.length} completed`;
    // Season challenges stay until the season rotates, so that tab counts down to the end of the season instead.
    resetLabel.textContent =
      selectedGroup === "daily"
        ? resetDescription(overview.dailyReset)
        : resetDescription(overview.seasonEnd || overview.weeklyReset, "Season ends in", "New season starting soon");

    if (!filtered.length) {
      const message = entries.length ? "Try another filter to see your other quests." : "Your quests will appear here after you join the game.";
      replace(list, emptyState("No quests to show", message));
      return;
    }

    replace(list, filtered.map(questCard));
  }

  for (const [group, label] of [
    ["daily", "Daily"],
    ["weekly", "Challenges"],
  ]) {
    const count = element("span", { className: "filter-count" });
    const button = element("button", { type: "button", "aria-controls": "quest-results", "aria-pressed": String(selectedGroup === group) }, label, count);
    button.addEventListener("click", () => {
      if (selectedGroup === group) {
        return;
      }

      selectedGroup = group;

      for (const tab of tabButtons) {
        tab.button.setAttribute("aria-pressed", String(tab.group === group));
      }

      renderQuests();
    });
    tabButtons.push({ group, button, count });
    tabs.append(button);
  }

  const filter = combobox({
    label: "Quest status",
    value: selectedStatus,
    options: [
      { value: "all", label: "All quests" },
      { value: "active", label: "In progress" },
      { value: "completed", label: "Completed" },
    ],
    onchange: (value) => {
      selectedStatus = value;
      renderQuests();
    },
  });
  const toolbar = element("div", { className: "quest-toolbar" }, tabs, filter);
  const information = element("div", { className: "quest-summary" }, counter, resetLabel);
  const results = element("div", { className: "quest-results", id: "quest-results" }, information, list);

  function renderOverview(firstLoad) {
    const nextBattlePass = seasonOverview(overview);
    if (firstLoad) {
      nextBattlePass.classList.add("motion-item");
      replace(content, nextBattlePass, toolbar, results);
    } else {
      battlePass.replaceWith(nextBattlePass);
    }

    battlePass = nextBattlePass;
    for (const tab of tabButtons) {
      tab.count.textContent = String((overview[tab.group] || []).length);
    }

    renderQuests(firstLoad);
  }

  async function reload() {
    const revision = ++generation;
    feedback.hidden = true;

    if (!session.account) {
      const signedOut = signInState("Your next challenge awaits", "Sign in to see your Battle Pass, daily quests, and weekly challenges.");
      replace(content, signedOut);
      return;
    }

    loading = true;

    if (!overview) {
      replace(content, loadingState("Loading your quests…"));
    }

    try {
      const result = await request("quests");

      if (disposed || revision !== generation) {
        return;
      }

      const firstLoad = !overview;
      overview = result;
      renderOverview(firstLoad);
    } catch (error) {
      if (disposed || revision !== generation) {
        return;
      }

      if (overview) {
        feedback.textContent = error.message;
        feedback.hidden = false;
      } else {
        const retry = element("button", { className: "button", onclick: reload }, "Try again");
        replace(content, emptyState("Couldn't load your quests", error.message, retry));
      }
    } finally {
      if (!disposed && revision === generation) {
        loading = false;
      }
    }
  }

  const unsubscribe = onSessionChange(() => {
    if (session.account !== account) {
      account = session.account;
      overview = undefined;
      void reload();
    }
  });
  const timer = window.setInterval(() => {
    if (page.isConnected && session.account && !loading && !document.hidden) {
      void reload();
    }
  }, 60000);
  page.cleanup = () => {
    disposed = true;
    generation++;
    unsubscribe();
    window.clearInterval(timer);
  };
  queueMicrotask(reload);
  return page;
}
