//! Portable target contract. The separate sensor verification script also
//! compiles the emitted code and executes it as RISC-V instructions.
use std::{path::Path, process::Command};
use thorn::{diag::Source, freestanding};

fn compile(source: &str) -> Result<String, String> {
    freestanding::emit(&Source::new("filter.th", source))
}

#[test]
fn host_tools_are_not_needed_to_emit_a_target() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/sensor/filter.th");
    let output = Command::new(env!("CARGO_BIN_EXE_thorn"))
        .args(["emit-c", "--target", "rv64im"])
        .arg(&path)
        .env("THORN_CC", "not-a-c-compiler")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let code = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        code,
        compile(&std::fs::read_to_string(path).unwrap()).unwrap()
    );
    for symbol in [
        "int64_t thorn_step(",
        "_Noreturn void thorn_fault(",
        "__riscv_xlen",
    ] {
        assert!(code.contains(symbol), "{symbol}");
    }
    for symbol in [
        "main(",
        "malloc(",
        "free(",
        "printf(",
        "stdlib.h",
        "rt_no_alloc",
    ] {
        assert!(!code.contains(symbol), "{symbol}");
    }
}

#[test]
fn unsupported_target_and_overwrite_do_not_produce_output() {
    let root = std::env::temp_dir().join(format!("thorn-rv64-test-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("step.th");
    let source = "no_alloc step(a:int,b:int):int=a*b\n";
    std::fs::write(&path, source).unwrap();
    for target in ["rv64im", "unknown"] {
        let output = Command::new(env!("CARGO_BIN_EXE_thorn"))
            .args(["emit-c", "--target", target])
            .arg(&path)
            .arg("-o")
            .arg(&path)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn reject_bad_abi_and_unsupported_constructs() {
    let entry = "no_alloc step(x:int,y:int):int=";
    for bad in [
        "step(x:int,y:int):int=x",
        "no_alloc wrong(x:int,y:int):int=x",
        "no_alloc step(x:int):int=x",
        "no_alloc step(&x:int,y:int):int=x",
        "no_alloc step(x,y:int):int=x",
        "no_alloc step(x:int,y:int)=x",
        "no_alloc step(x:int,y:int):bool=x==y",
        "no_alloc step(x:int,y:i32):int=x",
        "no_alloc step(x:int,y:int):int=x\nprint(1)",
        "use std.math\nno_alloc step(x:int,y:int):int=x",
        "f()=1\nno_alloc step(x:int,y:int):int=x",
        "type Pair(x:int)\nno_alloc step(x:int,y:int):int=x",
    ] {
        assert!(compile(&format!("{bad}\n")).is_err(), "{bad}");
    }
    for body in [
        "\n while x>0:x-=1\n x",
        "\n for i in range(x):y+=i\n y",
        "step(y,x)",
        "str(x).len",
        "int(x/y)",
        "x**y",
        "x<<y",
        "x+y*1.0",
        "\n z=[x,y]\n z[0]",
        "\n if x>0:print(y)\n y",
    ] {
        let bad = format!("{entry}{body}\n");
        assert!(compile(&bad).is_err(), "{bad}");
    }
}

#[test]
fn explicit_returns_are_control_flow_but_every_arm_is_checked() {
    let entry = "no_alloc step(a:int,b:int):int=\n";
    for body in [
        " if a>0:return b\n else:return -b\n",
        " if a>0:\n  if b>0:return a\n  else:return b\n else:a\n",
    ] {
        let source = format!("{entry}{body}");
        compile(&source).unwrap();
        let mut hosted = Source::new("host.th", format!("{source}print(step(1,2))\n"));
        thorn::compile_to_c(&mut hosted, thorn::Options { v1: true }).unwrap();
    }
    for body in [
        " if a>0:return b\n else:\n  xs=[a]\n  return xs[0]\n",
        " if a>0:return b\n else:\n  print(a)\n  return a\n",
    ] {
        let err = compile(&format!("{entry}{body}")).unwrap_err();
        assert!(err.contains("no_alloc cannot verify"), "{err}");
    }
    let loop_arm = " if a>0:return b\n else:\n  while b>0:b-=1\n  return b\n";
    let err = compile(&format!("{entry}{loop_arm}")).unwrap_err();
    assert!(err.contains("unsupported rv64im operation"), "{err}");
}

#[test]
fn bound_program_size_independently_of_host_resources() {
    let entry = "no_alloc step(x:int,y:int):int=\n";
    let mut locals = String::new();
    for i in 0..34 {
        locals.push_str(&format!(" v{i}=x+y\n"));
    }
    for body in [locals, " x+=y\n".repeat(200)] {
        let err = compile(&format!("{entry}{body} x\n")).unwrap_err();
        assert!(err.contains("512 IR nodes or 32 locals"), "{err}");
    }
}
