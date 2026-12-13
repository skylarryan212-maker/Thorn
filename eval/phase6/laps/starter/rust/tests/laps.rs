use laps::cli::{run, USAGE};
use laps::parse::parse_laps;

fn fixture() -> String {
    format!("{}/fixtures/laps.csv", env!("CARGO_MANIFEST_DIR"))
}

fn run_args(args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    run(&args).map_err(|e| e.to_string())
}

#[test]
fn summary() {
    assert_eq!(
        run_args(&["summary", &fixture()]).unwrap(),
        concat!(
            r#"{"file":"laps.csv","results":["#,
            r#"{"car":"Vega","laps":3,"best_ms":71425,"mean_ms":72248},"#,
            r#"{"car":"Comet","laps":3,"best_ms":72190,"mean_ms":72553}]}"#
        )
    );
}

#[test]
fn table() {
    assert_eq!(
        run_args(&["table", &fixture()]).unwrap(),
        "POS CAR          LAPS     BEST     MEAN      GAP\n\
         \x20 1 Vega            3 1:11.425 1:12.248        -\n\
         \x20 2 Comet           3 1:12.190 1:12.553   +0.765"
    );
}

#[test]
fn car() {
    assert_eq!(
        run_args(&["car", &fixture(), "Vega"]).unwrap(),
        "Vega: 3 laps, best 1:11.425 on lap 2\n\
         \x20 1 1:13.200 +1.775\n\
         \x20 2 1:11.425 best\n\
         \x20 3 1:12.120 +0.695"
    );
}

#[test]
fn unknown_car() {
    assert_eq!(
        run_args(&["car", &fixture(), "Zed"]).unwrap_err(),
        "no such car: Zed"
    );
}

#[test]
fn usage() {
    let fixture = fixture();
    for args in [
        &[][..],
        &["summary"][..],
        &["table", "a", "b"][..],
        &["lap", &fixture][..],
    ] {
        assert_eq!(run_args(args).unwrap_err(), USAGE, "{args:?}");
    }
}

#[test]
fn unreadable_file() {
    assert_eq!(
        run_args(&["summary", "missing.csv"]).unwrap_err(),
        "cannot read missing.csv"
    );
}

#[test]
fn header_only() {
    assert_eq!(parse_laps("car,lap,ms\n").unwrap(), vec![]);
}

#[test]
fn invalid_input() {
    let cases = [
        ("", "line 1: expected car,lap,ms"),
        ("car,lap\nVega,1,2\n", "line 1: expected car,lap,ms"),
        ("car,lap,ms\nVega,1\n", "line 2: expected car,lap,ms"),
        (
            "car,lap,ms\nVega,1,70000\n\n",
            "line 3: expected car,lap,ms",
        ),
        ("car,lap,ms\nVe ga,1,70000\n", "line 2: bad car"),
        ("car,lap,ms\nVega,one,70000\n", "line 2: bad lap"),
        ("car,lap,ms\nVega,1,-5\n", "line 2: bad time"),
        (
            "car,lap,ms\nVega,0,70000\n",
            "line 2: lap or time out of range",
        ),
        (
            "car,lap,ms\nVega,1,86400001\n",
            "line 2: lap or time out of range",
        ),
        (
            "car,lap,ms\nVega,2,70000\nVega,2,71000\n",
            "line 3: lap out of order",
        ),
    ];
    for (text, message) in cases {
        assert_eq!(
            parse_laps(text).unwrap_err().to_string(),
            message,
            "{text:?}"
        );
    }
}
