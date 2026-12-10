import { element, emptyState } from "./dom.js";
import { icon } from "./icons.js";

const presenceLabels = { match: "In a match", lobby: "In the lobby", launcher: "In the launcher", offline: "Offline" };

function friendRow(name, description, state, actions, favorite = false) {
  const dot = element("span", { className: "friend-presence-dot" });
  const avatar = element("span", { className: "friend-avatar", "aria-hidden": "true" }, name.slice(0, 1).toUpperCase(), dot);
  const title = element("h3", {}, name);

  if (favorite) {
    title.append(element("span", { className: "friend-favorite", title: "Favorite", "aria-label": "Favorite" }, icon("star")));
  }

  const copy = element("div", { className: "friend-copy" }, title, element("p", { className: "friend-presence" }, description));
  return element(
    "article",
    { className: `list-row friend-card ${state}`, role: "listitem" },
    avatar,
    copy,
    element("div", { className: "friend-actions" }, actions),
  );
}

function friendSection(title, rows) {
  const label = element("h2", {}, title, element("span", { className: "filter-count" }, rows.length));
  return element("section", { className: "friend-section" }, label, element("div", { className: "panel friend-cards motion-list", role: "list" }, rows));
}

export default function friendList(friends, filter, search, actionButton, removalActions) {
  const query = search.trim().toLocaleLowerCase();
  const matches = (name) => name.toLocaleLowerCase().includes(query);
  const accepted = friends.friends.filter((friend) => matches(friend.account));
  const online = accepted.filter((friend) => friend.state !== "offline");
  const sections = [];

  if (filter === "requests") {
    const incoming = friends.incoming.filter(matches).map((name) => {
      const actions = [actionButton("Accept", name, "add", "primary"), actionButton("Decline", name, "remove")];
      return friendRow(name, "Wants to be your friend", "request", actions);
    });
    const outgoing = friends.outgoing.filter(matches).map((name) => friendRow(name, "Request sent", "request", actionButton("Cancel", name, "remove")));

    if (incoming.length) {
      sections.push(friendSection("Friend requests", incoming));
    }

    if (outgoing.length) {
      sections.push(friendSection("Sent requests", outgoing));
    }
  }

  if (filter !== "requests") {
    const entries = filter === "online" ? online : accepted;
    const rows = entries.map((friend) => {
      const state = Object.hasOwn(presenceLabels, friend.state) ? friend.state : "offline";
      const status = friend.status || presenceLabels[state];
      return friendRow(friend.account, status, state, removalActions(friend.account), friend.favorite);
    });

    if (rows.length) {
      sections.push(friendSection(filter === "online" ? "Online now" : "Your friends", rows));
    }
  }

  if (!sections.length) {
    let title = "No friends yet";
    let description = "Add a friend by player name to see when they're online.";

    if (query) {
      title = "No matching players";
      description = "Try another name or clear your search.";
    } else if (filter === "online") {
      title = "It's quiet right now";
      description = "Your friends will appear here when they open FMod.";
    } else if (filter === "requests") {
      title = "All caught up";
      description = "Friend requests you receive and send will appear here.";
    }

    sections.push(emptyState(title, description));
  }

  return sections;
}
