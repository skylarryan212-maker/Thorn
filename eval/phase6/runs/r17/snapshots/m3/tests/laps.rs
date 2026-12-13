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
            r#"{"car":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},"#,
            r#"{"car":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}"#
        )
    );
}

#[test]
fn table() {
    assert_eq!(
        run_args(&["table", &fixture()]).unwrap(),
        "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 Vega            3 1:11.425 1:12.248 1:12.120        -\n\
         \x20 2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765"
    );
}

/// Writes a lap file into the temp directory and returns its path.
fn temp_file(name: &str, text: &str) -> String {
    let path = std::env::temp_dir().join(format!("laps-test-{}-{name}", std::process::id()));
    std::fs::write(&path, text).unwrap();
    path.to_string_lossy().into_owned()
}

const MIXED: &str = "car,lap,ms\n\
    A,1,70000\nB,1,71000\nC,1,72000\nA,2,70001\nB,2,71002\nA,3,70004\nA,4,70005\n\
    D,1,90000\nD,2,60000\nD,3,60001\nD,4,60002\nD,5,60003\nD,6,100000\n";

#[test]
fn median_odd_and_even() {
    let path = temp_file("median.csv", MIXED);
    let out = run_args(&["summary", &path]).unwrap();
    // A: 4 laps, (70001 + 70004) / 2 rounded down; B: 2 laps, 71001; C: 1 lap;
    // D: 6 laps, sorted middle two are 60002 and 60003 -> 60002
    assert!(
        out.contains(
            r#"{"car":"D","laps":6,"best_ms":60000,"mean_ms":71667,"median_ms":60002,"tyres":[]}"#
        ),
        "{out}"
    );
    assert!(
        out.contains(
            r#"{"car":"A","laps":4,"best_ms":70000,"mean_ms":70002,"median_ms":70002,"tyres":[]}"#
        ),
        "{out}"
    );
    assert!(
        out.contains(
            r#"{"car":"B","laps":2,"best_ms":71000,"mean_ms":71001,"median_ms":71001,"tyres":[]}"#
        ),
        "{out}"
    );
    assert!(
        out.contains(
            r#"{"car":"C","laps":1,"best_ms":72000,"mean_ms":72000,"median_ms":72000,"tyres":[]}"#
        ),
        "{out}"
    );
}

#[test]
fn min_laps_filters_and_leader_changes() {
    let path = temp_file("minlaps.csv", MIXED);
    assert_eq!(
        run_args(&["table", "--min-laps", "4", &path]).unwrap(),
        "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 D               6 1:00.000 1:11.667 1:00.002        -\n\
         \x20 2 A               4 1:10.000 1:10.002 1:10.002  +10.000"
    );
    let out = run_args(&["summary", "--min-laps", "5", &path]).unwrap();
    assert!(
        out.ends_with(
            r#""results":[{"car":"D","laps":6,"best_ms":60000,"mean_ms":71667,"median_ms":60002,"tyres":[]}]}"#
        ),
        "{out}"
    );
    let out = run_args(&["table", "--min-laps", "7", &path]).unwrap();
    assert_eq!(out.lines().count(), 1);
    // Leader is the quickest remaining car; gaps are measured from it.
    let out = run_args(&["table", "--min-laps", "2", &path]).unwrap();
    assert!(out.contains("  3 B  "), "{out}");
    assert!(out.lines().last().unwrap().ends_with("+11.000"), "{out}");
    assert_eq!(
        run_args(&["table", "--min-laps", "1", &path]).unwrap(),
        run_args(&["table", &path]).unwrap()
    );
}

