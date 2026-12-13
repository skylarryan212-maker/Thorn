use laps::cli::{run, USAGE};
use laps::parse::parse_laps;
use laps::stats::standings;

fn fixture() -> String {
    format!("{}/fixtures/laps.csv", env!("CARGO_MANIFEST_DIR"))
}

fn uneven() -> String {
    format!("{}/fixtures/uneven.csv", env!("CARGO_MANIFEST_DIR"))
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
    ] {
        assert_eq!(run_args(args).unwrap_err(), USAGE, "{args:?}");
    }
}

#[test]
fn usage_message() {
    assert_eq!(
        USAGE,
        "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE"
    );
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

#[test]
fn clock_always_writes_two_second_digits() {
    assert_eq!(laps::timefmt::clock(9_500), "0:09.500");
    assert_eq!(laps::timefmt::clock(60_000), "1:00.000");
    assert_eq!(laps::timefmt::clock(65_005), "1:05.005");
}

#[test]
fn median_of_one_lap_is_that_lap() {
    let laps = parse_laps("driver,lap,ms\nSolo,1,500\n").unwrap();
    assert_eq!(standings(&laps)[0].median_ms, 500);
}

#[test]
fn median_of_two_laps_rounds_down() {
    // (70000 + 70003) / 2 = 70001.5, rounded down.
    let laps = parse_laps("driver,lap,ms\nDuo,1,70000\nDuo,2,70003\n").unwrap();
    assert_eq!(standings(&laps)[0].median_ms, 70001);
}

#[test]
fn median_of_even_count_is_mean_of_middle_pair() {
    // Sorted: 1, 2, 3, 100. Middle pair 2 and 3 gives 2.5, so 2; the mean is 26.
    let laps = parse_laps("driver,lap,ms\nQuad,1,100\nQuad,2,3\nQuad,3,1\nQuad,4,2\n").unwrap();
    let quad = &standings(&laps)[0];
    assert_eq!(quad.median_ms, 2);
    assert_eq!(quad.mean_ms, 26);
}

#[test]
fn summary_with_min_laps_omits_drivers_with_fewer_laps() {
    assert_eq!(
        run_args(&["summary", "--min-laps", "2", &uneven()]).unwrap(),
        concat!(
            r#"{"file":"uneven.csv","results":["#,
            r#"{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},"#,
            r#"{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}"#
        )
    );
}

#[test]
fn summary_without_min_laps_includes_every_driver() {
    assert_eq!(
        run_args(&["summary", &uneven()]).unwrap(),
        concat!(
            r#"{"file":"uneven.csv","results":["#,
            r#"{"driver":"Ghost","laps":1,"best_ms":60000,"mean_ms":60000,"median_ms":60000,"tyres":[]},"#,
            r#"{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},"#,
            r#"{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}"#
        )
    );
}

#[test]
fn table_without_min_laps_includes_every_driver() {
    assert_eq!(
        run_args(&["table", &uneven()]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 Ghost           1 1:00.000 1:00.000 1:00.000        -\n\
         \x20 2 Vega            3 1:11.425 1:12.248 1:12.120  +11.425\n\
         \x20 3 Comet           3 1:12.190 1:12.553 1:12.460  +12.190"
    );
}

#[test]
fn table_with_min_laps_makes_the_quickest_remaining_driver_the_leader() {
    let expected = "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n\
                    \x20 1 Vega            3 1:11.425 1:12.248 1:12.120        -\n\
                    \x20 2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765";
    assert_eq!(
        run_args(&["table", "--min-laps", "2", &uneven()]).unwrap(),
        expected
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "3", &fixture()]).unwrap(),
        expected
    );
}

#[test]
fn min_laps_above_every_driver_gives_no_results() {
    assert_eq!(
        run_args(&["summary", "--min-laps", "4", &uneven()]).unwrap(),
        r#"{"file":"uneven.csv","results":[]}"#
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "4", &uneven()]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP"
    );
}

#[test]
fn min_laps_accepts_one_to_nine_digits() {
    // "03" is written with two digits and means 3.
    assert_eq!(
        run_args(&["summary", "--min-laps", "03", &uneven()]).unwrap(),
        run_args(&["summary", "--min-laps", "3", &uneven()]).unwrap()
    );
    assert_eq!(
        run_args(&["summary", "--min-laps", "999999999", &fixture()]).unwrap(),
        r#"{"file":"laps.csv","results":[]}"#
    );
}

