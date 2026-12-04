import {readFileSync, writeFileSync} from "node:fs";
import {join} from "node:path";
import {comparePng, cropPng, decodePng, encodePng} from "../bhoo-png-diff.mjs";

const [folder] = process.argv.slice(2);
const metadata = JSON.parse(readFileSync(join(folder, "cases.json")));
const {size, steps, cases} = metadata;
const reference = readFileSync(join(folder, "waydroid.png"));
const bhoo = readFileSync(join(folder, "bhoo.png"));
const android = decodePng(reference);
const width = cases.length * size;
const height = size * steps;
const isMarker = (offset) => {
    const [red, green, blue] = android.rgba.subarray(offset, offset + 3);
    return red > 230 && green < 40 && blue > 190;
};
const markers = [];
for (let offset = 0; offset < android.rgba.length; offset += 4) {
    if (isMarker(offset)) markers.push(offset / 4);
}
if (!markers.length) throw Error("Waydroid capture is missing the reference marker");
const x = markers.reduce((left, point) => Math.min(left, point % android.width), android.width);
const y = Math.floor(markers[0] / android.width);
const border = 4;
for (const [px, py] of [[x, y], [x + width + border * 2 - 1, y + height + border * 2 - 1]]) {
    if (!isMarker((py * android.width + px) * 4)) {
        throw Error("Waydroid atlas was clipped or scaled. Capture it at 1:1.");
    }
}
const referenceAtlas = cropPng(reference, x + border, y + border, width, height);
writeFileSync(join(folder, "android-frames.png"), referenceAtlas);
const heatmap = Buffer.alloc(width * height * 4);
const maxChangedPixels = Math.floor(size * size * 0.0075);
const stats = cases.map((name, col) => {
    for (const atlas of [referenceAtlas, bhoo]) {
        const first = cropPng(atlas, col * size, 0, size, size);
        const last = cropPng(atlas, col * size, height - size, size, size);
        if (!comparePng(first, last).changedPixels) throw Error(`No rendered endpoint motion in ${name}`);
    }
    const frames = Array.from({length: steps}, (_, row) => {
        const bounds = [col * size, row * size, size, size];
        const fromAndroid = cropPng(referenceAtlas, ...bounds);
        const fromBhoo = cropPng(bhoo, ...bounds);
        const {png, ...metrics} = comparePng(fromAndroid, fromBhoo, 16);
        const pixels = decodePng(png).rgba;
        for (let line = 0; line < size; line++) {
            const destination = ((row * size + line) * width + col * size) * 4;
            pixels.copy(heatmap, destination, line * size * 4, (line + 1) * size * 4);
        }
        return {progress: row / (steps - 1), changedPixels: metrics.changedPixels,
                meanAbsChannelDelta: metrics.meanAbsChannelDelta};
    });
    const outsideTolerance = frames.filter(frame => frame.changedPixels > maxChangedPixels).length;
    return {name, outsideTolerance, worst: Math.max(...frames.map(frame => frame.changedPixels)), frames};
});
const diff = encodePng(width, height, heatmap);
writeFileSync(join(folder, "diff.png"), diff);
const report = {maxChangedPixels, stats};
writeFileSync(join(folder, "results.json"), JSON.stringify(report, null, 2) + "\n");
const artifacts = [["android", referenceAtlas], ["bhoo", bhoo], ["diff", diff]]
    .map(([id, png]) => [id, `data:image/png;base64,${png.toString("base64")}`]);
const viewer = readFileSync(new URL("./viewer.html", import.meta.url), "utf8");
writeFileSync(join(folder, "comparison.html"),
    viewer.replace("/* INSERT_REPORT_DATA */", () => JSON.stringify({metadata, report, artifacts})));
console.table(stats.map(({name, outsideTolerance, worst}) => ({name, outsideTolerance, worst})));
if (stats.some(test => test.outsideTolerance)) process.exitCode = 1;
