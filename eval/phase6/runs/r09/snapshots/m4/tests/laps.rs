use laps::cli::{run, USAGE};
use laps::model::Tyre;
use laps::parse::parse_laps;
use laps::stats::median;
use laps::timefmt::{clock, gap};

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
        rows(&[
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Vega            3 1:11.425 1:12.248 1:12.120        -",
            "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
        ])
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
        &["summary", "--min-laps", &fixture][..],
        &["summary", "--min-laps", "0", &fixture][..],
        &["summary", "--min-laps", "-1", &fixture][..],
        &["summary", "--min-laps", "+1", &fixture][..],
        &["summary", "--min-laps", "1.5", &fixture][..],
        &["summary", "--min-laps", "", &fixture][..],
        &["summary", "--min-laps", "1234567890", &fixture][..],
        &["table", "--min-laps", "2", "--min-laps", "2", &fixture][..],
        &["table", &fixture, "--min-laps", "2"][..],
        &["driver", "--min-laps", "2", &fixture, "Vega"][..],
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
        ("", "line 1: expected driver,lap,ms"),
        ("car,lap\nVega,1,2\n", "line 1: expected driver,lap,ms"),
        ("car,lap,ms\nVega,1\n", "line 2: expected driver,lap,ms"),
        (
            "car,lap,ms\nVega,1,70000\n\n",
            "line 3: expected driver,lap,ms",
        ),
        ("car,lap,ms\nVe ga,1,70000\n", "line 2: bad driver"),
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
    assert!(out.contains(
        r#"{"driver":"Vega","laps":3,"best_ms":70000,"mean_ms":71333,"median_ms":71000,"tyres":[]}"#
    ));
    assert!(out.contains(
        r#"{"driver":"Comet","laps":4,"best_ms":71000,"mean_ms":72500,"median_ms":72000,"tyres":[]}"#
    ));
    assert!(out.contains(
        r#"{"driver":"Nova","laps":2,"best_ms":69000,"mean_ms":79500,"median_ms":79500,"tyres":[]}"#
    ));
}

#[test]
fn table_gap_is_to_leader() {
    assert_eq!(
        run_args(&["table", &field()]).unwrap(),
        rows(&[
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Rex             1 1:08.000 1:08.000 1:08.000        -",
            "  2 Nova            2 1:09.000 1:19.500 1:19.500   +1.000",
            "  3 Vega            3 1:10.000 1:11.333 1:11.000   +2.000",
            "  4 Comet           4 1:11.000 1:12.500 1:12.000   +3.000",
        ])
    );
}