#[test]
fn bad_min_laps() {
    let fixture = fixture();
    for n in [
        "0",
        "",
        "-1",
        "+3",
        "x",
        "1.5",
        "1234567890",
        "0000000000",
        " 3",
    ] {
        assert_eq!(
            run_args(&["table", "--min-laps", n, &fixture]).unwrap_err(),
            USAGE,
            "{n:?}"
        );
    }
    assert!(run_args(&["table", "--min-laps", "000000003", &fixture]).is_ok());
    assert!(run_args(&["summary", "--min-laps", "999999999", &fixture]).is_ok());
    for args in [
        &["table", "--min-laps", "3"][..],
        &["table", &fixture, "--min-laps", "3"][..],
        &["summary", "--min-laps", "3", "--min-laps", "3", &fixture][..],
        &["car", "--min-laps", "3", &fixture, "Vega"][..],
    ] {
        assert_eq!(run_args(args).unwrap_err(), USAGE, "{args:?}");
    }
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

#[test]
fn gap_is_from_the_leader_on_every_row() {
    let path = temp_file("gaps.csv", "car,lap,ms\nA,1,71425\nB,1,71900\nC,1,72100\n");
    assert_eq!(
        run_args(&["table", &path]).unwrap(),
        "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 A               1 1:11.425 1:11.425 1:11.425        -\n\
         \x20 2 B               1 1:11.900 1:11.900 1:11.900   +0.475\n\
         \x20 3 C               1 1:12.100 1:12.100 1:12.100   +0.675"
    );
}

#[test]
fn seconds_below_ten_are_zero_padded() {
    let path = temp_file(
        "padding.csv",
        "car,lap,ms\nA,1,65123\nA,2,60000\nA,3,59999\nA,4,605000\n",
    );
    assert_eq!(
        run_args(&["table", &path]).unwrap(),
        "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 A               4 0:59.999 3:17.530 1:02.561        -"
    );
    assert_eq!(
        run_args(&["car", &path, "A"]).unwrap(),
        "A: 4 laps, best 0:59.999 on lap 3\n\
         \x20 1 1:05.123 +5.124\n\
         \x20 2 1:00.000 +0.001\n\
         \x20 3 0:59.999 best\n\
         \x20 4 10:05.000 +545.001"
    );
}

fn tyre_fixture() -> String {
    format!("{}/fixtures/tyres.csv", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn tyres_command() {
    assert_eq!(
        run_args(&["tyres", &tyre_fixture()]).unwrap(),
        "Vega S 2 1:11.425 1:11.662\n\
         Vega M 1 1:13.200 1:13.200\n\
         Vega H 1 1:12.120 1:12.120\n\
         Comet S 2 1:12.460 1:12.735\n\
         Comet M 1 1:12.190 1:12.190"
    );
}

#[test]
fn tyres_without_tyre_information_prints_nothing() {
    assert_eq!(run_args(&["tyres", &fixture()]).unwrap(), "");
    let empty = temp_file("empty-tyres.csv", "car,lap,ms,tyre\n");
    assert_eq!(run_args(&["tyres", &empty]).unwrap(), "");
}

#[test]
fn tyres_ignores_min_laps() {
    assert_eq!(
        run_args(&["tyres", "--min-laps", "2", &tyre_fixture()]).unwrap_err(),
        USAGE
    );
}

#[test]
fn summary_lists_tyres() {
    let out = run_args(&["summary", &tyre_fixture()]).unwrap();
    assert_eq!(
        out,
        concat!(
            r#"{"file":"tyres.csv","results":["#,
            r#"{"car":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,"tyres":["S","M","H"]},"#,
            r#"{"car":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":["S","M"]}]}"#
        )
    );
    // Without tyres the list is empty; table is unchanged by tyres.
    assert!(run_args(&["summary", &fixture()])
        .unwrap()
        .ends_with(r#""tyres":[]}]}"#));
    assert_eq!(
        run_args(&["table", &tyre_fixture()])
            .unwrap()
            .lines()
            .count(),
        3
    );
}

#[test]
fn car_shows_tyres() {
    assert_eq!(
        run_args(&["car", &tyre_fixture(), "Vega"]).unwrap(),
        "Vega: 4 laps, best 1:11.425 on lap 2\n\
         \x20 1 1:13.200 +1.775 M\n\
         \x20 2 1:11.425 best S\n\
         \x20 3 1:12.120 +0.695 H\n\
         \x20 4 1:11.900 +0.475 S"
    );
}

#[test]
fn tyre_errors() {
    let cases = [
        (
            "car,lap,ms,tyre\nVega,1,70000\n",
            "line 2: expected car,lap,ms,tyre",
        ),
        (
            "car,lap,ms,tyre\nVega,1,70000,S,x\n",
            "line 2: expected car,lap,ms,tyre",
        ),
        ("car,lap,ms,tyre\nVega,1,70000,X\n", "line 2: bad tyre"),
        ("car,lap,ms,tyre\nVega,1,70000,s\n", "line 2: bad tyre"),
        ("car,lap,ms,tyre\nVega,1,70000,\n", "line 2: bad tyre"),
        (
            "car,lap,ms\nVega,1,70000,S\n",
            "line 2: expected car,lap,ms",
        ),
        (
            "car,lap,ms,tyre,x\nVega,1,70000,S\n",
            "line 1: expected car,lap,ms",
        ),
        ("car,lap,ms,\nVega,1,70000\n", "line 1: expected car,lap,ms"),
        ("car,lap,ms,tyre\nVe ga,1,70000,S\n", "line 2: bad car"),
        (
            "car,lap,ms,tyre\nVega,2,70000,S\nVega,2,70000,S\n",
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
    assert_eq!(
        parse_laps("car,lap,ms,tyre\nVega,1,70000,H\n")
            .unwrap()
            .len(),
        1
    );
}
