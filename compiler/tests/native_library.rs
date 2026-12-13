//! Native compiler only. The independent Linux bootstrap compiler does not
//! implement this opt-in artifact type. Use an actual CLI in clean directories.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};
use thorn::driver::CCompiler;

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}

fn run(cmd: &mut Command) -> Output {
    let output = cmd.output().unwrap();
    assert!(output.status.success(), "{cmd:?}: {output:?}");
    output
}

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let dir = std::env::temp_dir().join(format!(
                "thorn lib {} {}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
    }
    fn library() -> Self {
        let d = Self::new();
        d.write(
            "thorn.toml",
            "[package]\nname=\"echo\"\nversion=\"1.0.0\"\nedition=\"v1\"\nnative=\"library-v1\"\n",
        );
        d
    }
    fn write(&self, name: &str, source: &str) {
        let dest = self.0.join(name);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::write(dest, source).unwrap();
    }
    fn cli(&self, command: &str) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_thorn"));
        cmd.current_dir(&self.0).arg(command);
        cmd
    }
    fn cc(&self) -> Command {
        let cc = CCompiler::find().unwrap();
        let mut cmd = Command::new(&cc.argv[0]);
        cmd.args(&cc.argv[1..]).current_dir(&self.0);
        cmd
    }
    fn host(&self, name: &str, source: &str, library: &str) -> Command {
        self.write(name, source);
        // No dependency on C++ standard library linkage; compile an
        // ordinary C++ client using the platform's matching frontend.
        let mut compile = self.cc();
        if name.ends_with(".cpp") {
            compile.args(["-std=c++17", "-fno-exceptions", "-fno-rtti"]);
        } else {
            compile.arg("-std=c11");
        }
        run(compile.args(["-I.", "-c", name, "-o", "client.o"]));
        let mut link = self.cc();
        link.args(["client.o", library, "-o", "consumer.exe"]);
        if !cfg!(windows) {
            link.arg("-lm");
        }
        run(&mut link);
        Command::new(self.0.join("consumer.exe"))
    }
    fn install(&self, name: &str) -> Self {
        let host = Self::new();
        for ext in ["a", "h"] {
            let file = format!("{name}_v1.{ext}");
            fs::copy(self.0.join("target").join(&file), host.0.join(file)).unwrap();
        }
        host
    }
}

