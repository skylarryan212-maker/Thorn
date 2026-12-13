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
            r#"{"car":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120},"#,
            r#"{"car":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460}]}"#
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

fn mixed() -> String {
    format!("{}/fixtures/mixed.csv", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn median_odd_and_even() {
    // Alpha: 4 laps (mean of the two middle times), Bravo: 2 laps (rounded down),
    // Charlie: 1 lap, Delta: 3 laps given out of order (sorted before taking the middle).
    assert_eq!(
        run_args(&["summary", &mixed()]).unwrap(),
        concat!(
            r#"{"file":"mixed.csv","results":["#,
            r#"{"car":"Charlie","laps":1,"best_ms":69000,"mean_ms":69000,"median_ms":69000},"#,
            r#"{"car":"Alpha","laps":4,"best_ms":70000,"mean_ms":71750,"median_ms":71500},"#,
            r#"{"car":"Bravo","laps":2,"best_ms":70500,"mean_ms":70500,"median_ms":70500},"#,
            r#"{"car":"Delta","laps":3,"best_ms":73000,"mean_ms":74000,"median_ms":74000}]}"#
        )
    );
}

#[test]
fn table_gap_is_to_leader() {
    assert_eq!(
        run_args(&["table", &mixed()]).unwrap(),
        "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 Charlie         1 1:09.000 1:09.000 1:09.000        -\n\
         \x20 2 Alpha           4 1:10.000 1:11.750 1:11.500   +1.000\n\
         \x20 3 Bravo           2 1:10.500 1:10.500 1:10.500   +1.500\n\
         \x20 4 Delta           3 1:13.000 1:14.000 1:14.000   +4.000"
    );
}

#[test]
fn min_laps_table() {
    let expected = "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 Vega            3 1:11.425 1:12.248 1:12.120        -\n\
         \x20 2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765";
    assert_eq!(
        run_args(&["table", "--min-laps", "3", &fixture()]).unwrap(),
        expected
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "1", &fixture()]).unwrap(),
        expected
    );
}

#[test]
fn min_laps_changes_leader() {
    assert_eq!(
        run_args(&["table", "--min-laps", "2", &mixed()]).unwrap(),
        "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 Alpha           4 1:10.000 1:11.750 1:11.500        -\n\
         \x20 2 Bravo           2 1:10.500 1:10.500 1:10.500   +0.500\n\
         \x20 3 Delta           3 1:13.000 1:14.000 1:14.000   +3.000"
    );
    assert_eq!(
        run_args(&["summary", "--min-laps", "003", &mixed()]).unwrap(),
        concat!(
            r#"{"file":"mixed.csv","results":["#,
            r#"{"car":"Alpha","laps":4,"best_ms":70000,"mean_ms":71750,"median_ms":71500},"#,
            r#"{"car":"Delta","laps":3,"best_ms":73000,"mean_ms":74000,"median_ms":74000}]}"#
        )
    );
}

#[test]
fn min_laps_excludes_everyone() {
    assert_eq!(
        run_args(&["summary", "--min-laps", "999999999", &mixed()]).unwrap(),
        r#"{"file":"mixed.csv","results":[]}"#
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "5", &mixed()]).unwrap(),
        "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP"
    );
}

#[test]
fn min_laps_usage_errors() {
    let fixture = fixture();
    for n in ["0", "000", "-1", "+1", "1.5", "x", "", "1000000000", " 1", "1 "] {
        for command in ["summary", "table"] {
            assert_eq!(
                run_args(&[command, "--min-laps", n, &fixture]).unwrap_err(),
                USAGE,
                "{command} {n:?}"
            );
        }
    }
    for args in [
        &["summary", "--min-laps", "2"][..],
        &["table", "--min-laps"][..],
        &["table", &fixture, "--min-laps", "2"][..],
        &["table", "--min-laps", "2", "--min-laps", "2", &fixture][..],
        &["table", "--min", "2", &fixture][..],
        &["car", "--min-laps", "2", &fixture, "Vega"][..],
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

fn gaps() -> String {
    format!("{}/fixtures/gaps.csv", env!("CARGO_MANIFEST_DIR"))
}

fn pad() -> String {
    format!("{}/fixtures/pad.csv", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn gap_is_measured_from_the_leader_on_every_row() {
    // Best laps 1:11.425, 1:11.900 and 1:12.100: the third gap is +0.675 (to the
    // leader), not +0.200 (to the car in front).
    assert_eq!(
        run_args(&["table", &gaps()]).unwrap(),
        "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 Ace             1 1:11.425 1:11.425 1:11.425        -\n\
         \x20 2 Bee             1 1:11.900 1:11.900 1:11.900   +0.475\n\
         \x20 3 Cab             1 1:12.100 1:12.100 1:12.100   +0.675"
    );
}

#[test]
fn seconds_below_ten_are_zero_padded_everywhere() {
    assert_eq!(
        run_args(&["car", &pad(), "Cab"]).unwrap(),
        "Cab: 2 laps, best 1:05.123 on lap 2\n\
         \x20 1 1:12.100 +6.977\n\
         \x20 2 1:05.123 best"
    );
    assert_eq!(
        run_args(&["table", &pad()]).unwrap(),
        "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 Cab             2 1:05.123 1:08.611 1:08.611        -"
    );
    // Summary reports raw milliseconds, so it has no time text to pad.
    assert!(run_args(&["summary", &pad()]).unwrap().contains("\"best_ms\":65123"));
}

#[test]
fn clock_and_gap_formats() {
    use laps::timefmt::{clock, gap};
    assert_eq!(clock(65_123), "1:05.123");
    assert_eq!(clock(60_000), "1:00.000");
    assert_eq!(clock(999), "0:00.999");
    assert_eq!(clock(599_999), "9:59.999");
    assert_eq!(gap(5), "+0.005");
    assert_eq!(gap(675), "+0.675");
}