#[test]
fn min_laps_rejects_anything_but_a_whole_number_from_one() {
    for count in [
        "0",
        "00",
        "-1",
        "+1",
        "1.5",
        "",
        " 1",
        "1 ",
        "x",
        "1000000000",
        "0000000001",
    ] {
        assert_eq!(
            run_args(&["summary", "--min-laps", count, &fixture()]).unwrap_err(),
            USAGE,
            "summary {count:?}"
        );
        assert_eq!(
            run_args(&["table", "--min-laps", count, &fixture()]).unwrap_err(),
            USAGE,
            "table {count:?}"
        );
    }
}

#[test]
fn min_laps_usage_errors() {
    let fixture = fixture();
    for args in [
        &["summary", "--min-laps"][..],
        &["summary", "--min-laps", "2"][..],
        &["table", "--min-laps"][..],
        &["table", "--min-laps", "3"][..],
        &["summary", &fixture, "--min-laps", "2"][..],
        &["table", "--min-laps", "3", &fixture, "extra"][..],
        &["driver", "--min-laps", "2", &fixture, "Vega"][..],
    ] {
        assert_eq!(run_args(args).unwrap_err(), USAGE, "{args:?}");
    }
}

fn table_text(text: &str) -> String {
    let laps = parse_laps(text).unwrap();
    laps::report::table(&standings(&laps))
}

#[test]
fn gap_is_measured_from_the_leader_on_every_row() {
    // Reported bug: rows 2 and 3 showed +0.475 and +0.200 instead of +0.475 and +0.675.
    let table = table_text("driver,lap,ms\nAnn,1,71425\nBen,1,71900\nCy,1,72100\n");
    let gaps: Vec<&str> = table
        .lines()
        .skip(1)
        .map(|line| line.split_whitespace().last().unwrap())
        .collect();
    assert_eq!(gaps, ["-", "+0.475", "+0.675"]);
}

#[test]
fn times_under_ten_seconds_keep_their_leading_zero() {
    // Reported bug: 65,123 ms was printed as 1:5.123.
    let laps = parse_laps("driver,lap,ms\nZed,1,65123\n").unwrap();
    assert_eq!(laps::report::table(&standings(&laps)), "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n  1 Zed             1 1:05.123 1:05.123 1:05.123        -");
    assert_eq!(
        laps::report::driver_report(&laps, "Zed").unwrap(),
        "Zed: 1 laps, best 1:05.123 on lap 1\n  1 1:05.123 best"
    );
}

