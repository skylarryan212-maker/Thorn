import {run} from "./thorn.mjs";

async function asset(path) {
  const response = await fetch(path);
  if (!response.ok) throw new Error("Missing viewer asset: " + path);
  return response.arrayBuffer();
}

self.onmessage = async ({data: file}) => {
  try {
    if (file && file.size > 1048576) throw new Error("Choose a CSV of at most 1 MiB.");
    const bytes = file ? await file.arrayBuffer() : await asset("./sample.csv");
    let input;
    try {
      input = new TextDecoder("utf-8", {fatal: true}).decode(bytes);
    } catch {
      throw new Error("Save this file as UTF-8 CSV.");
    }
    const module = await WebAssembly.compile(await asset("./lap_viewer.wasm"));
    const result = await run(module, input);
    if (result.status) throw new Error(result.stderr || "Lap engine failed.");
    self.postMessage(JSON.parse(result.stdout));
  } catch (error) {
    self.postMessage({error: error.message});
  }
};
