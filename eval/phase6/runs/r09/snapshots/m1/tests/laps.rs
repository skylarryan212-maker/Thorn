use laps::cli::{run, USAGE};
use laps::parse::parse_laps;
use laps::stats::median;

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
            r#"{"car":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120},"#,
            r#"{"car":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460}]}"#
        )
    );
}

#[test]
fn table() {
    assert_eq!(
        run_args(&["table", &fixture()]).unwrap(),
        rows(&[
            "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Vega            3 1:11.425 1:12.248 1:12.120        -",
            "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
        ])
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
        &["summary", "--min-laps", &fixture][..],
        &["summary", "--min-laps", "0", &fixture][..],
        &["summary", "--min-laps", "-1", &fixture][..],
        &["summary", "--min-laps", "+1", &fixture][..],
        &["summary", "--min-laps", "1.5", &fixture][..],
        &["summary", "--min-laps", "", &fixture][..],
        &["summary", "--min-laps", "1234567890", &fixture][..],
        &["table", "--min-laps", "2", "--min-laps", "2", &fixture][..],
        &["table", &fixture, "--min-laps", "2"][..],
        &["car", "--min-laps", "2", &fixture, "Vega"][..],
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

fn rows(lines: &[&str]) -> String {
    lines.join(
        "
",
    )
}

fn field() -> String {
    format!("{}/fixtures/field.csv", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn median_odd_and_even() {
    assert_eq!(median(&[5]), 5);
    assert_eq!(median(&[1, 4, 9]), 4);
    assert_eq!(median(&[10, 20]), 15);
    assert_eq!(median(&[72000, 72001]), 72000);
    assert_eq!(median(&[1, 2, 3, 10]), 2);
    assert_eq!(median(&[u32::MAX, u32::MAX]), u32::MAX);
}

#[test]
fn median_unsorted_input() {
    let out = run_args(&["summary", &field()]).unwrap();
    assert!(out
        .contains(r#"{"car":"Vega","laps":3,"best_ms":70000,"mean_ms":71333,"median_ms":71000}"#));
    assert!(out
        .contains(r#"{"car":"Comet","laps":4,"best_ms":71000,"mean_ms":72500,"median_ms":72000}"#));
    assert!(out
        .contains(r#"{"car":"Nova","laps":2,"best_ms":69000,"mean_ms":79500,"median_ms":79500}"#));
}

#[test]
fn table_gap_is_to_leader() {
    assert_eq!(
        run_args(&["table", &field()]).unwrap(),
        rows(&[
            "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Rex             1 1:08.000 1:08.000 1:08.000        -",
            "  2 Nova            2 1:09.000 1:19.500 1:19.500   +1.000",
            "  3 Vega            3 1:10.000 1:11.333 1:11.000   +2.000",
            "  4 Comet           4 1:11.000 1:12.500 1:12.000   +3.000",
        ])
    );
}

#[test]
fn min_laps_filters_cars() {
    assert_eq!(
        run_args(&["table", "--min-laps", "3", &field()]).unwrap(),
        rows(&[
            "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Vega            3 1:10.000 1:11.333 1:11.000        -",
            "  2 Comet           4 1:11.000 1:12.500 1:12.000   +1.000",
        ])
    );
    assert_eq!(
        run_args(&["summary", "--min-laps", "4", &field()]).unwrap(),
        concat!(
            r#"{"file":"field.csv","results":["#,
            r#"{"car":"Comet","laps":4,"best_ms":71000,"mean_ms":72500,"median_ms":72000}]}"#
        )
    );
    assert_eq!(
        run_args(&["summary", "--min-laps", "5", &field()]).unwrap(),
        r#"{"file":"field.csv","results":[]}"#
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "5", &field()]).unwrap(),
        "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP"
    );
}

#[test]
fn min_laps_one_and_padded_digits() {
    let all = run_args(&["table", &field()]).unwrap();
    assert_eq!(
        run_args(&["table", "--min-laps", "1", &field()]).unwrap(),
        all
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "000000001", &field()]).unwrap(),
        all
    );
}

#[test]
fn min_laps_errors_come_before_reading() {
    assert_eq!(
        run_args(&["table", "--min-laps", "x", "missing.csv"]).unwrap_err(),
        USAGE
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "2", "missing.csv"]).unwrap_err(),
        "cannot read missing.csv"
    );
}
