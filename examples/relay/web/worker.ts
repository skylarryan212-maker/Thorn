import {run} from "./thorn.mjs";
import type {Reply} from "./bindings.js";

async function compile(): Promise<WebAssembly.Module> {
  const response = await fetch("./relay.wasm", {mode: "same-origin", redirect: "error"});
  if (!response.ok) throw new Error("Missing relay.wasm");
  return WebAssembly.compile(await response.arrayBuffer());
}

const module = compile();
self.onmessage = async ({data}: MessageEvent<string>) => {
  let reply: Reply;
  try {
    const result = await run(await module, data);
    reply = result.status ? {ok: false} : {ok: true, stdout: result.stdout};
  } catch {
    reply = {ok: false};
  }
  self.postMessage(reply);
};
