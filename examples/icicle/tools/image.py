"""Build/inspect the emulator image. Never flashes or opens a device."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

from elftools.elf.elffile import ELFFile

ROOT = Path(__file__).resolve().parents[1]
FILTER = ROOT.parent / "sensor" / "filter.th"
IMAGE = (0x08000000, 0x08004000)
STATE = (0x08004000, 0x08005000)
STACK = (0x08006000, 0x08007000)
SYMBOLS = ("_start", "thorn22_hart_entry", "board_main", "thorn22_halt", "thorn_step",
           "proof_status", "proof_detail",
           "__bss_start", "__bss_end", "__stack_bottom", "__stack_top")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inspect(path, *, symbols=None, debug=False):
    with path.open("rb") as f:
        elf = ELFFile(f)
        require(elf.elfclass == 64 and elf.little_endian and elf["e_machine"] == "EM_RISCV"
                and elf["e_type"] == "ET_EXEC" and elf["e_entry"] == IMAGE[0] and elf["e_flags"] == 0,
                "not the fixed-address little-endian RV64 executable")
        parts = []
        data = []
        for part in elf.iter_segments():
            require(part["p_type"] not in {"PT_DYNAMIC", "PT_INTERP"},
                    "dynamic executable is unsupported")
            if part["p_type"] != "PT_LOAD":
                continue
            lo, flags, mem, size = [part[k] for k in
                                    ("p_vaddr", "p_flags", "p_memsz", "p_filesz")]
            wanted = {5: IMAGE, 6: STATE}.get(flags)
            require(wanted and wanted[0] <= lo < lo + mem <= wanted[1] and 0 <= size <= mem
                    and lo == part["p_paddr"], "segment outside its allowed window")
            parts.append(dict(start=lo, flags=flags, memory_bytes=mem, file_bytes=size))
            data.append((lo, part.data()))
        require([x["flags"] for x in parts] == [5, 6]
                and parts[0]["start"] == IMAGE[0]
                and parts[0]["file_bytes"] == parts[0]["memory_bytes"]
                and parts[1]["start"] == STATE[0] and parts[1]["file_bytes"] == 0,
                "expected one RX image and only zero-initialized state")
        section = elf.get_section_by_name(".stack")
        require(section and section["sh_type"] == "SHT_NOBITS" and
                section["sh_addr"] == STACK[0] and section["sh_size"] == STACK[1]-STACK[0],
                "stack must be reserved without file contents")
        tab = elf.get_section_by_name(".symtab")
        if debug:
            require(tab is not None and symbols is None, "expected the linker's debug symbol table")
            symbols = {}
            for name in SYMBOLS:
                entries = tab.get_symbol_by_name(name)
                require(entries and len(entries) == 1, f"missing/ambiguous symbol {name}")
                symbols[name] = entries[0]["st_value"]
        else:
            require(tab is None and not any(s.name.startswith(".debug") for s in elf.iter_sections()),
                    "replay ELF must be stripped; use the matching layout for symbols")
        if symbols is not None:
            check_symbols(symbols, parts)
    return parts, data, symbols


def check_symbols(syms, parts):
    require(isinstance(syms, dict) and set(syms) == set(SYMBOLS)
            and all(type(v) is int for v in syms.values()), "invalid monitor symbol map")
    require((syms["__stack_bottom"], syms["__stack_top"]) == STACK,
            "stack window moved")
    require(syms["_start"] == IMAGE[0] and syms["thorn22_hart_entry"] == IMAGE[0]+4,
            "entry/hart boundary moved")
    bss_start, bss_end = syms["__bss_start"], syms["__bss_end"]
    require(bss_start == STATE[0] and bss_end == bss_start+parts[1]["memory_bytes"]
            and bss_start % 8 == bss_end % 8 == 0
            and all(bss_start <= syms[s] <= bss_end-8 and syms[s] % 8 == 0
                    for s in ("proof_status", "proof_detail"))
            and syms["proof_status"] != syms["proof_detail"], "diagnostics not in zeroed state")
    require(all(IMAGE[0] <= syms[s] < IMAGE[0]+parts[0]["file_bytes"] and syms[s] % 4 == 0
                for s in ("thorn22_halt", "board_main", "thorn_step")), "entry outside loaded code")


def monitor(image, layout):
    with layout.open("rb") as f:
        raw = f.read(4097)
    require(0 < len(raw) <= 4096, "invalid monitor layout size")
    report = json.loads(raw)
    require(report["elf_sha256"] == digest(image), "monitor layout is not for this ELF")
    return inspect(image, symbols=report["symbols"])


def build(thorn, output, zig=None):
    output = output.resolve()
    output.mkdir()
    cc = [str(zig.resolve())] if zig else [sys.executable, "-m", "ziglang"]
    env = dict(os.environ, LC_ALL="C", SOURCE_DATE_EPOCH="0",
               ZIG_GLOBAL_CACHE_DIR=str(output / ".global-cache"),
               ZIG_LOCAL_CACHE_DIR=str(output / ".local-cache"))
    version = subprocess.check_output([*cc, "version"], env=env, timeout=20, text=True).strip()
    require(version == "0.14.1", f"expected Zig 0.14.1, got {version}")
    step = output / "step.c"
    step.write_bytes(subprocess.check_output(
        [str(thorn.resolve()), "emit-c", "--target", "rv64im", str(FILTER)],
        env=env, timeout=60))
    target = output / "icicle.elf"
    debug_image = output / "icicle-debug.elf"
    subprocess.run(
        [*cc, "cc", "-target", "riscv64-freestanding-none", "-mcpu=generic_rv64+m+zicsr",
         "-mabi=lp64", "-Os", "-g", "-nostdlib", "-ffreestanding", "-fno-builtin",
         "-fno-stack-protector", "-fno-unwind-tables", "-fno-asynchronous-unwind-tables",
         "-fno-pic", "-fno-pie", "-mno-relax", "-Wl,--build-id=none",
         "-Wall", "-Wextra", "-Werror", "-Wno-unused-function",
         "-Wl,-T," + str(ROOT / "layout.ld"), str(ROOT / "start.S"), str(ROOT / "board.c"),
         str(step), "-o", str(debug_image)],
        cwd=output, env=env, timeout=120, check=True)
    # Extract just the monitor symbols. Even after removing DWARF, anonymous
    # local assembler symbols can vary between clean links, so strip the
    # whole table from the boot image and bind layout.json to the result.
    debug_parts, debug_payload, syms = inspect(debug_image, debug=True)
    subprocess.run([*cc, "objcopy", "--strip-all", str(debug_image), str(target)],
                   cwd=output, env=env, timeout=30, check=True)
    parts, payload, _ = inspect(target, symbols=syms)
    require((parts, payload) == (debug_parts, debug_payload), "stripping changed loaded bytes")
    report = {
        "abi": "rv64im+zicsr LP64 M-mode icicle emulator",
        "zig": version,
        "elf_sha256": digest(target),
        "elf_bytes": target.stat().st_size,
        "rx_payload_sha256": hashlib.sha256(payload[0][1]).hexdigest(),
        "generated_c_sha256": digest(step),
        "segments": parts,
        "image_window_bytes": IMAGE[1]-IMAGE[0],
        "state_window_bytes": STATE[1]-STATE[0],
        "stack_window_bytes": STACK[1]-STACK[0],
        "symbols": syms,
    }
    with (output / "layout.json").open("x", encoding="utf-8", newline="\n") as f:
        json.dump(report, f, indent=2, sort_keys=True)
        f.write("\n")
    return target, report


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--thorn", type=Path, required=True)
    args.add_argument("--out", type=Path, required=True, help="new directory, never a serial device")
    args.add_argument("--zig", type=Path)
    opts = args.parse_args()
    path, proof = build(opts.thorn, opts.out, opts.zig)
    print(path)
    print(json.dumps(proof, sort_keys=True))
