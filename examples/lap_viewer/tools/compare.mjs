// End-to-end differential: the *actual* command and browser bridge, not two JS parsers.
import {readFileSync} from "node:fs";
import {execFileSync} from "node:child_process";
import {fileURLToPath} from "node:url";
import assert from "node:assert/strict";
import {run} from "../target/thorn.mjs";

const asset = name => fileURLToPath(new URL("../" + name, import.meta.url));
const wasm = readFileSync(asset("target/lap_viewer.wasm"));
const module = await WebAssembly.compile(wasm);
const native = asset(process.platform === "win32" ? "target/lap_viewer.exe" : "target/lap_viewer");
const cases = [
  readFileSync(asset("sample.csv"), "utf8"),
  "", "other,header\n", "car,lap,ms\n", "car,lap,ms\nX,1,1\nX,1,2\n",
  "car,lap,ms\nX,1,1\nX,2,0\n", "car,lap,ms\nX,1,1.0\n", "car,lap,ms\nX,1,86400001\n",
  "car,lap,ms\n🚗,2,71001\nA,1,71001\n", "car,lap,ms\r\nVéga,1,78901\r\n",
  "car,lap,ms\nX\0,1,1\n", "car,lap,ms\n<Arrow>,1,86400000\n",
];
for (const [cars, laps] of [[256, 256], [257, 257], [1, 10000], [256, 10000], [1, 10001]]) {
  let csv = "car,lap,ms\n";
  for (let i = 0; i < laps; i++) csv += "C" + (i % cars) + "," + (i + 1) + "," + (70000 + i) + "\n";
  cases.push(csv);
}
for (let n = 1; n <= 64; n++) {
  let csv = "car,lap,ms\n";
  for (let i = 0; i < n * 3; i++) {
    csv += ["A", "B", "Ç", "Δ", "⏱️"][(n ^ i) % 5] + "," + (i + 1) + "," + (80000 - n*i) + "\n";
  }
  cases.push(csv);
}
for (const [index, input] of cases.entries()) {
  const expected = execFileSync(native, {input, encoding: "utf8"});
  const {status, stdout, stderr} = await run(module, input);
  assert.equal(status, 0, "case " + index + ": " + stderr);
  assert.equal(stderr, "");
  assert.equal(stdout, expected, "case " + index + " differs");
  const data = JSON.parse(stdout);
  if (index === 0) assert.equal(data.cars[0].best, "1:11.425");
  if (index === 14) assert.equal(data.total, 10000);
  if ([13, 16].includes(index)) assert.ok(data.error);
}
console.log(cases.length + " native/WebAssembly output pairs matched");
