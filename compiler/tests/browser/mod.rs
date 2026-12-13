use super::{fs, Command, Scratch};

#[test]
fn refuses_files_and_host_imports_before_linking() {
    let d = Scratch::project();
    for (program, reason) in [
        ("print(read(\"data.csv\")?)\n", "no filesystem"),
        ("write(\"report\",stdin)?\n", "no filesystem"),
        ("use std.time\nprint(time.unix_ms()?)\n", "OS services"),
        ("use std.tasks\nprint(tasks.worker())\n", "OS services"),
        (
            "use std.files\nprint(files.text(\"data.csv\")?)\n",
            "no filesystem",
        ),
    ] {
        d.write("src/main.th", program);
        d.ok(&["check"]);
        let result = d.invoke(&["build", "--web"]);
        assert!(!result.status.success());
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(reason),
            "{result:?}"
        );
        assert!(!d.0.join("target/race_day.wasm").exists());
    }
}

#[test]
#[ignore = "requires the optional Zig SDK and Node.js"]
fn run_the_generated_browser_command() {
    let d = Scratch::project();
    d.write(
        "src/main.th",
        "if args.len==0:panic(\"missing name\")\nprint(args[0])\nprint(stdin)\n",
    );
    d.ok(&["build", "--web"]);
    let bytes = fs::read(d.0.join("target/race_day.wasm")).unwrap();
    assert!(bytes.starts_with(b"\0asm"));
    assert!(!String::from_utf8_lossy(&bytes).contains("thorn projects "));
    d.write(
        "smoke.mjs",
        r#"
import {readFileSync} from "node:fs";
import assert from "node:assert/strict";
import {run} from "./target/thorn.mjs";
const module = await WebAssembly.compile(readFileSync("target/race_day.wasm"));
for (const s of ["", "Δ".repeat(160000), "A\u0000B"]) {
  const result = await run(module, s, ["Véga"]);
  assert.deepEqual(result, {status: 0, stdout: "Véga\n" + s + "\n", stderr: ""});
}
// Snapshot input before the first await, including Buffer views which alias on slice().
const bytes = Buffer.from("α");
const earlier = run(module, bytes, ["first"]);
bytes.set(Buffer.from("β"));
const later = run(module, bytes, ["second"]);
assert.equal((await earlier).stdout, "first\nα\n");
assert.equal((await later).stdout, "second\nβ\n");
await assert.rejects(run(module, new Uint8Array([255]), ["test"]), TypeError);
const panic = await run(module);
assert.equal(panic.status, 101);
assert.match(panic.stderr, /src\/main\.th:1.*missing name/s);
await assert.rejects(run(module, "", ["a\0b"]), /Invalid argument/);
"#,
    );
    let result = Command::new("node")
        .arg("smoke.mjs")
        .current_dir(&d.0)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
}