fn lines(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec())
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn telemetry_from_clean_hosts() {
    let d = Scratch::new();
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/telemetry");
    for file in [
        "thorn.toml",
        "src/lib.th",
        "tests/basic.th",
        "native/bridge.abi",
        "native/bridge.c",
        "native/lapdecode.h",
    ] {
        d.write(file, &fs::read_to_string(sample.join(file)).unwrap());
    }
    let check = run(d.cli("check").env("THORN_CC", "missing"));
    assert_eq!(lines(&check.stdout), "checked: lib.fastest, lib.report\n");
    run(&mut d.cli("build"));
    run(&mut d.cli("test"));
    let host = d.install("telemetry");
    let h = fs::read_to_string(host.0.join("telemetry_v1.h")).unwrap();
    assert!(h.contains("TH_TELEMETRY_V1_PACKAGE_VERSION \"1.0.0\""));
    assert!(!d.cli("pack").output().unwrap().status.success());
    assert!(!h.contains("th_user") && !h.contains("ThornResult") && !h.contains("decode("));
    // The embedded Thorn source map must stay project-relative. Native C
    // debug info or sanitizers may independently record their source paths.
    let source = d.0.join("src").join("lib.th");
    let path = source.to_string_lossy();
    let a = fs::read(host.0.join("telemetry_v1.a")).unwrap();
    assert!(!a.windows(path.len()).any(|w| w == path.as_bytes()));
    let report = host.host(
        "report.c",
        include_str!("../../examples/telemetry/consumers/report.c"),
        "telemetry_v1.a",
    );
    // Independently calculate the expected result for small and maximum-sized packets.
    for n in [1, 2, 3, 17, 127, 256] {
        let times = (0..n)
            .map(|i| 10000 + (i * 383_623 + 81357) % 1190001)
            .collect::<Vec<i64>>();
        let encoded = times.iter().map(|t| format!("{t:06x}")).collect::<String>();
        let json = format!(
            "{{\"laps\":{n},\"best_ms\":{},\"mean_ms\":{}}}\n",
            times.iter().min().unwrap(),
            times.iter().sum::<i64>() / n
        );
        let mut cmd = Command::new(report.get_program());
        assert_eq!(lines(&run(cmd.arg(format!("L1:{encoded}"))).stdout), json);
    }
    for (input, expected) in [
        ("L1:", "invalid L1 packet"),
        ("L1:000000", "lap outside 10000..1200000 ms"),
        ("L1:FFFFFF", "lap outside 10000..1200000 ms"),
        ("L1:01?701", "invalid L1 packet"),
        ("L1:01170", "invalid L1 packet"),
        (&format!("L1:{}", "011701".repeat(257)), "invalid L1 packet"),
    ] {
        let result = Command::new(report.get_program())
            .arg(input)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(3));
        assert_eq!(lines(&result.stderr), format!("{expected}\n"));
        assert!(result.stdout.is_empty());
    }
    let host = d.install("telemetry");
    let mut pace = host.host(
        "pace.cpp",
        include_str!("../../examples/telemetry/consumers/pace.cpp"),
        "telemetry_v1.a",
    );
    let mut child = pace
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"L1:011CC3\nL1:011701\0more\nL1:011701\r\nL1:011CC3\nL1:011170")
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert_eq!(lines(&result.stderr), "invalid L1 packet\n");
    assert_eq!(lines(&result.stdout), "1:12.899\n1:11.425\n1:10.000\n");
    let mut cycles = host.host(
        "life.c",
        include_str!("fixtures/library_lifecycle.c"),
        "telemetry_v1.a",
    );
    run(&mut cycles);
}