fn tyres() -> String {
    format!("{}/fixtures/tyres.csv", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn summary_lists_the_tyres_each_driver_used() {
    assert_eq!(
        run_args(&["summary", &tyres()]).unwrap(),
        concat!(
            r#"{"file":"tyres.csv","results":["#,
            r#"{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,"tyres":["S","M","H"]},"#,
            r#"{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":["S","M"]}]}"#
        )
    );
}

#[test]
fn driver_shows_each_laps_tyre() {
    assert_eq!(
        run_args(&["driver", &tyres(), "Vega"]).unwrap(),
        "Vega: 4 laps, best 1:11.425 on lap 2\n\
         \x20 1 1:13.200 +1.775 M\n\
         \x20 2 1:11.425 best S\n\
         \x20 3 1:12.120 +0.695 H\n\
         \x20 4 1:11.900 +0.475 S"
    );
}

#[test]
fn tyres_reports_each_driver_and_tyre_in_summary_order() {
    assert_eq!(
        run_args(&["tyres", &tyres()]).unwrap(),
        "Vega S 2 1:11.425 1:11.662\n\
         Vega M 1 1:13.200 1:13.200\n\
         Vega H 1 1:12.120 1:12.120\n\
         Comet S 2 1:12.460 1:12.735\n\
         Comet M 1 1:12.190 1:12.190"
    );
}

#[test]
fn tyres_mean_is_rounded_down() {
    // Vega on soft: (71425 + 71900) / 2 = 71662.5, so 71662.
    let laps = parse_laps(&std::fs::read_to_string(tyres()).unwrap()).unwrap();
    let vega_soft = laps::stats::tyre_standings(&laps)
        .into_iter()
        .find(|t| t.driver == "Vega" && t.tyre == laps::model::Tyre::Soft)
        .unwrap();
    assert_eq!(vega_soft.mean_ms, 71662);
}

#[test]
fn tyres_is_empty_for_a_file_without_tyres() {
    assert_eq!(run_args(&["tyres", &fixture()]).unwrap(), "");
}

#[test]
fn tyres_ignores_min_laps() {
    assert_eq!(
        run_args(&["tyres", "--min-laps", "2", &tyres()]).unwrap_err(),
        USAGE
    );
}

#[test]
fn tyres_binary_prints_nothing_for_a_file_without_tyres() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_laps"))
        .args(["tyres", &fixture()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stdout.is_empty(), "{:?}", output.stdout);
}

#[test]
fn tyre_header_with_three_field_record_is_an_error() {
    let cases = [
        (
            "driver,lap,ms,tyre\nVega,1,70000\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "driver,lap,ms,tyre\nVega,1,70000,S,x\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        ("driver,lap,ms,tyre\nVega,1,70000,\n", "line 2: bad tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,s\n", "line 2: bad tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,SS\n", "line 2: bad tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,X\n", "line 2: bad tyre"),
        (
            "driver,lap,ms,tyre\nVega,1,70000,S\nVega,2,70000,Q\n",
            "line 3: bad tyre",
        ),
        (
            "driver,lap,ms\nVega,1,70000,S\n",
            "line 2: expected driver,lap,ms",
        ),
        (
            "driver,lap,ms,tyres\nVega,1,70000,S\n",
            "line 1: expected driver,lap,ms",
        ),
        ("driver,lap,ms,tyre,x\n", "line 1: expected driver,lap,ms"),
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
fn tyre_header_with_no_records_is_valid() {
    assert_eq!(parse_laps("driver,lap,ms,tyre\n").unwrap(), vec![]);
}

#[test]
fn tyre_file_records_carry_their_tyre() {
    let laps = parse_laps("driver,lap,ms,tyre\nVega,1,70000,H\nVega,2,70100,S\n").unwrap();
    assert_eq!(laps[0].tyre, Some(laps::model::Tyre::Hard));
    assert_eq!(laps[1].tyre, Some(laps::model::Tyre::Soft));
    let plain = parse_laps("driver,lap,ms\nVega,1,70000\n").unwrap();
    assert_eq!(plain[0].tyre, None);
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
fn older_car_headers_are_still_accepted() {
    let plain = parse_laps("car,lap,ms\nVega,1,70000\n").unwrap();
    assert_eq!(plain, parse_laps("driver,lap,ms\nVega,1,70000\n").unwrap());
    let tyred = parse_laps("car,lap,ms,tyre\nVega,1,70000,S\n").unwrap();
    assert_eq!(
        tyred,
        parse_laps("driver,lap,ms,tyre\nVega,1,70000,S\n").unwrap()
    );
    assert_eq!(tyred[0].driver, "Vega");
}

#[test]
fn errors_quote_the_driver_header_even_for_older_files() {
    let cases = [
        ("car,lap\nVega,1,2\n", "line 1: expected driver,lap,ms"),
        ("car,lap,ms\nVega,1\n", "line 2: expected driver,lap,ms"),
        (
            "car,lap,ms\nVega,1,70000,S\n",
            "line 2: expected driver,lap,ms",
        ),
        (
            "car,lap,ms,tyre\nVega,1,70000\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        ("car,lap,ms\nVe ga,1,70000\n", "line 2: bad driver"),
        ("car,lap,ms,tyre\nVega,1,70000,x\n", "line 2: bad tyre"),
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
fn driver_header_messages_do_not_mention_car() {
    for text in [
        "",
        "driver,lap,ms\nVega,1\n",
        "driver,lap,ms,tyre\nVega,1,70000\n",
        "driver,lap,ms\nVe ga,1,70000\n",
    ] {
        let message = parse_laps(text).unwrap_err().to_string();
        assert!(!message.contains("car"), "{message}");
    }
}
