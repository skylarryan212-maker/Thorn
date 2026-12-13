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
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n\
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
            r#"{"driver":"Charlie","laps":1,"best_ms":69000,"mean_ms":69000,"median_ms":69000,"tyres":[]},"#,
            r#"{"driver":"Alpha","laps":4,"best_ms":70000,"mean_ms":71750,"median_ms":71500,"tyres":[]},"#,
            r#"{"driver":"Bravo","laps":2,"best_ms":70500,"mean_ms":70500,"median_ms":70500,"tyres":[]},"#,
            r#"{"driver":"Delta","laps":3,"best_ms":73000,"mean_ms":74000,"median_ms":74000,"tyres":[]}]}"#
        )
    );
}

#[test]
fn table_gap_is_to_leader() {
    assert_eq!(
        run_args(&["table", &mixed()]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 Charlie         1 1:09.000 1:09.000 1:09.000        -\n\
         \x20 2 Alpha           4 1:10.000 1:11.750 1:11.500   +1.000\n\
         \x20 3 Bravo           2 1:10.500 1:10.500 1:10.500   +1.500\n\
         \x20 4 Delta           3 1:13.000 1:14.000 1:14.000   +4.000"
    );
}

#[test]
fn min_laps_table() {
    let expected = "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n\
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
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 Alpha           4 1:10.000 1:11.750 1:11.500        -\n\
         \x20 2 Bravo           2 1:10.500 1:10.500 1:10.500   +0.500\n\
         \x20 3 Delta           3 1:13.000 1:14.000 1:14.000   +3.000"
    );
    assert_eq!(
        run_args(&["summary", "--min-laps", "003", &mixed()]).unwrap(),
        concat!(
            r#"{"file":"mixed.csv","results":["#,
            r#"{"driver":"Alpha","laps":4,"best_ms":70000,"mean_ms":71750,"median_ms":71500,"tyres":[]},"#,
            r#"{"driver":"Delta","laps":3,"best_ms":73000,"mean_ms":74000,"median_ms":74000,"tyres":[]}]}"#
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
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP"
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
        &["driver", "--min-laps", "2", &fixture, "Vega"][..],
        &["car", "--min-laps", "2", &fixture, "Vega"][..],
        &["car", &fixture][..],
        &["driver", &fixture, "Vega", "x"][..],
    ] {
        assert_eq!(run_args(args).unwrap_err(), USAGE, "{args:?}");
    }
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
        &["tyres", "a", "b"][..],
        &["tyres", &fixture, "extra"][..],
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

fn gaps() -> String {
    format!("{}/fixtures/gaps.csv", env!("CARGO_MANIFEST_DIR"))
}

fn pad() -> String {
    format!("{}/fixtures/pad.csv", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn gap_is_measured_from_the_leader_on_every_row() {
    // Best laps 1:11.425, 1:11.900 and 1:12.100: the third gap is +0.675 (to the
    // leader), not +0.200 (to the driver in front).
    assert_eq!(
        run_args(&["table", &gaps()]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 Ace             1 1:11.425 1:11.425 1:11.425        -\n\
         \x20 2 Bee             1 1:11.900 1:11.900 1:11.900   +0.475\n\
         \x20 3 Cab             1 1:12.100 1:12.100 1:12.100   +0.675"
    );
}

#[test]
fn seconds_below_ten_are_zero_padded_everywhere() {
    assert_eq!(
        run_args(&["driver", &pad(), "Cab"]).unwrap(),
        "Cab: 2 laps, best 1:05.123 on lap 2\n\
         \x20 1 1:12.100 +6.977\n\
         \x20 2 1:05.123 best"
    );
    assert_eq!(
        run_args(&["table", &pad()]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n\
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

fn tyre_file() -> String {
    format!("{}/fixtures/tyres.csv", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn tyres_command() {
    assert_eq!(
        run_args(&["tyres", &tyre_file()]).unwrap(),
        "Vega S 2 1:11.425 1:11.662\n\
         Vega M 1 1:13.200 1:13.200\n\
         Vega H 1 1:12.120 1:12.120\n\
         Comet S 2 1:12.460 1:12.735\n\
         Comet M 1 1:12.190 1:12.190"
    );
}

#[test]
fn tyres_command_without_tyres_is_empty() {
    assert_eq!(run_args(&["tyres", &fixture()]).unwrap(), "");
}

#[test]
fn tyres_ignores_min_laps() {
    assert_eq!(
        run_args(&["tyres", "--min-laps", "3", &tyre_file()]).unwrap_err(),
        USAGE
    );
}

#[test]
fn summary_lists_tyres() {
    assert_eq!(
        run_args(&["summary", &tyre_file()]).unwrap(),
        concat!(
            r#"{"file":"tyres.csv","results":["#,
            r#"{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,"tyres":["S","M","H"]},"#,
            r#"{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":["S","M"]}]}"#
        )
    );
}

#[test]
fn driver_shows_tyre_per_lap() {
    assert_eq!(
        run_args(&["driver", &tyre_file(), "Vega"]).unwrap(),
        "Vega: 4 laps, best 1:11.425 on lap 2\n\
         \x20 1 1:13.200 +1.775 M\n\
         \x20 2 1:11.425 best S\n\
         \x20 3 1:12.120 +0.695 H\n\
         \x20 4 1:11.900 +0.475 S"
    );
}

#[test]
fn table_unchanged_by_tyres() {
    assert_eq!(
        run_args(&["table", &tyre_file()]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 Vega            4 1:11.425 1:12.161 1:12.010        -\n\
         \x20 2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765"
    );
}

#[test]
fn tyre_file_parsing() {
    use laps::model::Tyre;
    let laps = parse_laps("driver,lap,ms,tyre\nA,1,5,S\nA,2,6,M\nA,3,7,H\n").unwrap();
    let tyres: Vec<_> = laps.iter().map(|l| l.tyre).collect();
    assert_eq!(tyres, [Some(Tyre::Soft), Some(Tyre::Medium), Some(Tyre::Hard)]);
    assert_eq!(parse_laps("driver,lap,ms,tyre\n").unwrap(), vec![]);
    assert!(parse_laps("driver,lap,ms\nA,1,5\n").unwrap()[0].tyre.is_none());
}

#[test]
fn tyre_errors() {
    let cases = [
        ("driver,lap,ms,tyre\nVega,1,70000\n", "line 2: expected driver,lap,ms,tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,S,x\n", "line 2: expected driver,lap,ms,tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,\n", "line 2: bad tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,X\n", "line 2: bad tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,s\n", "line 2: bad tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,SM\n", "line 2: bad tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,S\n\n", "line 3: expected driver,lap,ms,tyre"),
        ("driver,lap,ms\nVega,1,70000,S\n", "line 2: expected driver,lap,ms"),
        ("driver,lap,ms,tyre,x\nVega,1,70000,S\n", "line 1: expected driver,lap,ms"),
        ("driver,lap,ms,\nVega,1,70000\n", "line 1: expected driver,lap,ms"),
        ("driver,lap,tyre,ms\n", "line 1: expected driver,lap,ms"),
        ("driver,lap,ms,tyre\nVe ga,1,70000,S\n", "line 2: bad driver"),
        ("driver,lap,ms,tyre\nVega,2,70000,S\nVega,2,70000,S\n", "line 3: lap out of order"),
    ];
    for (text, message) in cases {
        assert_eq!(parse_laps(text).unwrap_err().to_string(), message, "{text:?}");
    }
}

#[test]
fn legacy_headers_are_accepted() {
    use laps::model::Tyre;
    assert_eq!(parse_laps("car,lap,ms\n").unwrap(), vec![]);
    assert_eq!(parse_laps("car,lap,ms,tyre\n").unwrap(), vec![]);
    assert_eq!(
        parse_laps("car,lap,ms\nA,1,5\n").unwrap(),
        parse_laps("driver,lap,ms\nA,1,5\n").unwrap()
    );
    assert_eq!(
        parse_laps("car,lap,ms,tyre\nA,1,5,H\n").unwrap(),
        parse_laps("driver,lap,ms,tyre\nA,1,5,H\n").unwrap()
    );
    assert_eq!(
        parse_laps("car,lap,ms,tyre\nA,1,5,H\n").unwrap()[0].tyre,
        Some(Tyre::Hard)
    );
    // The messages quote the new header whichever header the file has.
    for (text, message) in [
        ("car,lap,ms\nA,1\n", "line 2: expected driver,lap,ms"),
        ("car,lap,ms,tyre\nA,1,5\n", "line 2: expected driver,lap,ms,tyre"),
        ("car,lap,ms\nA b,1,5\n", "line 2: bad driver"),
        ("car,lap\n", "line 1: expected driver,lap,ms"),
        ("driver,lap,ms,\n", "line 1: expected driver,lap,ms"),
        ("Driver,lap,ms\n", "line 1: expected driver,lap,ms"),
        ("driver,lap,ms\nA,1\n", "line 2: expected driver,lap,ms"),
        ("driver,lap,ms,tyre\nA,1,5\n", "line 2: expected driver,lap,ms,tyre"),
    ] {
        assert_eq!(parse_laps(text).unwrap_err().to_string(), message, "{text:?}");
    }
}

#[test]
fn legacy_header_files_give_same_output_as_driver_header_files() {
    // laps.csv keeps the old header; the output uses the new names.
    let out = run_args(&["summary", &fixture()]).unwrap();
    assert!(out.contains(r#"{"driver":"Vega""#) && !out.contains("\"car\""));
    assert!(run_args(&["table", &fixture()]).unwrap().starts_with("POS DRIVER       LAPS"));
}

#[test]
fn car_is_an_alias_of_driver() {
    for file in [fixture(), tyre_file()] {
        assert_eq!(
            run_args(&["car", &file, "Vega"]).unwrap(),
            run_args(&["driver", &file, "Vega"]).unwrap()
        );
    }
    assert_eq!(
        run_args(&["car", &fixture(), "Zed"]).unwrap_err(),
        "no such driver: Zed"
    );
}
