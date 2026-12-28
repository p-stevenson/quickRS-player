// How crowded four bars to a row get: node tools/crowded.mjs <the file charts_of_a_folder wrote> [tab width in px]
import { createReadStream } from "node:fs";
import { createInterface } from "node:readline";
import { Layout, SIZES, squeeze } from "../ui/layout.js";

const [file, width = "1184"] = process.argv.slice(2);
const px = SIZES.medium.digits;
const all = { bars: 0, narrowed: 0, tight: 0, worst: [] };
// (line by line: a whole library is more than one string can hold)
for await (const line of createInterface({ input: createReadStream(file) })) {
  const chart = JSON.parse(line);
  const layout = new Layout(chart, Number(width));
  const byBar = layout.bars.map(() => []);
  // (Inter at weight 650: a character is about 0.64 of its size wide)
  for (const n of chart.notes) byBar[layout.barIndex(n.t)].push(n);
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
