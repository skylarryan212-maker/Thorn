use laps::cli::{run, USAGE};
use laps::parse::parse_laps;

fn fixture() -> String {
    format!("{}/fixtures/laps.csv", env!("CARGO_MANIFEST_DIR"))
}

fn uneven() -> String {
    format!("{}/fixtures/uneven.csv", env!("CARGO_MANIFEST_DIR"))
}

fn tyres_fixture() -> String {
    format!("{}/fixtures/tyres.csv", env!("CARGO_MANIFEST_DIR"))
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
        .join("\n")
    );
}

#[test]
fn table_gaps_are_measured_from_the_leader() {
    let gaps = format!("{}/fixtures/gaps.csv", env!("CARGO_MANIFEST_DIR"));
    assert_eq!(
        run_args(&["table", &gaps]).unwrap(),
        [
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Alpha           1 1:11.425 1:11.425 1:11.425        -",
            "  2 Bravo           1 1:11.900 1:11.900 1:11.900   +0.475",
            "  3 Charlie         1 1:12.100 1:12.100 1:12.100   +0.675",
        ]
        .join("\n")
    );
}

#[test]
fn driver_shows_seconds_with_leading_zero() {
    assert_eq!(
        run_args(&["driver", &uneven(), "Ace"]).unwrap(),
        "Ace: 1 laps, best 1:09.000 on lap 1\n  1 1:09.000 best"
    );
}

#[test]
fn table_with_min_laps_keeps_drivers_with_enough_laps() {
    assert_eq!(
        run_args(&["table", "--min-laps", "3", &fixture()]).unwrap(),
        [
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Vega            3 1:11.425 1:12.248 1:12.120        -",
            "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
        ]
        .join("\n")
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "4", &fixture()]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP"
    );
}

#[test]
fn summary_without_min_laps_lists_every_driver() {
    assert_eq!(
        run_args(&["summary", "--min-laps", "1", &uneven()]).unwrap(),
        run_args(&["summary", &uneven()]).unwrap()
    );
}

#[test]
fn summary_of_uneven_laps() {
    assert_eq!(
        run_args(&["summary", &uneven()]).unwrap(),
        concat!(
            r#"{"file":"uneven.csv","results":["#,
            r#"{"driver":"Ace","laps":1,"best_ms":69000,"mean_ms":69000,"median_ms":69000,"tyres":[]},"#,
            r#"{"driver":"Bolt","laps":2,"best_ms":70000,"mean_ms":70500,"median_ms":70500,"tyres":[]},"#,
            r#"{"driver":"Dune","laps":2,"best_ms":70001,"mean_ms":70001,"median_ms":70001,"tyres":[]},"#,
            r#"{"driver":"Cruz","laps":4,"best_ms":70500,"mean_ms":70650,"median_ms":70650,"tyres":[]}]}"#
        )
    );
}

#[test]
fn summary_with_min_laps_drops_short_drivers() {
    assert_eq!(
        run_args(&["summary", "--min-laps", "2", &uneven()]).unwrap(),
        concat!(
            r#"{"file":"uneven.csv","results":["#,
            r#"{"driver":"Bolt","laps":2,"best_ms":70000,"mean_ms":70500,"median_ms":70500,"tyres":[]},"#,
            r#"{"driver":"Dune","laps":2,"best_ms":70001,"mean_ms":70001,"median_ms":70001,"tyres":[]},"#,
            r#"{"driver":"Cruz","laps":4,"best_ms":70500,"mean_ms":70650,"median_ms":70650,"tyres":[]}]}"#
        )
    );
    assert_eq!(
        run_args(&["summary", "--min-laps", "5", &uneven()]).unwrap(),
        r#"{"file":"uneven.csv","results":[]}"#
    );
}

#[test]
fn table_of_uneven_laps() {
    assert_eq!(
        run_args(&["table", &uneven()]).unwrap(),
        [
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Ace             1 1:09.000 1:09.000 1:09.000        -",
            "  2 Bolt            2 1:10.000 1:10.500 1:10.500   +1.000",
            "  3 Dune            2 1:10.001 1:10.001 1:10.001   +1.001",
            "  4 Cruz            4 1:10.500 1:10.650 1:10.650   +1.500",
        ]
        .join("\n")
    );
}

