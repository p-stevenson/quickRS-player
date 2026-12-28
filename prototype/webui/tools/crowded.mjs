// How crowded four bars to a row get: node tools/crowded.mjs <the file charts_of_a_folder wrote> [tab width in px]
import { createReadStream } from "node:fs";
import { createInterface } from "node:readline";
import { Layout, SIZES, isStrummed, squeeze } from "../ui/layout.js";

const [file, width = "1184"] = process.argv.slice(2);
const px = SIZES.medium.digits;
const strummed = {}; // by part: how many have strummed bars, how many are mostly that
const all = { bars: 0, narrowed: 0, tight: 0, worst: [] };
// (line by line: a whole library is more than one string can hold)
for await (const line of createInterface({ input: createReadStream(file) })) {
  const chart = JSON.parse(line);
  const layout = new Layout(chart, Number(width));
  const byBar = layout.bars.map(() => []);
  // (Inter at weight 650: a character is about 0.64 of its size wide)
  for (const n of chart.notes) byBar[layout.barIndex(n.t)].push(n);
  const s = (strummed[chart.part] ??= { parts: 0, some: 0, most: 0 });
  const under = layout.bars.filter((b, i) => byBar[i].length && isStrummed(chart.strummed, b)).length;
  s.parts++;
  s.some += under > 0;
  s.most += under > byBar.filter((n) => n.length).length / 2;
  let tight = 0;
  let filled = 0;
  byBar.forEach((notes, i) => {
    if (!notes.length) return;
    const at = notes.map((n) => ({ x: layout.xIn(layout.bars[i], n.t), string: n.string, w: n.token.length * px * 0.64 }));
    const least = Math.min(...squeeze(at));
    filled++;
    all.narrowed += least < 0.999;
    tight += least < 0.65;
  });
  all.bars += filled;
  all.tight += tight;
  all.worst.push([tight / Math.max(1, filled), `${chart.title} (${chart.part}): ${tight} of ${filled}`]);
}
const share = (n) => `${n} (${((100 * n) / all.bars).toFixed(1)}%)`;
console.log(`${all.worst.length} parts, ${all.bars} bars with notes at ${width} px`);
console.log(`some number narrowed: ${share(all.narrowed)}; under 65% of its width: ${share(all.tight)}`);
for (const [, text] of all.worst.sort((a, b) => b[0] - a[0]).slice(0, 8)) console.log(`  ${text}`);
for (const [part, s] of Object.entries(strummed)) console.log(`${part}: ${s.some} of ${s.parts} parts have strummed bars, ${s.most} mostly`);
