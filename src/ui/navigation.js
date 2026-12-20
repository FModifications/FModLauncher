import launch from "../pages/launch.js";
import servers from "../pages/servers.js";
import download from "../pages/download.js";
import shop from "../pages/shop.js";
import store from "../pages/store.js";
import quests from "../pages/quests.js";
import leaderboard from "../pages/leaderboard.js";
import friends from "../pages/friends.js";
import account from "../pages/account.js";
import support from "../pages/support.js";
import settings from "../pages/settings.js";

export const pages = [
  { id: "launch", title: "Home", icon: "launch", render: launch, group: "Play" },
  { id: "servers", title: "Servers", icon: "server", render: servers, group: "Play" },
  { id: "download", title: "Download", icon: "download", render: download, group: "Play" },
  { id: "quests", title: "Quests", icon: "quests", render: quests, group: "Play" },
  { id: "leaderboard", title: "Leaderboard", icon: "trophy", render: leaderboard, group: "Play" },
  { id: "friends", title: "Friends", icon: "friends", render: friends, group: "Play" },
  { id: "shop", title: "Item Shop", icon: "shop", render: shop, group: "Shop" },
  { id: "store", title: "Store", icon: "store", render: store, group: "Shop" },
  { id: "support", title: "Support", icon: "support", render: support, group: "Resources" },
  { id: "settings", title: "Settings", icon: "settings", render: settings, group: "Resources" },
  { id: "account", title: "Account settings", icon: "user", render: account },
];
