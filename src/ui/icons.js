const filledIcons = {
  launch: {
    viewBox: "0 0 20 20",
    paths: [
      {
        d: [
          "M5 2a1 1 0 011 1v1h1a1 1 0 010 2H6v1a1 1 0 01-2 0V6H3a1 1 0 010-2h1V3a1 1 0 011-1zm0 10a1 1 0 011 1v1h1a1 1 0 110 2",
          "H6v1a1 1 0 11-2 0v-1H3a1 1 0 110-2h1v-1a1 1 0 011-1zM12 2a1 1 0 01.967.744L14.146 7.2 17.5 9.134a1 1 0 010 1.732",
          "l-3.354 1.935-1.18 4.455a1 1 0 01-1.933 0L9.854 12.8 6.5 10.866a1 1 0 010-1.732l3.354-1.935 1.18-4.455A1 1 0 0112 2z",
        ].join(""),
        "fill-rule": "evenodd",
        "clip-rule": "evenodd",
      },
    ],
  },
  download: {
    viewBox: "0 0 20 20",
    paths: [
      {
        d: [
          "M3 17a1 1 0 011-1h12a1 1 0 110 2H4a1 1 0 01-1-1zm3.293-7.707a1 1 0 011.414 0L9 10.586V3a1 1 0 112 0v7.586",
          "l1.293-1.293a1 1 0 111.414 1.414l-3 3a1 1 0 01-1.414 0l-3-3a1 1 0 010-1.414z",
        ].join(""),
        "fill-rule": "evenodd",
        "clip-rule": "evenodd",
      },
    ],
  },
  shop: {
    viewBox: "0 0 20 20",
    paths: [
      {
        d: [
          "M3 1a1 1 0 000 2h1.22l.305 1.222a.997.997 0 00.01.042l1.358 5.43-.893.892C3.74 11.846 4.632 14 6.414 14H15",
          "a1 1 0 000-2H6.414l1-1H14a1 1 0 00.894-.553l3-6A1 1 0 0017 3H6.28l-.31-1.243A1 1 0 005 1H3zM16 16.5",
          "a1.5 1.5 0 11-3 0 1.5 1.5 0 013 0zM6.5 18a1.5 1.5 0 100-3 1.5 1.5 0 000 3z",
        ].join(""),
      },
    ],
  },
  store: {
    viewBox: "0 0 20 20",
    paths: [
      {
        d: [
          "M4 3h12l2.2 4.1c.3.6-.1 1.4-.8 1.4H2.6c-.7 0-1.1-.8-.8-1.4L4 3Z",
          "M3 10h14v6.2a.8.8 0 0 1-.8.8H3.8a.8.8 0 0 1-.8-.8V10Zm2.5 2v3h4v-3h-4Zm6 0v5h3v-5h-3Z",
        ].join(""),
        "fill-rule": "evenodd",
        "clip-rule": "evenodd",
      },
    ],
  },
  close: {
    viewBox: "0 0 16 16",
    paths: [
      {
        d: ["M7.116 8l-4.558 4.558.884.884L8 8.884l4.558 4.558.884-.884L8.884 8l4.558-4.558-.884-.884L8 7.116 3.442 2.558", "l-.884.884L7.116 8z"].join(""),
        "fill-rule": "evenodd",
        "clip-rule": "evenodd",
      },
    ],
  },
  minimize: {
    viewBox: "0 0 16 16",
    paths: [
      {
        d: "M14 8v1H3V8h11z",
      },
    ],
  },
};

const paths = {
  trophy: "M6 3h12v5c0 4-2.7 7-6 7s-6-3-6-7V3Zm0 2H2v1c0 3 2 5 5 5m11-6h4v1c0 3-2 5-5 5m-5 4v4m-4 2h8m-7 0 1-2h4l1 2",
  quests: "M8 3h8v3H8V3ZM5 5H3v17h18V5h-2M7 11l1 1 2-2m3 1h4M7 17l1 1 2-2m3 1h4",
  friends: "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2m20 0v-2a4 4 0 0 0-3-3.87M13 3.13a4 4 0 0 1 0 7.75M13 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z",
  settings: "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8Zm-2-6h4l1 3 3 1 3-1 2 4-2 2v3l2 2-2 4-3-1-3 1-1 3h-4l-1-3-3-1-3 1-2-4 2-2v-3L1 9l2-4 3 1 3-1 1-3Z",
  refresh: "M20 7v5h-5M4 17v-5h5m11 0a8 8 0 0 0-14-6m-2 6a8 8 0 0 0 14 6",
  arrow: "M5 12h14m-6-6 6 6-6 6",
  check: "m5 12 4 4L19 6",
  external: "M14 3h7v7m0-7L10 14M9 3H3v18h18v-6",
  logout: "M9 4H3v16h6m6-13 5 5-5 5M8 12h12",
  user: "M20 21v-2a7 7 0 0 0-14 0v2m11-14a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z",
  star: "m12 3 3 6 7 1-5 5 1 7-6-3-6 3 1-7-5-5 7-1 3-6Z",
  server: "M3 3h18v7H3V3Zm0 11h18v7H3v-7ZM7 6.5h.01M7 17.5h.01M12 6.5h5M12 17.5h5",
  support: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18Zm-2.6-12a2.7 2.7 0 1 1 3.7 2.5c-.7.3-1.1 1-1.1 1.7v.8m0 3.5v.01",
  play: "M8 5v14l11-7L8 5Z",
};

export function icon(name, className = "") {
  const filled = filledIcons[name] || (!paths[name] ? filledIcons.launch : null);
  const shapes = filled?.paths || [{ d: paths[name] }];
  const node = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  node.setAttribute("viewBox", filled?.viewBox || "0 0 24 24");
  node.setAttribute("fill", filled ? "currentColor" : "none");
  node.setAttribute("stroke", "currentColor");
  node.setAttribute("stroke-width", filled ? "0" : "1.6");
  node.setAttribute("stroke-linecap", "round");
  node.setAttribute("stroke-linejoin", "round");
  node.setAttribute("aria-hidden", "true");
  node.setAttribute("class", `icon ${className}`);

  for (const attributes of shapes) {
    const path = document.createElementNS(node.namespaceURI, "path");

    for (const [attribute, value] of Object.entries(attributes)) {
      path.setAttribute(attribute, value);
    }

    node.append(path);
  }

  return node;
}
