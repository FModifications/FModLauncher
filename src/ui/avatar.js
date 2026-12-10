import { artworkUrl, request } from "../api/launcher.js";
import { session } from "../api/session.js";
import { element, replace } from "./dom.js";

let cached = { account: null, details: null };

export function accountDetails(account) {
  if (cached.account !== account || !cached.details) {
    const details = request("account");
    cached = { account, details };
    details.catch(() => {
      if (cached.details === details) {
        cached = { account: null, details: null };
      }
    });
  }

  return cached.details;
}

function discordAvatarUrl(details) {
  const direct = details?.discordAvatarUrl || details?.avatarUrl;

  if (typeof direct === "string" && direct.startsWith("https://")) {
    return direct;
  }

  const id = String(details?.discordId ?? "");
  const hash = String(details?.discordAvatar ?? details?.avatar ?? "");

  if (!/^\d{5,25}$/.test(id) || !/^(a_)?[0-9a-f]{16,64}$/i.test(hash)) {
    return null;
  }

  const extension = hash.startsWith("a_") ? "gif" : "png";
  return `https://cdn.discordapp.com/avatars/${id}/${hash}.${extension}?size=128`;
}

export function showAvatar(container, account, fallback) {
  replace(container, fallback);

  if (!account) {
    return;
  }

  accountDetails(account)
    .then((details) => {
      const url = discordAvatarUrl(details);

      if (!url || session.account !== account) {
        return;
      }

      const image = element("img", { className: "avatar-image", alt: "", src: artworkUrl(url), referrerpolicy: "no-referrer", draggable: "false" });
      image.addEventListener("load", () => {
        if (session.account === account && container.isConnected) {
          replace(container, image);
        }
      });
    })
    .catch(() => {});
}