#[test]
fn pure_library_owns_inputs_outputs_and_literals() {
    let d = Scratch::library();
    d.write(
        "src/lib.th",
        r#"copy(s:str):str!str=s
append(s:str):str!str=
 s+="!"
 s
zero(s:str):str!str=""
_ascii(s)=s
"#,
    );
    run(&mut d.cli("build"));
    let host = d.install("echo");
    let mut check=host.host("test.c",r#"#include "echo_v1.h"
#include <string.h>
int main(void) {
    char data[] = "x\0\xc3\xa9";
    th_echo_v1_buffer a={0}, b={0}, empty={0};
    th_echo_v1_handle *h = NULL;
    if (th_echo_v1_create((th_echo_v1_view){data,4}, &h)) return 1;
    data[0] = 'y';
    if (th_echo_v1_call_append(h,&a) || th_echo_v1_call_copy(h,&b) || th_echo_v1_call_zero(h,&empty)) return 2;
    th_echo_v1_destroy(&h);
    if (a.len!=5 || b.len!=4 || empty.len || !empty.data ||
        memcmp(a.data,"x\0\xc3\xa9!",5) || memcmp(b.data,"x\0\xc3\xa9",4)) return 3;
    th_echo_v1_release(&empty);
    th_echo_v1_release(&b);
    th_echo_v1_release(&a);
    return 0;
}"#,"echo_v1.a");
    run(&mut check);
}

#[test]
fn reject_ambiguous_exports_and_application_effects() {
    let d = Scratch::library();
    for (source, fragment) in [
        ("_private(s:str):str!str=s", "public function"),
        ("read(s)=s", "require (text:str)"),
        ("read(s:int):int!str=s", "require (text:str)"),
        ("read(s:str):int=s.len", "require (text:str)"),
        ("read(&s:str):int!str=s.len", "require (text:str)"),
        ("read__(s:str):int!str=s.len", "lowercase"),
        ("read(s:str):int!str=\n print(s)\n 3", "process I/O"),
        (
            "_helper(s)=\n exit(1)\n s\nread(s:str):str!str=_helper(s)",
            "process I/O",
        ),
        (
            "use std.files\nread(s:str):str!str=files.text(s)",
            "process I/O",
        ),
        ("value=55\nread(s:str):int!str=value", "initializers"),
    ] {
        d.write("src/lib.th", &format!("{source}\n"));
        let result = d
            .cli("check")
            .args(["--diagnostic-format", "json"])
            .output()
            .unwrap();
        assert!(
            !result.status.success() && lines(&result.stdout).contains(fragment),
            "{source}: {result:?}"
        );
        assert!(!d.cli("build").output().unwrap().status.success());
    }
    d.write("src/main.th", "print(1)\n");
    assert!(!d.cli("check").output().unwrap().status.success());
    assert!(!d.0.join("target").exists());
}

#[test]
fn adapter_signature_link_and_text_failures_are_distinct() {
    let d = Scratch::library();
    d.write(
        "src/lib.th",
        "use native\ncopy(s:str):str!str=native.decode(s)\n",
    );
    d.write("native/bridge.abi", "decode(str):str!str\n");
    d.write("native/bridge.c", "int th_user_decode(int x) {return x;}\n");
    run(d.cli("check").env("THORN_CC", "missing"));
    let result = d.cli("build").output().unwrap();
    assert!(
        !result.status.success() && lines(&result.stderr).contains("compiling"),
        "{result:?}"
    );
    d.write("native/bridge.c", "/* missing decoder */\n");
    let result = d.cli("build").output().unwrap();
    assert!(
        !result.status.success() && lines(&result.stderr).contains("link check"),
        "{result:?}"
    );
    assert!(!d.0.join("target").exists());
    d.write(
        "native/bridge.c",
        r#"#include "thorn.h"
static int releases;
static void done(const char *p) { (void)p; ++releases; }
ThornResult th_user_decode(ThornView v) {
    (void)v;
    if (!releases) return (ThornResult){true,"\xc3",1,done};
    if (releases == 1) return (ThornResult){false,"bad packet",10,done};
    if (releases == 2) return (ThornResult){true,"done",4,done};
    return (ThornResult){false,"bad releases",12,NULL};
}
"#,
    );
    run(&mut d.cli("build"));
    let host = d.install("echo");
    let mut check = host.host(
        "call.c",
        r#"#include "echo_v1.h"
#include <string.h>
int main(void) {
    th_echo_v1_handle *input=NULL;
    th_echo_v1_buffer out={0};
    if (th_echo_v1_create((th_echo_v1_view){"x",1},&input)) return 1;
    const char *expected[] = {"invalid text returned by native function","bad packet","done"};
    for (int i=0;i<3;++i) {
        int rc=th_echo_v1_call_copy(input,&out);
        if (rc!=(i<2?TH_ECHO_V1_ERROR:TH_ECHO_V1_OK)
            || out.len!=strlen(expected[i]) || memcmp(out.data,expected[i],out.len)) return 2;
        th_echo_v1_release(&out);
    }
    th_echo_v1_destroy(&input);
    return 0;
}
"#,
        "echo_v1.a",
    );
    run(&mut check);
}

#[test]
fn invalid_second_destination_does_not_change_the_first() {
    let d = Scratch::library();
    d.write("src/lib.th", "copy(s:str):str!str=s\n");
    d.write("target/echo_v1.h", "previous\n");
    fs::create_dir(d.0.join("target/echo_v1.a")).unwrap();
    let result = d.cli("build").output().unwrap();
    assert!(!result.status.success());
    assert!(lines(&result.stderr).contains("writable regular file"));
    assert_eq!(
        fs::read_to_string(d.0.join("target/echo_v1.h")).unwrap(),
        "previous\n"
    );
}

#[test]
fn exports_keep_numeric_conventions_and_valid_error_text() {
    let d = Scratch::library();
    d.write(
        "src/lib.th",
        r#"decimal(s:str):str!str=
 n=float(s)?
 "{n}|{n:.2f}"
number(s:str):int!str=int(s)?
"#,
    );
    run(&mut d.cli("build"));
    let host = d.install("echo");
    let mut check = host.host(
        "numeric.c",
        include_str!("fixtures/library_numeric.c"),
        "echo_v1.a",
    );
    let output = run(&mut check);
    eprint!("{}", lines(&output.stderr));
}
