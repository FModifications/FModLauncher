import { request } from "../api/launcher.js";
import { onSessionChange, session } from "../api/session.js";
import { element, emptyState, heading, replace } from "../ui/dom.js";
import { icon } from "../ui/icons.js";
import friendList from "../ui/friend-list.js";
import { loadingState, signInState } from "../ui/page-loader.js";

export default function friendsPage() {
  const content = element("div", { className: "friends-content" });
  const page = element("section", { className: "page friends-page" }, heading("Friends", "See who's online and manage your friends."), content);
  let account = session.account;
  let generation = 0;
  let busy = false;
  let reading = 0;
  let disposed = false;
  let friends;
  let signature = "";
  let filter = "all";
  let removing;
  let search;
  let list;
  let feedback;
  let statistics;
  let filters;
  let addInput;

  function actionButton(label, name, action, className = "") {
    const button = element(
      "button",
      { className: `button ${className}`, type: "button", "aria-label": `${label} ${name}` },
      label === "Accept" ? icon("check") : null,
      label,
    );
    button.addEventListener("click", () => updateFriend(name, action));
    return button;
  }

  function removalActions(name) {
    if (removing === name) {
      const keep = element(
        "button",
        {
          className: "button",
          type: "button",
          onclick: () => {
            removing = null;
            renderLists();
          },
        },
        "Keep",
      );
      return [actionButton("Confirm removal", name, "remove", "friend-danger"), keep];
    }

    const remove = element("button", { className: "button friend-remove", type: "button", "aria-label": `Remove ${name}` }, icon("close"));
    remove.addEventListener("click", () => {
      removing = name;
      renderLists();
    });
    return remove;
  }

  function renderLists(animate = false) {
    list.toggleAttribute("data-motion-quiet", !animate);
    const sections = friendList(friends, filter, search.value, actionButton, removalActions);
    replace(list, sections);
  }

  function showFriends(value) {
    const firstLoad = !friends;
    friends = { friends: value.friends || [], incoming: value.incoming || [], outgoing: value.outgoing || [] };
    signature = JSON.stringify(friends);
    const online = friends.friends.filter((friend) => friend.state !== "offline").length;
    const pending = friends.incoming.length + friends.outgoing.length;
    const values = [
      [online, "Online now"],
      [friends.friends.length, "Friends"],
      [pending, "Pending requests"],
    ];
    const cards = values.map(([count, label]) => element("div", { className: "panel" }, element("dt", {}, label), element("dd", {}, count)));
    statistics.toggleAttribute("data-motion-quiet", !firstLoad);
    replace(statistics, cards);
    const counts = { all: friends.friends.length, online, requests: pending };

    for (const button of filters.querySelectorAll(":scope > button")) {
      button.lastChild.textContent = counts[button.dataset.filter];
    }

    renderLists(firstLoad);
  }

  async function updateFriend(name, action) {
    if (busy || !session.account) {
      return;
    }

    if (name.toLocaleLowerCase() === session.account.toLocaleLowerCase()) {
      feedback.textContent = "That's you. Enter another player's name.";
      return;
    }

    busy = true;
    const revision = ++generation;
    const controls = [...content.querySelectorAll("button, input")];
    controls.forEach((control) => {
      control.disabled = true;
    });
    feedback.setAttribute("role", "status");
    feedback.textContent = "Updating your friends…";

    try {
      const result = await request("friend", { name, action });

      if (disposed || revision !== generation) {
        return;
      }

      removing = null;
      addInput.value = "";
      showFriends(result);
      const accepted = friends.friends.some((friend) => friend.account.toLocaleLowerCase() === name.toLocaleLowerCase());

      if (action === "remove") {
        feedback.textContent = `Removed your connection with ${name}.`;
      } else if (accepted) {
        feedback.textContent = `You and ${name} are now friends.`;
      } else {
        feedback.textContent = `Friend request sent to ${name}.`;
      }
    } catch (error) {
      if (!disposed && revision === generation) {
        feedback.setAttribute("role", "alert");
        feedback.textContent = error.message;
      }
    } finally {
      if (revision === generation) {
        busy = false;
        controls.forEach((control) => {
          control.disabled = false;
        });
      }
    }
  }

  async function reload(quiet = false) {
    if (busy || reading || !session.account || disposed) {
      return;
    }

    const revision = ++generation;
    reading = revision;

    try {
      const result = await request("friends");

      if (disposed || revision !== generation) {
        return;
      }

      const editing = list.contains(document.activeElement);
      if (!quiet || (!editing && JSON.stringify(result) !== signature)) {
        showFriends(result);
      }

      feedback.textContent = "";
    } catch (error) {
      if (!disposed && revision === generation) {
        if (friends) {
          feedback.setAttribute("role", "alert");
          feedback.textContent = error.message;
        } else {
          const retry = element("button", { className: "button", type: "button", onclick: () => reload() }, "Try again");
          replace(list, emptyState("Couldn't load friends", error.message, retry));
        }
      }
    } finally {
      if (reading === revision) {
        reading = 0;
      }
    }
  }

  function build() {
    if (disposed) {
      return;
    }

    generation++;
    busy = false;
    reading = 0;
    friends = null;
    signature = "";
    removing = null;

    if (!account) {
      const signedOut = signInState("Manage your friends", "Sign in to add friends, manage requests, and see who's playing.");
      replace(content, signedOut);
      return;
    }

    statistics = element("dl", { className: "stat-grid friends-statistics motion-list", "aria-label": "Friend activity" });
    addInput = element("input", {
      id: "friend-name",
      name: "username",
      className: "field",
      placeholder: "Enter a player name",
      required: true,
      maxLength: 32,
      autocomplete: "off",
    });
    const submit = element("button", { className: "button primary", type: "submit" }, icon("friends"), "Add friend");
    const copy = element(
      "div",
      { className: "friends-add-copy" },
      element("label", { for: "friend-name" }, "Add a friend"),
      element("p", {}, "Send a request using their FMod name."),
    );
    const controls = element("div", { className: "friends-add-row" }, addInput, submit);
    const form = element("form", { className: "panel friends-add motion-item" }, copy, controls);
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      const name = addInput.value.trim();

      if (name) {
        void updateFriend(name, "add");
      }
    });
    const searchLabel = "Search friends";
    search = element("input", { className: "field", type: "search", placeholder: searchLabel, "aria-label": searchLabel });
    search.addEventListener("input", () => {
      if (friends) {
        renderLists();
      }
    });
    filters = element("div", { className: "filter-group", role: "group", "aria-label": "Friend lists" });

    for (const [id, label] of [
      ["all", "All friends"],
      ["online", "Online"],
      ["requests", "Requests"],
    ]) {
      const button = element(
        "button",
        { type: "button", "data-filter": id, "aria-controls": "friend-results", "aria-pressed": String(filter === id) },
        label,
        element("span", { className: "filter-count" }, "0"),
      );
      button.addEventListener("click", () => {
        const changed = filter !== id;
        filter = id;
        removing = null;
        for (const entry of filters.querySelectorAll(":scope > button")) {
          entry.setAttribute("aria-pressed", String(entry === button));
        }

        if (friends) {
          renderLists(changed);
        }
      });
      filters.append(button);
    }

    feedback = element("p", { className: "friends-feedback", role: "status" });
    list = element("div", { className: "friends-results", id: "friend-results" }, loadingState("Loading your friends…"));
    replace(content, statistics, form, element("div", { className: "friends-toolbar" }, filters, search), feedback, list);
    void reload();
  }

  const unsubscribe = onSessionChange(() => {
    if (account !== session.account) {
      account = session.account;
      build();
    }
  });
  const timer = window.setInterval(() => {
    if (!document.hidden && session.account) {
      void reload(true);
    }
  }, 10000);
  page.cleanup = () => {
    disposed = true;
    generation++;
    unsubscribe();
    window.clearInterval(timer);
  };
  queueMicrotask(build);
  return page;
}
