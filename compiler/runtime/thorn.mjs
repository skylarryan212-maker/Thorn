// The WASI preview 1 subset used by Thorn commands. No filesystem, network,
// environment or clock. Cache the compiled module, not an instance's mutable state.
const utf8 = new TextEncoder();
const MAX_OUTPUT = 16 * 1024 * 1024;
const BADF = 8;
const SPIPE = 70;

export async function run(module, input = "", args = []) {
  // Take a snapshot before instantiation yields. A caller may reuse its buffer
  // immediately, and Buffer.slice() would only make another view of that data.
  let stdin;
  if (typeof input === "string") {
    stdin = utf8.encode(input);
  } else {
    if (!(input instanceof Uint8Array)) throw new TypeError("Expected text or Uint8Array");
    stdin = new Uint8Array(input);
    new TextDecoder("utf-8", {fatal: true}).decode(stdin);
  }
  const argv = ["thorn", ...args].map(value => {
    if (typeof value !== "string" || value.includes("\0")) throw new TypeError("Invalid argument");
    return utf8.encode(value + "\0");
  });
  const output = [null, [], []];
  const exit = {};
  let memory, cursor = 0, size = 0, status = 0;
  // memory.grow can detach views between calls, so borrow only for one syscall.
  const view = () => new DataView(memory.buffer);
  const wasi = {
    args_sizes_get(count, length) {
      const data = view();
      data.setUint32(count, argv.length, true);
      data.setUint32(length, argv.reduce((n, v) => n + v.length, 0), true);
      return 0;
    },
    args_get(table, dest) {
      const data = view();
      for (const value of argv) {
        data.setUint32(table, dest, true);
        new Uint8Array(memory.buffer, dest, value.length).set(value);
        table += 4;
        dest += value.length;
      }
      return 0;
    },
    fd_fdstat_get(fd, dest) {
      if (fd < 0 || fd > 2) return BADF;
      const stat = new Uint8Array(memory.buffer, dest, 24);
      stat.fill(0);
      stat[0] = 2; // character device
      stat[8] = fd === 0 ? 2 : 64; // FD_READ / FD_WRITE
      return 0;
    },
    fd_seek() { return SPIPE; },
    fd_close(fd) { return fd >= 0 && fd <= 2 ? 0 : BADF; },
    fd_read(fd, iovs, count, dest) {
      if (fd !== 0) return BADF;
      const data = view();
      const start = cursor;
      for (let i = 0; i < count && cursor < stdin.length; i++, iovs += 8) {
        const ptr = data.getUint32(iovs, true);
        const n = Math.min(data.getUint32(iovs + 4, true), stdin.length - cursor);
        new Uint8Array(memory.buffer, ptr, n).set(stdin.subarray(cursor, cursor + n));
        cursor += n;
      }
      data.setUint32(dest, cursor - start, true);
      return 0;
    },
    fd_write(fd, iovs, count, dest) {
      if (fd !== 1 && fd !== 2) return BADF;
      const data = view();
      const start = size;
      for (let i = 0; i < count; i++, iovs += 8) {
        const ptr = data.getUint32(iovs, true);
        const n = data.getUint32(iovs + 4, true);
        size += n;
        if (size > MAX_OUTPUT) throw new RangeError("Thorn output exceeded 16 MiB");
        if (n) output[fd].push(new Uint8Array(memory.buffer, ptr, n).slice());
      }
      data.setUint32(dest, size - start, true);
      return 0;
    },
    proc_exit(code) { status = code; throw exit; },
  };
  const instance = await WebAssembly.instantiate(module, {wasi_snapshot_preview1: wasi});
  memory = instance.exports.memory;
  try {
    instance.exports._start();
  } catch (error) {
    if (error !== exit) throw error;
  }
  const text = chunks => {
    const decoder = new TextDecoder("utf-8", {ignoreBOM: true});
    return chunks.map(chunk => decoder.decode(chunk, {stream: true})).join("") + decoder.decode();
  };
  return {status, stdout: text(output[1]), stderr: text(output[2])};
}
