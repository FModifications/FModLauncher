import { request } from "../api/launcher.js";
import combobox from "../ui/combobox.js";
import { element, emptyState, heading, replace, runTask } from "../ui/dom.js";
import { icon } from "../ui/icons.js";
import { loadingState } from "../ui/page-loader.js";

const refreshInterval = 5_000;
const regionNames = {
  ASIA: "Asia",
  BR: "Brazil",
  EU: "Europe",
  GLOBAL: "Global",
  ME: "Middle East",
  NA: "North America",
  NAC: "North America Central",
  NAE: "North America East",
  NAW: "North America West",
  OCE: "Oceania",
};

function regionCode(region) {
  return region?.trim().toUpperCase() || "GLOBAL";
}

function regionName(region) {
  const code = regionCode(region);
  return regionNames[code] ?? code;
}

const teamModes = ["", "Solo", "Duos", "Trios", "Squads"];

const statusLabels = {
  ready: "Ready for matchmaking",
  open: "Accepting players",
  preparing: "Matching players",
  full: "Full",
  inProgress: "Match in progress",
  online: "Online",
  private: "Private match",
};

function serverRow(server) {
  const name = regionName(server.region);
  const region = server.number ? `${name} #${server.number}` : name;
  const title = (server.status && server.playlist) || region;
  const mode = teamModes[server.teamSize ?? 0];
  const subtitle = [title !== region && region, mode].filter(Boolean).join(" · ");
  const status = statusLabels[server.status] ?? "Online";
  const population = [];

  if (server.status && server.players != null) {
    const unit = server.players === 1 ? "player" : "players";
    population.push(`${server.players} ${unit} left`);
  }

  if (server.status && server.capacity != null) {
    population.push(`${server.capacity} max`);
  }

  const description = subtitle ? element("p", {}, subtitle) : null;
  const copy = element("div", { className: "server-copy" }, element("h3", {}, title), description);
  const badge = element("span", { className: "server-status", "data-joinable": String(server.joinable) }, status);
  const count = population.length ? element("span", {}, population.join(" · ")) : null;
  const details = element("div", { className: "server-details" }, badge, count);
  return element("article", { className: "list-row server-row", role: "listitem" }, copy, details);
}

function serverList(servers, region, animate) {
  if (!servers.length) {
    const title = region ? "No servers in this region" : "The island is quiet";
    const description = region ? "Choose another region or wait for the next refresh." : "No servers are online right now. Check back soon.";
    return emptyState(title, description);
  }

  const rows = element("div", { className: "servers-list motion-list", role: "list" }, servers.map(serverRow));
  rows.toggleAttribute("data-motion-quiet", !animate);
  return rows;
}

export default function serversPage() {
  const count = element("p", { className: "servers-count", role: "status" });
  const title = element("h2", { id: "live-servers-title" }, "Live servers");
  const refresh = element("button", { className: "button", type: "button", "aria-label": "Refresh servers" }, icon("refresh"), "Refresh");
  const countdown = element("span", { className: "servers-countdown", role: "timer" });
  const refreshControls = element("div", { className: "servers-refresh" }, countdown, refresh);
  const allRegions = { value: "", label: "All regions" };
  const filter = combobox({ label: "Server region", options: [allRegions], value: "", onchange: selectRegion });
  const regionControl = element("div", { className: "servers-region" }, filter);
  const tools = element("div", { className: "servers-tools" }, regionControl, refreshControls);
  const panelHeading = element("header", { className: "servers-heading" }, element("div", {}, title, count), tools);
  const feedback = element("div", { className: "servers-feedback" });
  const content = element("div", { className: "servers-content" });
  const panel = element("section", { className: "panel servers-panel motion-item", "aria-labelledby": "live-servers-title" }, panelHeading, feedback, content);
  const page = element("section", { className: "page servers-page" }, heading("Servers"), panel);
  let snapshot;
  let servers;
  let region = "";
  let regionOptions = "";
  let timer;

  function selectRegion(value) {
    region = value;

    if (servers) {
      renderServers(true);
    }
  }

  function renderServers(animate) {
    const availableRegions = new Set(servers.map((server) => regionCode(server.region)));

    if (region) {
      availableRegions.add(region);
    }

    const regions = [...availableRegions]
      .map((value) => ({ value, label: regionName(value) }))
      .sort((first, second) => first.label.localeCompare(second.label));
    const signature = JSON.stringify(regions);

    if (regionOptions !== signature) {
      filter.setOptions([allRegions, ...regions], region);
      regionOptions = signature;
    }

    const visible = region ? servers.filter((server) => regionCode(server.region) === region) : servers;
    count.textContent = region ? `${visible.length} of ${servers.length} online` : `${servers.length} online`;
    replace(content, serverList(visible, region, animate));
  }

  function reload() {
    if (!page.isConnected) {
      return;
    }

    schedulePolling();

    if (refresh.disabled) {
      return;
    }

    void runTask(refresh, async () => {
      const loading = snapshot ? null : loadingState("Loading live servers…");
      replace(feedback, loading);

      try {
        const nextServers = await request("servers");

        if (page.isConnected) {
          const next = JSON.stringify(nextServers);
          replace(feedback);

          if (snapshot !== next) {
            servers = nextServers;
            renderServers(snapshot === undefined);
            snapshot = next;
          }
        }
      } catch (error) {
        if (!page.isConnected) {
          return;
        }

        if (snapshot) {
          replace(feedback, element("p", { className: "servers-error", role: "alert" }, error.message));
          return;
        }

        const retry = element("button", { className: "button", type: "button", onclick: reload }, "Try again");
        replace(feedback, emptyState("Couldn't load servers", error.message, retry));
      }
    });
  }

  function schedulePolling() {
    window.clearTimeout(timer);

    if (document.hidden) {
      countdown.textContent = "Paused";
      return;
    }

    const deadline = performance.now() + refreshInterval;

    function updateCountdown() {
      if (document.hidden) {
        return;
      }

      const remaining = deadline - performance.now();

      if (remaining <= 0) {
        reload();
        return;
      }

      const seconds = Math.ceil(remaining / 1_000);
      countdown.textContent = `Next in ${seconds}s`;
      timer = window.setTimeout(updateCountdown, remaining - (seconds - 1) * 1_000);
    }

    updateCountdown();
  }

  function handleVisibilityChange() {
    if (document.hidden) {
      schedulePolling();
      return;
    }

    reload();
  }

  refresh.addEventListener("click", reload);
  document.addEventListener("visibilitychange", handleVisibilityChange);
  page.cleanup = () => {
    window.clearTimeout(timer);
    document.removeEventListener("visibilitychange", handleVisibilityChange);
  };
  queueMicrotask(reload);
  return page;
}
