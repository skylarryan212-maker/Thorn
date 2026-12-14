import {Command, LocalSlot, readData, readFile} from "./bindings.js";

type Action = {type: "restore" | "offline"}
  | {type: "edit"; target: string; window: string}
  | {type: "load"; csv: string}
  | {type: "observe"; body: string};
type Input = {state: string | null; feed: string; event: Action};
type Row = [lap: number, time: string, delta: string, milliseconds: number];
type Board = {
  version: 1 | 2; state: string; feed: string; source: string;
  latest: string; best: string; average: string; count: number;
  target: number; window: number; rows: Row[];
};

function decode(raw: unknown): Board {
  // Validate the host protocol, not the lap data: Thorn already did that.
  if (raw && typeof raw === "object") {
    if ("error" in raw && typeof raw.error === "string") throw new Error(raw.error);
    const b = raw as Partial<Board>;
    if ((b.version === 1 || b.version === 2)
        && [b.state, b.feed, b.source, b.latest, b.best, b.average].every(x => typeof x === "string")
        && [b.target, b.window, b.count].every(Number.isSafeInteger)
        && Array.isArray(b.rows) && b.rows.length <= 256
        && b.rows.every(row => Array.isArray(row) && row.length === 4
          && Number.isSafeInteger(row[0]) && typeof row[1] === "string"
          && typeof row[2] === "string" && Number.isSafeInteger(row[3]))) return b as Board;
  }
  throw new Error("Incompatible dashboard response. Reload the page.");
}

const command = new Command<Input, Board>(new URL("./worker.js", import.meta.url), decode);
const slot = new LocalSlot("thorn.relay.recording", 8192);
const get = (id: string) => document.getElementById(id)!;
const target = get("target") as HTMLInputElement;
const span = get("span") as HTMLInputElement;
const file = get("file") as HTMLInputElement;
const toggle = get("toggle") as HTMLButtonElement;
let board: Board;
let saved: string | null = null;
let writable = false;
let stream: AbortController | undefined;

function render(next: Board, settings: boolean): void {
  board = next;
  if (settings) {
    target.value = String(board.target);
    span.value = String(board.window);
    span.readOnly = board.version === 1;
  }
  get("source").textContent = board.source;
  get("total").textContent = String(board.rows.length);
  get("count").textContent = String(board.count);
  get("goal").textContent = String(board.target);
  for (const key of ["latest", "best", "average"] as const) get(key).textContent = board[key];
  const history = board.rows.slice(0, 24).reverse();
  const range = history.map(row => row[3]);
  const fastest = Math.min(...range);
  const slowest = Math.max(...range);
  get("trace").replaceChildren(...history.map(([lap, time, , delta]) => {
    const bar = document.createElement("i");
    bar.className = delta > 0 ? "slow" : "quick";
    bar.title = "Lap " + lap + " · " + time;
    bar.style.height = (slowest === fastest ? 100 : 22 + 78 * (slowest - delta) / (slowest - fastest)) + "%";
    return bar;
  }));
  get("rows").replaceChildren(...board.rows.map(([lap, time, gap, delta]) => {
    const row = document.createElement("tr");
    for (const value of [lap, time, gap, delta <= 0 ? "On pace" : "Over"]) {
      const cell = row.insertCell();
      cell.textContent = String(value);
    }
    row.className = delta <= 0 ? "quick" : "slow";
    return row;
  }));
  get("empty").hidden = board.rows.length !== 0;
}

function error(reason: unknown): void {
  get("error").textContent = reason instanceof Error ? reason.message : "Action failed.";
}

// Keep one command in flight. A late observation cannot undo a more recent
// file choice, settings change, or a switch back to the offline recording.
let queue = Promise.resolve();
function enqueue(action: () => Promise<void>): Promise<void> {
  queue = queue.then(action).catch(error);
  return queue;
}

function stop(): void {
  stream?.abort();
  stream = undefined;
  toggle.textContent = "Connect live";
  toggle.setAttribute("aria-pressed", "false");
  get("signal").textContent = "Offline";
  get("signal").dataset.mode = "local";
}

async function update(event: Action): Promise<void> {
  const next = await command.send({state: board.state, feed: board.feed, event});
  if (event.type === "load" || event.type === "edit") {
    if (writable) slot.write(saved, next.state);
    saved = next.state;
    get("notice").textContent = writable ? "Saved on this device." : "Preview only. Not saved.";
  }
  if (event.type === "load" || event.type === "offline") stop();
  render(next, event.type === "edit");
  get("error").textContent = "";
}

async function poll(signal: AbortSignal): Promise<void> {
  try {
    const body = await readData("./v2/latest", AbortSignal.any([signal, AbortSignal.timeout(3000)]), 256);
    if (signal.aborted) return;
    await enqueue(async () => {
      if (signal.aborted) return;
      try {
        const next = await command.send({
          state: board.state, feed: board.feed, event: {type: "observe", body}
        });
        if (signal.aborted) return;
        render(next, false);
        get("signal").textContent = "Live";
        get("signal").dataset.mode = "live";
      } catch {
        if (!signal.aborted) disconnected("Invalid response");
      }
    });
  } catch {
    if (!signal.aborted) disconnected("Connection lost");
  } finally {
    if (!signal.aborted) window.setTimeout(() => {
      if (!signal.aborted) void poll(signal);
    }, 1500);
  }
}

function disconnected(reason: string): void {
  get("signal").textContent = reason + " · retrying";
  get("signal").dataset.mode = "stale";
}

async function start(): Promise<void> {
  let initial: Board;
  try {
    saved = slot.read();
    initial = await command.send({state: saved, feed: "", event: {type: "restore"}});
    writable = true;
  } catch {
    get("readonly").hidden = false;
    initial = await command.send({state: null, feed: "", event: {type: "restore"}});
  }
  render(initial, true);
  get("settings").addEventListener("submit", e => {
    e.preventDefault();
    const edit = {type: "edit", target: target.value, window: span.value} as const;
    void enqueue(() => update(edit));
  });
  get("open").addEventListener("click", () => file.click());
  file.addEventListener("change", () => {
    const selection = file.files?.[0];
    file.value = "";
    if (selection) void enqueue(async () => update({type: "load", csv: await readFile(selection, 8192)}));
  });
  toggle.addEventListener("click", () => {
    // Keep the visible intent even if a pending import turns the feed off
    // first. Stop reading now; the ordered action will restore the recording.
    const connect = !stream;
    stream?.abort();
    void enqueue(async () => {
      if (!connect) {
        if (stream) await update({type: "offline"});
        return;
      }
      if (stream) return;
      stream = new AbortController();
      toggle.textContent = "Back to offline";
      toggle.setAttribute("aria-pressed", "true");
      get("signal").textContent = "Connecting";
      // Poll results join the queue; never await the poll from inside it.
      void poll(stream.signal);
    });
  });
  for (const element of document.querySelectorAll<HTMLButtonElement>("button")) element.disabled = false;
  target.disabled = span.disabled = false;
  get("notice").textContent = "Offline recording stays here. Live laps are temporary.";
}

start().catch(error);
