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
            r#"{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},"#,
            r#"{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}"#
        )
    );
}

#[test]
fn table() {
    assert_eq!(
        run_args(&["table", &fixture()]).unwrap(),
        [
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Vega            3 1:11.425 1:12.248 1:12.120        -",
            "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
        ]
        .join(
            "
"
        )
    );
}

#[test]
fn driver() {
    assert_eq!(
        run_args(&["driver", &fixture(), "Vega"]).unwrap(),
        "Vega: 3 laps, best 1:11.425 on lap 2\n\
         \x20 1 1:13.200 +1.775\n\
         \x20 2 1:11.425 best\n\
         \x20 3 1:12.120 +0.695"
    );
}

#[test]
fn unknown_driver() {
    assert_eq!(
        run_args(&["driver", &fixture(), "Zed"]).unwrap_err(),
        "no such driver: Zed"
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
        &["tyres"][..],
        &["tyres", &fixture, "x"][..],
        &["tyres", "--min-laps", "1", &fixture][..],
        &["summary", "--min-laps", &fixture][..],
        &["summary", "--min-laps", "2"][..],
        &["table", &fixture, "--min-laps", "2"][..],
        &["table", "--min-laps", "2", "--min-laps", "2", &fixture][..],
        &["table", "--min-laps", "0", &fixture][..],
        &["table", "--min-laps", "000", &fixture][..],
        &["table", "--min-laps", "", &fixture][..],
        &["table", "--min-laps", "-1", &fixture][..],
        &["table", "--min-laps", "+1", &fixture][..],
        &["table", "--min-laps", "1.5", &fixture][..],
        &["table", "--min-laps", "x", &fixture][..],
        &["table", "--min-laps", "1234567890", &fixture][..],
        &["table", "--min-laps=2", &fixture][..],
        &["driver", "--min-laps", "2", &fixture, "Vega"][..],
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
    assert_eq!(parse_laps("driver,lap,ms\n").unwrap(), vec![]);
}

#[test]
fn invalid_input() {
    let cases = [
        ("", "line 1: expected driver,lap,ms"),
        ("driver,lap\nVega,1,2\n", "line 1: expected driver,lap,ms"),
        ("driver,lap,ms\nVega,1\n", "line 2: expected driver,lap,ms"),
        (
            "driver,lap,ms\nVega,1,70000\n\n",
            "line 3: expected driver,lap,ms",
        ),
        ("driver,lap,ms\nVe ga,1,70000\n", "line 2: bad driver"),
        ("driver,lap,ms\nVega,one,70000\n", "line 2: bad lap"),
        ("driver,lap,ms\nVega,1,-5\n", "line 2: bad time"),
        (
            "driver,lap,ms\nVega,0,70000\n",
            "line 2: lap or time out of range",
        ),
        (
            "driver,lap,ms\nVega,1,86400001\n",
            "line 2: lap or time out of range",
        ),
        (
            "driver,lap,ms\nVega,2,70000\nVega,2,71000\n",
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

/// Writes a lap file in the temp directory and returns its path.
fn temp_file(name: &str, text: &str) -> String {
    let dir = std::env::temp_dir().join(format!("laps-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path.to_string_lossy().into_owned()
}

// Ace: 4 laps (even median, rounded down); Bolt: 2 laps; Cub: 1 lap; Dax: 5 laps.
const MIXED: &str = "driver,lap,ms
Ace,1,70000
Bolt,1,69000
Cub,1,68000
Ace,2,70003
Bolt,2,71000
Ace,3,90000
Ace,4,80000
Dax,1,72000
Dax,2,72001
Dax,3,72002
Dax,4,73000
Dax,5,74000
";

#[test]
fn median_odd_and_even() {
    let path = temp_file("median.csv", MIXED);
    assert_eq!(
        run_args(&["summary", &path]).unwrap(),
        concat!(
            r#"{"file":"median.csv","results":["#,
            r#"{"driver":"Cub","laps":1,"best_ms":68000,"mean_ms":68000,"median_ms":68000,"tyres":[]},"#,
            r#"{"driver":"Bolt","laps":2,"best_ms":69000,"mean_ms":70000,"median_ms":70000,"tyres":[]},"#,
            r#"{"driver":"Ace","laps":4,"best_ms":70000,"mean_ms":77500,"median_ms":75001,"tyres":[]},"#,
            r#"{"driver":"Dax","laps":5,"best_ms":72000,"mean_ms":72600,"median_ms":72002,"tyres":[]}]}"#
        )
    );
}

#[test]
fn min_laps_filters_and_changes_leader() {
    let path = temp_file("mixed.csv", MIXED);
    let header = "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP";
    let bolt = "  1 Bolt            2 1:09.000 1:10.000 1:10.000        -";
    let ace = "  2 Ace             4 1:10.000 1:17.500 1:15.001   +1.000";
    let dax = "  3 Dax             5 1:12.000 1:12.600 1:12.002   +3.000";
    let dax_leader = "  1 Dax             5 1:12.000 1:12.600 1:12.002        -";
    assert_eq!(
        run_args(&["table", "--min-laps", "2", &path]).unwrap(),
        [header, bolt, ace, dax].join(
            "
"
        )
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "5", &path]).unwrap(),
        [header, dax_leader].join(
            "
"
        )
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "6", &path]).unwrap(),
        header
    );
    assert_eq!(
        run_args(&["summary", "--min-laps", "6", &path]).unwrap(),
        r#"{"file":"mixed.csv","results":[]}"#
    );
    assert_eq!(
        run_args(&["summary", "--min-laps", "4", &path]).unwrap(),
        concat!(
            r#"{"file":"mixed.csv","results":["#,
            r#"{"driver":"Ace","laps":4,"best_ms":70000,"mean_ms":77500,"median_ms":75001,"tyres":[]},"#,
            r#"{"driver":"Dax","laps":5,"best_ms":72000,"mean_ms":72600,"median_ms":72002,"tyres":[]}]}"#
        )
    );
}

#[test]
fn min_laps_accepts_leading_zeros_and_nine_digits() {
    let path = temp_file("zeros.csv", MIXED);
    assert_eq!(
        run_args(&["summary", "--min-laps", "004", &path]).unwrap(),
        run_args(&["summary", "--min-laps", "4", &path]).unwrap()
    );
    assert!(run_args(&["summary", "--min-laps", "999999999", &path]).is_ok());
}

#[test]
fn table_gap_is_from_the_leader_not_the_previous_row() {
    let path = temp_file(
        "gaps.csv",
        "driver,lap,ms\nA,1,71425\nB,1,71900\nC,1,72100\nD,1,80000\n",
    );
    let lines: Vec<String> = run_args(&["table", &path])
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    let gaps: Vec<&str> = lines.iter().map(|l| &l[l.len() - 8..]).collect();
    assert_eq!(
        gaps,
        ["     GAP", "       -", "  +0.475", "  +0.675", "  +8.575"]
    );
}

#[test]
fn times_pad_seconds_to_two_digits() {
    use laps::timefmt::{clock, gap};
    assert_eq!(clock(65_123), "1:05.123");
    assert_eq!(clock(60_000), "1:00.000");
    assert_eq!(clock(9_005), "0:09.005");
    assert_eq!(clock(59_999), "0:59.999");
    assert_eq!(clock(71_425), "1:11.425");
    assert_eq!(clock(86_400_000), "1440:00.000");
    assert_eq!(gap(5), "+0.005");
    assert_eq!(gap(65_123), "+65.123");
}

#[test]
fn every_command_pads_seconds() {
    let path = temp_file("pad.csv", "driver,lap,ms\nVega,1,65123\nVega,2,70000\n");
    assert_eq!(
        run_args(&["table", &path]).unwrap(),
        [
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Vega            2 1:05.123 1:07.561 1:07.561        -",
        ]
        .join("\n")
    );
    assert_eq!(
        run_args(&["driver", &path, "Vega"]).unwrap(),
        "Vega: 2 laps, best 1:05.123 on lap 1\n  1 1:05.123 best\n  2 1:10.000 +4.877"
    );
}

fn tyre_fixture() -> String {
    format!("{}/fixtures/tyres.csv", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn tyres_command() {
    assert_eq!(
        run_args(&["tyres", &tyre_fixture()]).unwrap(),
        [
            "Vega S 2 1:11.425 1:11.662",
            "Vega M 1 1:13.200 1:13.200",
            "Vega H 1 1:12.120 1:12.120",
            "Comet S 2 1:12.460 1:12.735",
            "Comet M 1 1:12.190 1:12.190",
        ]
        .join(
            "
"
        )
    );
}

#[test]
fn tyres_command_without_tyres_is_empty() {
    assert_eq!(run_args(&["tyres", &fixture()]).unwrap(), "");
}

#[test]
fn summary_lists_tyres() {
    assert_eq!(
        run_args(&["summary", &tyre_fixture()]).unwrap(),
        concat!(
            r#"{"file":"tyres.csv","results":["#,
            r#"{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,"tyres":["S","M","H"]},"#,
            r#"{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":["S","M"]}]}"#
        )
    );
}

#[test]
fn summary_without_tyres_has_empty_list() {
    let out = run_args(&["summary", &fixture()]).unwrap();
    assert_eq!(out.matches(r#""tyres":[]}"#).count(), 2, "{out}");
}

#[test]
fn table_ignores_tyres() {
    let with = run_args(&["table", &tyre_fixture()]).unwrap();
    assert_eq!(
        with,
        [
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Vega            4 1:11.425 1:12.161 1:12.010        -",
            "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
        ]
        .join(
            "
"
        )
    );
}

#[test]
fn driver_shows_tyres() {
    assert_eq!(
        run_args(&["driver", &tyre_fixture(), "Vega"]).unwrap(),
        [
            "Vega: 4 laps, best 1:11.425 on lap 2",
            "  1 1:13.200 +1.775 M",
            "  2 1:11.425 best S",
            "  3 1:12.120 +0.695 H",
            "  4 1:11.900 +0.475 S",
        ]
        .join(
            "
"
        )
    );
}

#[test]
fn tyre_file_errors() {
    let cases = [
        (
            "driver,lap,ms,tyre
Vega,1,70000
",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "driver,lap,ms,tyre
Vega,1,70000,S,x
",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "driver,lap,ms,tyre
Vega,1,70000,
",
            "line 2: bad tyre",
        ),
        (
            "driver,lap,ms,tyre
Vega,1,70000,X
",
            "line 2: bad tyre",
        ),
        (
            "driver,lap,ms,tyre
Vega,1,70000,s
",
            "line 2: bad tyre",
        ),
        (
            "driver,lap,ms,tyre
Vega,1,70000,SM
",
            "line 2: bad tyre",
        ),
        (
            "driver,lap,ms,tyre
Vega,1,70000,S
Vega,2,5,Q
",
            "line 3: bad tyre",
        ),
        (
            "driver,lap,ms
Vega,1,70000,S
",
            "line 2: expected driver,lap,ms",
        ),
        (
            "driver,lap,ms,tyre,x
",
            "line 1: expected driver,lap,ms",
        ),
        (
            "driver,lap,ms,
",
            "line 1: expected driver,lap,ms",
        ),
        (
            "driver,lap,ms,tyres
",
            "line 1: expected driver,lap,ms",
        ),
        (
            "driver,lap,ms,tyre
Ve ga,1,70000,S
",
            "line 2: bad driver",
        ),
        (
            "driver,lap,ms,tyre
Vega,0,70000,S
",
            "line 2: lap or time out of range",
        ),
        (
            "driver,lap,ms,tyre
Vega,2,70000,S
Vega,1,70000,S
",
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
        parse_laps(
            "driver,lap,ms,tyre
"
        )
        .unwrap(),
        vec![]
    );
    assert_eq!(
        parse_laps(
            "driver,lap,ms,tyre
Vega,1,70000,H
"
        )
        .unwrap()
        .len(),
        1
    );
}

#[test]
fn binary_prints_nothing_for_tyres_without_tyres() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_laps"))
        .args(["tyres", &fixture()])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
    assert!(out.stderr.is_empty());
}

#[test]
fn legacy_car_headers_are_accepted() {
    // fixtures/laps.csv still uses the old `car,lap,ms` header.
    assert!(run_args(&["table", &fixture()]).unwrap().contains("DRIVER"));
    assert_eq!(
        parse_laps(
            "car,lap,ms
Vega,1,70000
"
        )
        .unwrap()
        .len(),
        1
    );
    assert_eq!(
        parse_laps(
            "driver,lap,ms
Vega,1,70000
"
        )
        .unwrap()
        .len(),
        1
    );
    let with = parse_laps(
        "car,lap,ms,tyre
Vega,1,70000,S
",
    )
    .unwrap();
    assert_eq!(
        with,
        parse_laps(
            "driver,lap,ms,tyre
Vega,1,70000,S
"
        )
        .unwrap()
    );
    assert_eq!(
        parse_laps(
            "car,lap,ms,tyre
"
        )
        .unwrap(),
        vec![]
    );
    // The old and new spellings give the same results.
    let old = temp_file(
        "old.csv",
        "car,lap,ms
Vega,1,70000
Vega,2,71000
",
    );
    let new = temp_file(
        "old.csv",
        "driver,lap,ms
Vega,1,70000
Vega,2,71000
",
    );
    let expected = run_args(&["summary", &new]).unwrap();
    assert_eq!(run_args(&["summary", &old]).unwrap(), expected);
}

#[test]
fn legacy_headers_errors_quote_the_new_header() {
    let cases = [
        (
            "car,lap,ms
Vega,1
",
            "line 2: expected driver,lap,ms",
        ),
        (
            "car,lap,ms,tyre
Vega,1,2
",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "car,lap,ms
Ve ga,1,70000
",
            "line 2: bad driver",
        ),
        (
            "Car,lap,ms
",
            "line 1: expected driver,lap,ms",
        ),
        (
            "car,lap,ms,tyre,x
",
            "line 1: expected driver,lap,ms",
        ),
        (
            "driver,lap,ms,tyres
",
            "line 1: expected driver,lap,ms",
        ),
        (
            "car,lap,ms
Vega,1,70000,S
",
            "line 2: expected driver,lap,ms",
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
fn car_is_an_alias_of_driver() {
    for fixture in [fixture(), tyre_fixture()] {
        assert_eq!(
            run_args(&["car", &fixture, "Vega"]).unwrap(),
            run_args(&["driver", &fixture, "Vega"]).unwrap()
        );
    }
    assert_eq!(
        run_args(&["car", &fixture(), "Zed"]).unwrap_err(),
        "no such driver: Zed"
    );
    assert_eq!(
        run_args(&["driver", &fixture(), "Zed"]).unwrap_err(),
        "no such driver: Zed"
    );
    assert_eq!(run_args(&["car", &fixture()]).unwrap_err(), USAGE);
}

#[test]
fn usage_message_text() {
    assert_eq!(
        USAGE,
        "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE"
    );
}
