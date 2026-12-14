import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {join} from "node:path";
import {pathToFileURL} from "node:url";

const folder = process.argv[2];
const {run} = await import(pathToFileURL(join(folder, "thorn.mjs")));
const module = await WebAssembly.compile(readFileSync(join(folder, "relay.wasm")));
const pairs = JSON.parse(readFileSync(0, "utf8"));
for (const [input, expected] of pairs) {
  const output = await run(module, input);
  assert.equal(output.status, 0);
  assert.equal(output.stderr, "");
  assert.deepEqual(JSON.parse(output.stdout), expected);
}
console.log(pairs.length, "native/WebAssembly pairs matched");