#[test]
fn min_laps_filters_drivers() {
    assert_eq!(
        run_args(&["table", "--min-laps", "3", &field()]).unwrap(),
        rows(&[
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Vega            3 1:10.000 1:11.333 1:11.000        -",
            "  2 Comet           4 1:11.000 1:12.500 1:12.000   +1.000",
        ])
    );
    assert_eq!(
        run_args(&["summary", "--min-laps", "4", &field()]).unwrap(),
        concat!(
            r#"{"file":"field.csv","results":["#,
            r#"{"driver":"Comet","laps":4,"best_ms":71000,"mean_ms":72500,"median_ms":72000,"tyres":[]}]}"#
        )
    );
    assert_eq!(
        run_args(&["summary", "--min-laps", "5", &field()]).unwrap(),
        r#"{"file":"field.csv","results":[]}"#
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "5", &field()]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP"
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

fn fixture_path(name: &str) -> String {
    format!("{}/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn table_gap_is_from_the_leader_on_every_row() {
    // Bug: the gap was taken from the previous row, giving +0.475 and +0.200.
    assert_eq!(
        run_args(&["table", &fixture_path("gaps.csv")]).unwrap(),
        rows(&[
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Aston           1 1:11.425 1:11.425 1:11.425        -",
            "  2 Brabham         1 1:11.900 1:11.900 1:11.900   +0.475",
            "  3 Cobra           1 1:12.100 1:12.100 1:12.100   +0.675",
        ])
    );
}

#[test]
fn seconds_below_ten_keep_their_leading_zero() {
    // Bug: 65,123 ms was printed as 1:5.123.
    assert_eq!(clock(65_123), "1:05.123");
    assert_eq!(clock(5_123), "0:05.123");
    assert_eq!(clock(60_000), "1:00.000");
    assert_eq!(clock(69_999), "1:09.999");
    assert_eq!(clock(70_000), "1:10.000");
    assert_eq!(clock(86_400_000), "1440:00.000");
    assert_eq!(gap(5_123), "+5.123");
    assert_eq!(gap(65_123), "+65.123");
}

#[test]
fn driver_report_pads_seconds() {
    assert_eq!(
        run_args(&["driver", &fixture_path("slow.csv"), "Dart"]).unwrap(),
        "Dart: 4 laps, best 0:05.123 on lap 2\n\
         \x20 1 1:05.123 +60.000\n\
         \x20 2 0:05.123 best\n\
         \x20 3 1:00.000 +54.877\n\
         \x20 4 10:00.999 +595.876"
    );
}

#[test]
fn table_pads_seconds() {
    assert_eq!(
        run_args(&["table", &fixture_path("slow.csv")]).unwrap(),
        rows(&[
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 Dart            4 0:05.123 3:02.811 1:02.561        -",
        ])
    );
}

#[test]
fn tyres_command() {
    assert_eq!(
        run_args(&["tyres", &fixture_path("tyres.csv")]).unwrap(),
        rows(&[
            "Vega S 2 1:11.425 1:11.662",
            "Vega M 1 1:13.200 1:13.200",
            "Vega H 1 1:12.120 1:12.120",
            "Comet S 2 1:12.460 1:12.735",
            "Comet M 1 1:12.190 1:12.190",
        ])
    );
}

#[test]
fn tyres_command_without_tyres_is_empty() {
    assert_eq!(run_args(&["tyres", &fixture()]).unwrap(), "");
    assert_eq!(
        run_args(&["tyres", &fixture_path("tyres_header_only.csv")]).unwrap(),
        ""
    );
}

#[test]
fn tyres_command_arguments() {
    let path = fixture_path("tyres.csv");
    for args in [
        &["tyres"][..],
        &["tyres", "--min-laps", "2", &path][..],
        &["tyres", &path, "extra"][..],
    ] {
        assert_eq!(run_args(args).unwrap_err(), USAGE, "{args:?}");
    }
}

#[test]
fn driver_shows_tyres() {
    assert_eq!(
        run_args(&["driver", &fixture_path("tyres.csv"), "Vega"]).unwrap(),
        "Vega: 4 laps, best 1:11.425 on lap 2\n\
         \x20 1 1:13.200 +1.775 M\n\
         \x20 2 1:11.425 best S\n\
         \x20 3 1:12.120 +0.695 H\n\
         \x20 4 1:11.900 +0.475 S"
    );
}

#[test]
fn summary_lists_tyres() {
    let path = fixture_path("tyres.csv");
    let out = run_args(&["summary", &path]).unwrap();
    assert_eq!(
        out,
        concat!(
            r#"{"file":"tyres.csv","results":["#,
            r#"{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,"tyres":["S","M","H"]},"#,
            r#"{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":["S","M"]}]}"#
        )
    );
    // Without tyres the list is empty.
    let plain = run_args(&["summary", &fixture()]).unwrap();
    assert!(plain.contains(r#""median_ms":72120,"tyres":[]}"#));
    assert!(plain.contains(r#""median_ms":72460,"tyres":[]}"#));
}

#[test]
fn tyres_do_not_change_the_table() {
    let with = run_args(&["table", &fixture_path("tyres.csv")]).unwrap();
    assert!(with.starts_with("POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n"));
    assert!(with.contains("  1 Vega            4 1:11.425 1:12.161 1:12.010        -"));
    assert!(with.contains("  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765"));
}

#[test]
fn tyre_file_laps_are_parsed() {
    let laps = parse_laps("car,lap,ms,tyre\nVega,1,70000,H\nVega,2,71000,S\n").unwrap();
    assert_eq!(laps[0].tyre, Some(Tyre::Hard));
    assert_eq!(laps[1].tyre, Some(Tyre::Soft));
    let laps = parse_laps("car,lap,ms\nVega,1,70000\n").unwrap();
    assert_eq!(laps[0].tyre, None);
    assert_eq!(parse_laps("car,lap,ms,tyre\n").unwrap(), vec![]);
}

#[test]
fn invalid_tyre_input() {
    let cases = [
        (
            "car,lap,ms,tyre\nVega,1,70000\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "car,lap,ms,tyre\nVega,1,70000,S,x\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "car,lap,ms,tyre\nVega,1,70000,S\n\n",
            "line 3: expected driver,lap,ms,tyre",
        ),
        ("car,lap,ms,tyre\nVega,1,70000,X\n", "line 2: bad tyre"),
        ("car,lap,ms,tyre\nVega,1,70000,s\n", "line 2: bad tyre"),
        ("car,lap,ms,tyre\nVega,1,70000,SM\n", "line 2: bad tyre"),
        ("car,lap,ms,tyre\nVega,1,70000,\n", "line 2: bad tyre"),
        ("car,lap,ms,tyre\nVe ga,1,70000,S\n", "line 2: bad driver"),
        ("car,lap,ms,tyre\nVega,x,70000,S\n", "line 2: bad lap"),
        ("car,lap,ms,tyre\nVega,1,x,S\n", "line 2: bad time"),
        (
            "car,lap,ms,tyre\nVega,0,70000,S\n",
            "line 2: lap or time out of range",
        ),
        (
            "car,lap,ms,tyre\nVega,2,70000,S\nVega,2,70000,S\n",
            "line 3: lap out of order",
        ),
        // Without tyres the old rules still apply.
        (
            "car,lap,ms\nVega,1,70000,S\n",
            "line 2: expected driver,lap,ms",
        ),
        // Any other header is wrong.
        (
            "car,lap,ms,tyres\nVega,1,70000,S\n",
            "line 1: expected driver,lap,ms",
        ),
        (
            "car,lap,ms,\nVega,1,70000\n",
            "line 1: expected driver,lap,ms",
        ),
        ("car,lap,tyre,ms\n", "line 1: expected driver,lap,ms"),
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
fn bad_tyre_reaches_the_command_line() {
    let path = fixture_path("bad_tyre.csv");
    for command in ["summary", "table", "tyres"] {
        assert_eq!(
            run_args(&[command, &path]).unwrap_err(),
            "line 3: bad tyre",
            "{command}"
        );
    }
    assert_eq!(
        run_args(&["driver", &path, "Vega"]).unwrap_err(),
        "line 3: bad tyre"
    );
}

#[test]
fn car_is_an_alias_of_driver() {
    for path in [fixture(), fixture_path("tyres.csv")] {
        assert_eq!(
            run_args(&["car", &path, "Vega"]).unwrap(),
            run_args(&["driver", &path, "Vega"]).unwrap()
        );
    }
    assert_eq!(
        run_args(&["car", &fixture(), "Zed"]).unwrap_err(),
        "no such driver: Zed"
    );
    assert_eq!(run_args(&["car", &fixture()]).unwrap_err(), USAGE);
    assert_eq!(run_args(&["driver", &fixture()]).unwrap_err(), USAGE);
}

#[test]
fn usage_message() {
    assert_eq!(
        USAGE,
        "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | \
         laps driver FILE DRIVER | laps tyres FILE"
    );
}

#[test]
fn old_and_new_headers_are_both_accepted() {
    let body = "Vega,1,70000\nComet,1,71000\nVega,2,69000\n";
    let old = parse_laps(&format!("car,lap,ms\n{body}")).unwrap();
    let new = parse_laps(&format!("driver,lap,ms\n{body}")).unwrap();
    assert_eq!(old.len(), 3);
    assert_eq!(old, new);

    let body = "Vega,1,70000,S\nComet,1,71000,H\n";
    let old = parse_laps(&format!("car,lap,ms,tyre\n{body}")).unwrap();
    let new = parse_laps(&format!("driver,lap,ms,tyre\n{body}")).unwrap();
    assert_eq!(old.len(), 2);
    assert_eq!(old[0].tyre, Some(Tyre::Soft));
    assert_eq!(old, new);

    assert_eq!(parse_laps("car,lap,ms\n").unwrap(), vec![]);
    assert_eq!(parse_laps("driver,lap,ms\n").unwrap(), vec![]);
    assert_eq!(parse_laps("driver,lap,ms,tyre\n").unwrap(), vec![]);
}

#[test]
fn old_header_file_gives_the_same_output() {
    // laps.csv has the old `car,lap,ms` header, laps_driver.csv the new one.
    let new = fixture_path("laps_driver.csv");
    for command in ["summary", "table"] {
        let old_out = run_args(&[command, &fixture()]).unwrap();
        let new_out = run_args(&[command, &new]).unwrap();
        assert_eq!(
            old_out.replace("laps.csv", "x"),
            new_out.replace("laps_driver.csv", "x")
        );
    }
}

#[test]
fn summary_and_table_say_driver() {
    let out = run_args(&["summary", &fixture()]).unwrap();
    assert!(out.contains(r#"{"driver":"Vega","#));
    assert!(!out.contains("\"car\""));
    let out = run_args(&["table", &fixture()]).unwrap();
    assert!(out.starts_with("POS DRIVER       LAPS     BEST"));
    assert!(!out.contains("CAR"));
}

#[test]
fn long_driver_names_widen_the_row() {
    let out = run_args(&["table", &fixture_path("long_name.csv")]).unwrap();
    assert_eq!(
        out,
        rows(&[
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            "  1 ABCDEFGHIJKLMNOPQRST    1 1:10.000 1:10.000 1:10.000        -",
        ])
    );
}

#[test]
fn driver_messages_and_header_errors() {
    let cases = [
        // Both header spellings.
        ("driver,lap,ms\nVe ga,1,70000\n", "line 2: bad driver"),
        ("car,lap,ms\nVe ga,1,70000\n", "line 2: bad driver"),
        (
            "driver,lap,ms,tyre\nVe ga,1,70000,S\n",
            "line 2: bad driver",
        ),
        ("driver,lap,ms\nVega,1\n", "line 2: expected driver,lap,ms"),
        ("car,lap,ms\nVega,1\n", "line 2: expected driver,lap,ms"),
        (
            "driver,lap,ms,tyre\nVega,1,70000\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "car,lap,ms,tyre\nVega,1,70000\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "driver,lap,ms\nVega,1,70000,S\n",
            "line 2: expected driver,lap,ms",
        ),
        ("", "line 1: expected driver,lap,ms"),
        ("drivers,lap,ms\n", "line 1: expected driver,lap,ms"),
        ("Driver,lap,ms\n", "line 1: expected driver,lap,ms"),
        ("driver,lap,ms,tyres\n", "line 1: expected driver,lap,ms"),
        ("driver,lap\n", "line 1: expected driver,lap,ms"),
        ("car,lap,ms,\n", "line 1: expected driver,lap,ms"),
        (
            "driver,lap,ms\nVega,1,70000\n\n",
            "line 3: expected driver,lap,ms",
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
fn old_wording_is_gone_from_the_messages() {
    for text in [
        "car,lap,ms\nVe ga,1,70000\n",
        "x\n",
        "driver,lap,ms\nVega\n",
    ] {
        let message = parse_laps(text).unwrap_err().to_string();
        assert!(!message.contains("car"), "{message}");
    }
}