#[test]
fn table_with_min_laps_measures_gap_from_the_remaining_leader() {
    // Ace is left out, so Bolt leads and every gap is measured from Bolt.
    assert_eq!(
        run_args(&["table", "--min-laps", "2", &uneven()]).unwrap(),
        [
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Bolt            2 1:10.000 1:10.500 1:10.500        -",
            "  2 Dune            2 1:10.001 1:10.001 1:10.001   +0.001",
            "  3 Cruz            4 1:10.500 1:10.650 1:10.650   +0.500",
        ]
        .join("\n")
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "3", &uneven()]).unwrap(),
        [
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Cruz            4 1:10.500 1:10.650 1:10.650        -",
        ]
        .join("\n")
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "5", &uneven()]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP"
    );
}

#[test]
fn min_laps_accepts_leading_zeros_and_nine_digits() {
    assert_eq!(
        run_args(&["summary", "--min-laps", "02", &uneven()]).unwrap(),
        run_args(&["summary", "--min-laps", "2", &uneven()]).unwrap()
    );
    assert_eq!(
        run_args(&["summary", "--min-laps", "999999999", &uneven()]).unwrap(),
        r#"{"file":"uneven.csv","results":[]}"#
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
fn driver_with_tyres_shows_each_laps_tyre() {
    assert_eq!(
        run_args(&["driver", &tyres_fixture(), "Vega"]).unwrap(),
        "Vega: 4 laps, best 1:11.425 on lap 2\n\
         \x20 1 1:13.200 +1.775 M\n\
         \x20 2 1:11.425 best S\n\
         \x20 3 1:12.120 +0.695 H\n\
         \x20 4 1:11.900 +0.475 S"
    );
}

#[test]
fn summary_with_tyres_lists_each_drivers_tyres() {
    assert_eq!(
        run_args(&["summary", &tyres_fixture()]).unwrap(),
        concat!(
            r#"{"file":"tyres.csv","results":["#,
            r#"{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,"tyres":["S","M","H"]},"#,
            r#"{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":["S","M"]}]}"#
        )
    );
}

#[test]
fn table_with_tyres_has_no_tyre_column() {
    assert_eq!(
        run_args(&["table", &tyres_fixture()]).unwrap(),
        [
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Vega            4 1:11.425 1:12.161 1:12.010        -",
            "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
        ]
        .join("\n")
    );
}

#[test]
fn tyres_lists_each_driver_and_tyre() {
    assert_eq!(
        run_args(&["tyres", &tyres_fixture()]).unwrap(),
        [
            "Vega S 2 1:11.425 1:11.662",
            "Vega M 1 1:13.200 1:13.200",
            "Vega H 1 1:12.120 1:12.120",
            "Comet S 2 1:12.460 1:12.735",
            "Comet M 1 1:12.190 1:12.190",
        ]
        .join("\n")
    );
}

#[test]
fn tyres_prints_nothing_without_tyres() {
    assert_eq!(run_args(&["tyres", &fixture()]).unwrap(), "");
    assert_eq!(run_args(&["tyres", &uneven()]).unwrap(), "");
}

#[test]
fn unknown_driver() {
    assert_eq!(
        run_args(&["driver", &fixture(), "Zed"]).unwrap_err(),
        "no such driver: Zed"
    );
}

#[test]
fn car_is_an_alias_of_driver() {
    assert_eq!(
        run_args(&["car", &fixture(), "Vega"]).unwrap(),
        run_args(&["driver", &fixture(), "Vega"]).unwrap()
    );
    assert_eq!(
        run_args(&["car", &fixture(), "Zed"]).unwrap_err(),
        "no such driver: Zed"
    );
    assert_eq!(run_args(&["car", &fixture()]).unwrap_err(), USAGE);
}

#[test]
fn usage() {
    let fixture = fixture();
    for args in [
        &[][..],
        &["summary"][..],
        &["table", "a", "b"][..],
        &["lap", &fixture][..],
        &["summary", "--min-laps", "3"][..],
        &["summary", "--min-laps"][..],
        &["summary", &fixture, "--min-laps", "3"][..],
        &["table", "--min-laps", "3", &fixture, "extra"][..],
        &["driver", "--min-laps", "2", &fixture, "Vega"][..],
        &["driver", "--min-laps", &fixture][..],
        &["tyres"][..],
        &["tyres", "a", "b"][..],
        &["tyres", "--min-laps", "2", &fixture][..],
        &["tyres", "--min-laps"][..],
    ] {
        assert_eq!(run_args(args).unwrap_err(), USAGE, "{args:?}");
    }
}

#[test]
fn usage_message_lists_every_command() {
    assert_eq!(
        USAGE,
        "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE"
    );
}

#[test]
fn min_laps_must_be_a_whole_number_from_one() {
    let fixture = fixture();
    for count in [
        "0",
        "00",
        "",
        "-1",
        "+1",
        "1.5",
        "x",
        " 2",
        "1234567890",
        "9999999999",
    ] {
        for command in ["summary", "table"] {
            assert_eq!(
                run_args(&[command, "--min-laps", count, &fixture]).unwrap_err(),
                USAGE,
                "{command} --min-laps {count:?}"
            );
        }
    }
}

#[test]
fn unreadable_file() {
    assert_eq!(
        run_args(&["summary", "missing.csv"]).unwrap_err(),
        "cannot read missing.csv"
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "2", "missing.csv"]).unwrap_err(),
        "cannot read missing.csv"
    );
    assert_eq!(
        run_args(&["tyres", "missing.csv"]).unwrap_err(),
        "cannot read missing.csv"
    );
}

