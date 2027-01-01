// What you choose about the look, kept between runs, and the menu that chooses it.

export const THEMES = {
  nord: "Nord",
  gruvbox: "Gruvbox",
  mocha: "Mocha",
  macchiato: "Macchiato",
  latte: "Latte, light",
  plectrify: "Plectrify",
};
export const FONTS = {
  inter: ["Inter", '"Inter"'],
  jetbrains: ["JetBrains Mono", '"JetBrains Mono"'],
  atkinson: ["Atkinson", '"Atkinson Hyperlegible Next"'],
  plex: ["Plex Mono", '"IBM Plex Mono"'],
};
const TAB_SIZES = { small: "Small", medium: "Medium", large: "Large" };

const read = (key, or) => {
  try {
    return { ...or, ...JSON.parse(localStorage.getItem(key)) };
  } catch {
    return or;
  }
};
export const keep = (key, value) => {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // (it lasts until the window closes)
  }
};
export const kept = read;

export const look = read("look", { theme: "nord", font: "inter", size: "medium", tools: true, side: true, folded: [] });
// (0.7.0 and before called the Tutor section Teacher)
look.folded = look.folded.map((id) => (id === "teacher" ? "tutor" : id));
if (!THEMES[look.theme]) look.theme = "nord";
if (!FONTS[look.font]) look.font = "inter";
if (!TAB_SIZES[look.size]) look.size = "medium";

/** The colours and the tab's font on the page; resolves once that font can be measured. */
export async function showLook() {
  document.documentElement.dataset.theme = look.theme;
  document.documentElement.style.setProperty("--tab-font", `${FONTS[look.font][1]}, "Inter", sans-serif`);
  await Promise.all([document.fonts.load(`650 17px ${FONTS[look.font][1]}`), document.fonts.load('650 17px "Inter"')]);
}

/** Fills the View menu; `changed` runs when the tab has to be drawn again, `recoloured` after another preset. */
export function lookMenu($, changed, recoloured) {
  const set = async (what) => {
    Object.assign(look, what);
    keep("look", look);
    await showLook();
    mark();
    if (what.theme) recoloured();
    else changed();
  };
  $("theme").append(...Object.entries(THEMES).map(([id, name]) => new Option(name, id)));
  $("theme").addEventListener("change", (e) => void set({ theme: e.target.value }));
  const buttons = (parent, what, rows) =>
    rows.map(([id, name, font]) => {
      const b = document.createElement("button");
      b.textContent = name;
      if (font) b.style.fontFamily = font;
      b.addEventListener("click", () => void set({ [what]: id }));
      parent.append(b);
      return [b, what, id];
    });
  const all = [
    ...buttons($("fonts"), "font", Object.entries(FONTS).map(([id, [name, css]]) => [id, name, css])),
    ...buttons($("sizes"), "size", Object.entries(TAB_SIZES)),
  ];
  const mark = () => {
    $("theme").value = look.theme;
    for (const [b, what, id] of all) b.setAttribute("aria-pressed", look[what] === id);
  };
  mark();
}
