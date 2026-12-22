export interface Act {
  name: string;
  handle?: string;
  avatar?: string;
}

export const ACTS: Act[] = [
  { name: "Amarcord", handle: "amarcordmusic", avatar: "amarcordmusic.jpg" },
  { name: "Bloody Mary", handle: "bloodymary_dj", avatar: "bloodymary_dj.jpg" },
  { name: "Carlos Souffront", handle: "carlossouffront", avatar: "carlossouffront.jpg" },
  { name: "Franz & Shape", handle: "franzandshape", avatar: "franzandshape.jpg" },
  { name: "Gigi FM", handle: "gigif_m", avatar: "gigif_m.jpg" },
  { name: "Josh Cheon", handle: "joshcheon", avatar: "joshcheon.jpg" },
  { name: "Kris Baha", handle: "krisbaha", avatar: "krisbaha.jpg" },
  { name: "Mike Servito", handle: "mikeservito", avatar: "mikeservito.jpg" },
  { name: "Patrick Russell", handle: "ptrckrssll", avatar: "ptrckrssll.jpg" },
  { name: "Perfect Strangers", handle: "perfectstrangerssf", avatar: "perfectstrangerssf.jpg" },
  { name: "Shaun J Wright", handle: "shaunjwright", avatar: "shaunjwright.jpg" },
  { name: "Symbolic Link", handle: "symbolic.link", avatar: "symbolic.link.jpg" },
];

const initials = (name: string) =>
  name
    .split(/[\s&]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((w) => w[0])
    .join("")
    .toUpperCase();

function chip(act: Act, i: number): HTMLElement {
  const el = document.createElement(act.handle ? "a" : "span");
  el.className = "act";
  if (el instanceof HTMLAnchorElement) {
    el.href = `https://www.instagram.com/${act.handle}/`;
    el.target = "_blank";
    el.rel = "noopener";
  }
  const avatar = document.createElement("span");
  avatar.className = "act-avatar";
  avatar.style.setProperty("--hue", String((i * 137) % 360));
  avatar.textContent = initials(act.name);
  if (act.avatar) {
    const img = new Image();
    img.alt = "";
    img.src = `${import.meta.env.BASE_URL}acts/${act.avatar}`;
    img.onload = () => avatar.replaceChildren(img);
  }
  const text = document.createElement("span");
  text.className = "act-text";
  const name = Object.assign(document.createElement("b"), { textContent: act.name });
  text.append(name);
  if (act.handle) text.append(Object.assign(document.createElement("small"), { textContent: `@${act.handle}` }));
  el.append(avatar, text);
  return el;
}

export function crowd(root: HTMLElement) {
  const track = document.createElement("div");
  track.className = "crowd-track";
  const lists = [0, 1].map(() => {
    const list = document.createElement("div");
    list.className = "crowd-list";
    list.append(...ACTS.map(chip));
    return list;
  });
  lists[1].setAttribute("aria-hidden", "true");
  for (const a of lists[1].querySelectorAll("a")) a.tabIndex = -1;
  track.append(...lists);
  const view = document.createElement("div");
  view.className = "crowd-window";
  view.append(track);
  root.append(view);
}