#[test]
fn old_car_headers_are_still_accepted() {
    use laps::model::{Lap, Tyre};
    assert_eq!(
        parse_laps("car,lap,ms\nVega,1,70000\n").unwrap(),
        vec![Lap {
            driver: "Vega".to_string(),
            number: 1,
            ms: 70000,
            tyre: None,
        }]
    );
    assert_eq!(
        parse_laps("car,lap,ms,tyre\nVega,1,70000,S\n").unwrap(),
        vec![Lap {
            driver: "Vega".to_string(),
            number: 1,
            ms: 70000,
            tyre: Some(Tyre::Soft),
        }]
    );
    assert_eq!(parse_laps("car,lap,ms\n").unwrap(), vec![]);
}

#[test]
fn old_car_headers_report_the_new_names_in_errors() {
    let cases = [
        ("car,lap\nVega,1,2\n", "line 1: expected driver,lap,ms"),
        ("car,lap,ms\nVega,1\n", "line 2: expected driver,lap,ms"),
        (
            "car,lap,ms,tyre\nVega,1,70000\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        ("car,lap,ms\nVe ga,1,70000\n", "line 2: bad driver"),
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
fn header_only() {
    assert_eq!(parse_laps("driver,lap,ms\n").unwrap(), vec![]);
    assert_eq!(parse_laps("driver,lap,ms,tyre\n").unwrap(), vec![]);
}

#[test]
fn invalid_input() {
    let cases = [
        ("", "line 1: expected driver,lap,ms"),
        ("driver,lap\nVega,1,2\n", "line 1: expected driver,lap,ms"),
        (
            "driver,lap,ms,tyres\nVega,1,70000,S\n",
            "line 1: expected driver,lap,ms",
        ),
        ("driver,lap,ms,tyre,\n", "line 1: expected driver,lap,ms"),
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
        (
            "driver,lap,ms\nVega,1,70000,S\n",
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
fn invalid_input_with_tyres() {
    let cases = [
        (
            "driver,lap,ms,tyre\nVega,1,70000\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "driver,lap,ms,tyre\nVega,1,70000,S,M\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "driver,lap,ms,tyre\nVega,1,70000,S\n\n",
            "line 3: expected driver,lap,ms,tyre",
        ),
        ("driver,lap,ms,tyre\nVega,1,70000,X\n", "line 2: bad tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,s\n", "line 2: bad tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,\n", "line 2: bad tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,SS\n", "line 2: bad tyre"),
        (
            "driver,lap,ms,tyre\nVe ga,1,70000,S\n",
            "line 2: bad driver",
        ),
        (
            "driver,lap,ms,tyre\nVega,1,0,S\n",
            "line 2: lap or time out of range",
        ),
        (
            "driver,lap,ms,tyre\nVega,1,70000,S\nVega,1,71000,M\n",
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
fn parses_tyres_per_lap() {
    use laps::model::{Lap, Tyre};
    assert_eq!(
        parse_laps("driver,lap,ms,tyre\nVega,1,70000,H\nComet,1,71000,S\n").unwrap(),
        vec![
            Lap {
                driver: "Vega".to_string(),
                number: 1,
                ms: 70000,
                tyre: Some(Tyre::Hard),
            },
            Lap {
                driver: "Comet".to_string(),
                number: 1,
                ms: 71000,
                tyre: Some(Tyre::Soft),
            },
        ]
    );
}
