// Narrow browser adapters for a Thorn text command. No DOM, network or
// storage capability is passed into the WebAssembly instance itself.
const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", {fatal: true});

function bounded(text: string, limit: number): string {
  if (text.length > limit || encoder.encode(text).length > limit) {
    throw new Error("Data exceeds the local size limit.");
  }
  return text;
}

export class LocalSlot {
  constructor(private readonly key: string, private readonly limit: number) {}

  read(): string | null {
    const text = localStorage.getItem(this.key);
    return text === null ? null : bounded(text, this.limit);
  }

  write(previous: string | null, text: string): void {
    if (this.read() !== previous) {
      throw new Error("Another tab changed the recording. Reload before saving.");
    }
    try {
      localStorage.setItem(this.key, bounded(text, this.limit));
    } catch {
      throw new Error("Could not save locally. The previous recording is unchanged.");
    }
  }
}

export async function readFile(file: File, limit: number): Promise<string> {
  if (file.size > limit) throw new Error("Choose a file of at most 8 KiB.");
  try {
    return decoder.decode(await file.arrayBuffer());
  } catch {
    throw new Error("Could not read the recording as UTF-8.");
  }
}

// A single small response, never an open-ended download. The loopback
// host sets the exact byte length. Abort the body as well as the request.
export async function readData(path: string, signal: AbortSignal, limit: number): Promise<string> {
  const response = await fetch(path, {
    cache: "no-store", credentials: "omit", redirect: "error", mode: "same-origin", signal
  });
  if (!response.ok || !response.body) throw new Error("Paddock unavailable.");
  const reader = response.body.getReader();
  const bytes = new Uint8Array(limit);
  let cursor = 0;
  try {
    while (true) {
      const {done, value} = await reader.read();
      if (done) break;
      if (value.length > limit - cursor) throw new Error("Response too large.");
      bytes.set(value, cursor);
      cursor += value.length;
    }
  } finally {
    await reader.cancel();
  }
  return decoder.decode(bytes.subarray(0, cursor));
}

export type Reply = {ok: true; stdout: string} | {ok: false};

// The caller serializes events. One worker owns a compiled module, never
// a mutable instance. Failure or timeout permits a fresh worker on retry.
export class Command<Input, View> {
  private worker?: Worker;
  private pending = false;

  constructor(private readonly source: URL, private readonly decode: (raw: unknown) => View) {}

  async send(input: Input): Promise<View> {
    if (this.pending) throw new Error("Another command is still running.");
    const message = bounded(JSON.stringify(input), 32768);
    const worker = this.worker ??= new Worker(this.source, {type: "module"});
    this.pending = true;
    try {
      const reply = await new Promise<string>((resolve, reject) => {
        const fail = () => {
          window.clearTimeout(timer);
          worker.terminate();
          this.worker = undefined;
          reject(new Error("Telemetry engine unavailable. Try again."));
        };
        const timer = window.setTimeout(fail, 8000);
        worker.onmessage = ({data}: MessageEvent<Reply>) => {
          if (!data.ok) return fail();
          window.clearTimeout(timer);
          resolve(data.stdout);
        };
        worker.onerror = worker.onmessageerror = fail;
        worker.postMessage(message);
      });
      return this.decode(JSON.parse(reply));
    } finally {
      this.pending = false;
    }
  }
}
