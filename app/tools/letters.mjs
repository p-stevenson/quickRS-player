// node letters.mjs PORT OUT.png : how the string letters and fret numbers sit on their strings, from the drawn pixels
import { writeFileSync } from "node:fs";
const [port, out] = process.argv.slice(2);
const page = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page");
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => (ws.onopen = r));
let id = 0; const waiting = new Map();
ws.onmessage = (e) => { const m = JSON.parse(e.data); waiting.get(m.id)?.(m.result ?? m.error); };
const send = (method, params = {}) => new Promise((r) => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
const run = async (f, ...a) => { const r = await send("Runtime.evaluate", { expression: `(${f})(...${JSON.stringify(a)})`, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw new Error(JSON.stringify(r.exceptionDetails)); return r.result.value; };
const shot = async () => (await send("Page.captureScreenshot", { format: "png" })).data;
const look = async (data) => run(async (data) => {
  const img = new Image(); img.src = `data:image/png;base64,${data}`; await img.decode();
  const c = document.createElement("canvas"); c.width = img.width; c.height = img.height;
  const g = c.getContext("2d", { willReadFrequently: true }); g.drawImage(img, 0, 0);
  const k = img.width / innerWidth, svg = document.querySelectorAll("#rows svg")[0], box = svg.getBoundingClientRect();
  const lum = (x, y) => { const d = g.getImageData(x, y, 1, 1).data; return d[0] * .3 + d[1] * .59 + d[2] * .11; };
  const bg = lum(Math.round((box.left + 22) * k), Math.round((box.top + 4) * k)), res = [];
  const lines = [...svg.querySelectorAll("line:not(.bar)")], letters = [...svg.querySelectorAll("text.string")];
  lines.forEach((l, i) => {
    const y = (l.getBoundingClientRect().top + l.getBoundingClientRect().bottom) / 2 * k, t = letters[i].getBoundingClientRect();
    const rows = []; let lineRow = [];
    for (let r = Math.round(y - 8 * k); r <= Math.round(y + 8 * k); r++) {
      let m = 0; for (let x = Math.floor(t.left * k) - 1; x <= Math.ceil(t.right * k) + 1; x++) m = Math.max(m, Math.abs(lum(x, r) - bg));
      if (m > 6) rows.push(`${r}:${Math.round(m)}`);
      if (Math.abs(lum(Math.round((box.left + 34) * k), r) - lum(Math.round((box.left + 34) * k), Math.round(y - 6 * k))) > 6) lineRow.push(r);
    }
    res.push(`${letters[i].textContent} baseline ${letters[i].getAttribute("y")} line row ${lineRow} | letter rows ${rows.join(" ")}`);
  });
  return { dpr: devicePixelRatio, k, top: box.top, tab: document.getElementById("tab").getBoundingClientRect().top, res };
}, data);
const base = await shot(); writeFileSync(out, Buffer.from(base, "base64"));
console.log("as built", JSON.stringify(await look(base), null, 1));
for (const css of ["#rows text.string{font-size:12px}", "#rows text.string{font-size:13px}", "#rows text.string{font-size:14px}", "#rows text.string{text-rendering:geometricPrecision}"]) {
  await run((css) => { let s = document.getElementById("try"); if (!s) { s = document.createElement("style"); s.id = "try"; document.head.append(s); } s.textContent = css; }, css);
  await new Promise((r) => setTimeout(r, 300));
  console.log(css, JSON.stringify((await look(await shot())).res, null, 1));
}
ws.close();
