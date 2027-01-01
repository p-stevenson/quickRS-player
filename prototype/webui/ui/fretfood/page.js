// Fret Food's page inside quickRS: it takes the colours, starts the game and shows the results. The page it's in gives
// `fretFoodHost` ({ listen(shapes or null), input() }) and calls `fretFood.hear(strum)`.
const $ = (id) => document.getElementById(id);
const NAMES = ["page", "chrome", "card", "menu", "ink", "muted", "acc", "accink", "hit", "late", "bad", "lit", "sel"];

const outer = getComputedStyle(parent.document.documentElement);
const theme = Object.fromEntries(NAMES.map((n) => [n, outer.getPropertyValue(`--${n}`).trim()]));
for (const n of NAMES) document.documentElement.style.setProperty(`--${n}`, theme[n]);
const parts = (c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)).join(" ");
for (const [kit, n] of [["text", "ink"], ["amber", "late"]]) document.documentElement.style.setProperty(`--kc-${kit}`, parts(theme[n]));
globalThis.FRET_FOOD_THEME = theme;

// (after the colours: the game takes them as it loads)
const game = await import("./src/game.js");
window.fretFood = { hear: game.hear, stop: game.stop, busy: game.busy };
const host = parent.fretFoodHost ?? { listen() {}, input: () => "none" };

// (the game is over when this is called; a game left by going elsewhere has nobody to show it to)
function end({ summaryHtml }) {
  $("recap-says").innerHTML = summaryHtml;
  $("recap").hidden = false;
  $("again").focus();
}
$("again").addEventListener("click", () => location.reload());
addEventListener("keydown", (e) => {
  if (e.key !== "F11") return;
  e.preventDefault();
  host.fullScreen?.();
});
const LINES = "fretfood.scanlines";
function scanlines(on) {
  document.body.classList.toggle("scanlines", on);
  $("scanlines").setAttribute("aria-pressed", on);
}
scanlines(localStorage.getItem(LINES) !== "off");
$("scanlines").addEventListener("click", (e) => {
  const on = !document.body.classList.contains("scanlines");
  scanlines(on);
  localStorage.setItem(LINES, on ? "on" : "off");
  e.currentTarget.blur();
});
new ResizeObserver(([{ contentRect: r }]) => {
  const dots = devicePixelRatio || 1;
  const row = Math.max(2, Math.round((Math.min(r.height, (r.width * 270) / 480) / 270) * dots));
  $("game").style.setProperty("--row", `${row / dots}px`);
  $("game").style.setProperty("--dark", `${Math.max(1, Math.round(row / 3)) / dots}px`);
}).observe($("game"));
// (Space would press a button clicked before)
$("mg-stage-quit").addEventListener("click", (e) => e.currentTarget.blur());
await game.start({
  container: $("game"),
  sdk: { host, end, ui: { mountHUD: (html) => ($("mg-stage-hud").innerHTML = html) } },
});
