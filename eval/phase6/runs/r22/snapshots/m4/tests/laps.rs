use laps::cli::{run, USAGE};
use laps::model::Tyre;
use laps::parse::parse_laps;
use laps::report::table as render_table;
use laps::stats::standings;

fn fixture() -> String {
    format!("{}/fixtures/laps.csv", env!("CARGO_MANIFEST_DIR"))
}

fn run_args(args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    run(&args).map_err(|e| e.to_string())
}

/// A lap file in which every lap belongs to driver `Ash`.
fn ash_csv(times: &[u32]) -> String {
    let mut text = String::from("driver,lap,ms\n");
    for (index, ms) in times.iter().enumerate() {
        text.push_str(&format!("Ash,{},{ms}\n", index + 1));
    }
    text
}

/// The median lap time that `standings` reports for `Ash`.
fn ash_median(times: &[u32]) -> u32 {
    standings(&parse_laps(&ash_csv(times)).unwrap(), 1)[0].median_ms
}

/// The table for `csv` with each driver needing `min_laps` laps, split into fields per line.
fn table_text(csv: &str, min_laps: usize) -> String {
    render_table(&standings(&parse_laps(csv).unwrap(), min_laps))
}

fn fields(text: &str) -> Vec<Vec<&str>> {
    text.lines()
        .map(|line| line.split_whitespace().collect())
        .collect()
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

/// The tyre fixture: Vega on M, S, H, S; Comet on S, S, M.
fn tyre_fixture() -> String {
    format!("{}/fixtures/tyres.csv", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn summary_with_tyres() {
    assert_eq!(
        run_args(&["summary", &tyre_fixture()]).unwrap(),
        concat!(
            r#"{"file":"tyres.csv","results":["#,
            r#"{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,"tyres":["S","M","H"]},"#,
            r#"{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":["S","M"]}]}"#
        )
    );
    // Tyres are listed per driver, so --min-laps can drop a driver and keep the others' tyres.
    assert_eq!(
        run_args(&["summary", "--min-laps", "4", &tyre_fixture()]).unwrap(),
        concat!(
            r#"{"file":"tyres.csv","results":["#,
            r#"{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,"tyres":["S","M","H"]}]}"#
        )
    );
}

#[test]
fn driver_with_tyres() {
    assert_eq!(
        run_args(&["driver", &tyre_fixture(), "Vega"]).unwrap(),
        "Vega: 4 laps, best 1:11.425 on lap 2\n\
         \x20 1 1:13.200 +1.775 M\n\
         \x20 2 1:11.425 best S\n\
         \x20 3 1:12.120 +0.695 H\n\
         \x20 4 1:11.900 +0.475 S"
    );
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
fn tyres_command_prints_nothing_without_tyres() {
    assert_eq!(run_args(&["tyres", &fixture()]).unwrap(), "");
}

#[test]
fn tyre_data_is_parsed() {
    let laps = parse_laps("driver,lap,ms,tyre\nVega,1,70000,H\nVega,2,70100,S\n").unwrap();
    assert_eq!(laps[0].tyre, Some(Tyre::Hard));
    assert_eq!(laps[1].tyre, Some(Tyre::Soft));
    let laps = parse_laps("driver,lap,ms\nVega,1,70000\n").unwrap();
    assert_eq!(laps[0].tyre, None);
    // A file with tyres but no laps is valid.
    assert_eq!(parse_laps("driver,lap,ms,tyre\n").unwrap(), vec![]);
}

#[test]
fn tyre_stats_order() {
    let laps = parse_laps(&std::fs::read_to_string(tyre_fixture()).unwrap()).unwrap();
    let stats = laps::stats::tyre_stats(&laps);
    let order: Vec<(&str, &str)> = stats
        .iter()
        .map(|s| (s.driver.as_str(), s.tyre.as_str()))
        .collect();
    assert_eq!(
        order,
        [
            ("Vega", "S"),
            ("Vega", "M"),
            ("Vega", "H"),
            ("Comet", "S"),
            ("Comet", "M")
        ]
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
fn car_is_an_alias_of_driver() {
    assert_eq!(
        run_args(&["car", &fixture(), "Vega"]).unwrap(),
        run_args(&["driver", &fixture(), "Vega"]).unwrap()
    );
    assert_eq!(
        run_args(&["car", &fixture(), "Zed"]).unwrap_err(),
        "no such driver: Zed"
    );
}

#[test]
fn usage() {
    assert_eq!(
        USAGE,
        "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE"
    );
    let fixture = fixture();
    for args in [
        &[][..],
        &["summary"][..],
        &["table", "a", "b"][..],
        &["lap", &fixture][..],
        &["summary", "--min-laps", "3"][..],
        &["summary", "--min-laps", &fixture][..],
        &["summary", &fixture, "--min-laps", "3"][..],
        &["driver", "--min-laps", "3", &fixture, "Vega"][..],
        &["driver", &fixture, "Vega", "--min-laps", "3"][..],
        &["tyres"][..],
        &["tyres", &fixture, "extra"][..],
        &["tyres", "--min-laps", "3", &fixture][..],
        &["driver", &fixture][..],
        &["car", "--min-laps", "3", &fixture, "Vega"][..],
        &["car", &fixture][..],
    ] {
        assert_eq!(run_args(args).unwrap_err(), USAGE, "{args:?}");
    }
}

#[test]
fn min_laps_rejects_bad_values() {
    let fixture = fixture();
    for n in [
        "0",
        "000000000",
        "",
        "+3",
        "-1",
        "3x",
        "3.0",
        " 3",
        "1000000000",
        "abc",
    ] {
        for command in ["summary", "table"] {
            assert_eq!(
                run_args(&[command, "--min-laps", n, &fixture]).unwrap_err(),
                USAGE,
                "{command} {n:?}"
            );
        }
    }
    // The value is checked before the file is read.
    assert_eq!(
        run_args(&["summary", "--min-laps", "0", "missing.csv"]).unwrap_err(),
        USAGE
    );
}

#[test]
fn min_laps_on_fixture() {
    let fixture = fixture();
    // Every driver in the fixture has 3 laps, so 1 to 3 leaves the output unchanged.
    for n in ["1", "2", "3", "03", "000000003"] {
        assert_eq!(
            run_args(&["summary", "--min-laps", n, &fixture]).unwrap(),
            run_args(&["summary", &fixture]).unwrap(),
            "summary {n}"
        );
        assert_eq!(
            run_args(&["table", "--min-laps", n, &fixture]).unwrap(),
            run_args(&["table", &fixture]).unwrap(),
            "table {n}"
        );
    }
    assert_eq!(
        run_args(&["table", "--min-laps", "3", &fixture]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 Vega            3 1:11.425 1:12.248 1:12.120        -\n\
         \x20 2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765"
    );
    // Nobody has 4 laps: no results, and the table has only its header.
    assert_eq!(
        run_args(&["summary", "--min-laps", "4", &fixture]).unwrap(),
        r#"{"file":"laps.csv","results":[]}"#
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "4", &fixture]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP"
    );
}

#[test]
fn min_laps_leader_is_quickest_remaining_driver() {
    let csv = "driver,lap,ms\nFast,1,60000\nSlow,1,70000\nSlow,2,70000\nSlow,3,70000\n";

    let text = table_text(csv, 1);
    let all = fields(&text);
    assert_eq!(
        all[1],
        ["1", "Fast", "1", "1:00.000", "1:00.000", "1:00.000", "-"]
    );
    assert_eq!(
        all[2],
        ["2", "Slow", "3", "1:10.000", "1:10.000", "1:10.000", "+10.000"]
    );

    // Fast has one lap, so it is left out and Slow leads.
    let text = table_text(csv, 2);
    let filtered = fields(&text);
    assert_eq!(filtered.len(), 2);
    assert_eq!(
        filtered[1],
        ["1", "Slow", "3", "1:10.000", "1:10.000", "1:10.000", "-"]
    );
}

#[test]
fn clock_format() {
    assert_eq!(laps::timefmt::clock(0), "0:00.000");
    assert_eq!(laps::timefmt::clock(5_007), "0:05.007");
    assert_eq!(laps::timefmt::clock(60_000), "1:00.000");
    assert_eq!(laps::timefmt::clock(71_425), "1:11.425");
    assert_eq!(laps::timefmt::clock(3_599_999), "59:59.999");
    // Seconds below ten keep their leading zero.
    assert_eq!(laps::timefmt::clock(65_123), "1:05.123");
    assert_eq!(laps::timefmt::clock(9_999), "0:09.999");
    assert_eq!(laps::timefmt::clock(10_000), "0:10.000");
}

#[test]
fn gap_is_measured_from_leader() {
    let csv = "driver,lap,ms\nA,1,60000\nB,1,61000\nC,1,62000\n";
    let text = table_text(csv, 1);
    let rows = fields(&text);
    assert_eq!(rows[1][6], "-");
    assert_eq!(rows[2][6], "+1.000");
    assert_eq!(rows[3][6], "+2.000");
}

#[test]
fn gap_from_leader_reported_case() {
    // Best laps 1:11.425, 1:11.900 and 1:12.100. The third row's gap must be
    // measured from the leader (+0.675), not from the second row (+0.200).
    let csv = "driver,lap,ms\nA,1,71425\nB,1,71900\nC,1,72100\n";
    let text = table_text(csv, 1);
    let rows = fields(&text);
    assert_eq!(rows[1][3..], ["1:11.425", "1:11.425", "1:11.425", "-"]);
    assert_eq!(rows[2][6], "+0.475");
    assert_eq!(rows[3][6], "+0.675");
}

#[test]
fn sub_ten_second_times_keep_leading_zero() {
    // The table prints best, mean and median times for every driver.
    let csv = "driver,lap,ms\nA,1,65123\nB,1,71425\n";
    let text = table_text(csv, 1);
    let rows = fields(&text);
    assert_eq!(rows[1][3..], ["1:05.123", "1:05.123", "1:05.123", "-"]);
    assert_eq!(rows[2][6], "+6.302");

    // The driver report prints each lap's time.
    let laps = parse_laps("driver,lap,ms\nA,1,65123\nA,2,71425\n").unwrap();
    assert_eq!(
        laps::report::driver_report(&laps, "A").unwrap(),
        "A: 2 laps, best 1:05.123 on lap 1\n  1 1:05.123 best\n  2 1:11.425 +6.302"
    );
}

#[test]
fn median_lap() {
    // Odd count: the middle time once sorted.
    assert_eq!(ash_median(&[60005, 60001, 60009]), 60005);
    // Even count: mean of the two middle times, 60002.5 rounded down.
    assert_eq!(ash_median(&[60001, 60004, 60002, 60003]), 60002);
    // Two laps: 1.5 rounded down.
    assert_eq!(ash_median(&[1, 2]), 1);
    // The median is not the mean: mean is 34.
    assert_eq!(ash_median(&[1, 1, 100]), 1);
    // A single lap is its own median.
    assert_eq!(ash_median(&[70000]), 70000);
    assert_eq!(ash_median(&[86_400_000, 86_400_000]), 86_400_000);
}

#[test]
fn both_header_forms_are_accepted() {
    for text in [
        "driver,lap,ms\nVega,1,70000\n",
        "car,lap,ms\nVega,1,70000\n",
    ] {
        let laps = parse_laps(text).unwrap();
        assert_eq!(laps[0].driver, "Vega");
        assert_eq!(laps[0].tyre, None);
    }
    for text in [
        "driver,lap,ms,tyre\nVega,1,70000,S\n",
        "car,lap,ms,tyre\nVega,1,70000,S\n",
    ] {
        let laps = parse_laps(text).unwrap();
        assert_eq!(laps[0].driver, "Vega");
        assert_eq!(laps[0].tyre, Some(Tyre::Soft));
    }
    assert_eq!(parse_laps("driver,lap,ms,tyre\n").unwrap(), vec![]);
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
        ("car,lap,ms\nVe ga,1,70000\n", "line 2: bad driver"),
        ("car,lap,ms\nVega,1\n", "line 2: expected driver,lap,ms"),
        (
            "driver,lap,ms\nVega,1,70000,S\n",
            "line 2: expected driver,lap,ms",
        ),
        (
            "car,lap,ms,tyre\nVega,1,70000\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "driver,lap,ms,tyre\nVega,1,70000\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        ("car,lap,ms,tyre\nVega,1,70000,q\n", "line 2: bad tyre"),
        ("driver,lap,Ms\n", "line 1: expected driver,lap,ms"),
        ("driver,lap,ms\nVega,one,70000\n", "line 2: bad lap"),
        ("driver,lap,ms\nVega,1,-5\n", "line 2: bad time"),
        ("driver,lap,ms,Tyre\n", "line 1: expected driver,lap,ms"),
        (
            "driver,lap,ms,tyre\nVega,1,70000\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "driver,lap,ms,tyre\nVega,1,70000,S,x\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "driver,lap,ms\nVega,1,70000,S\n",
            "line 2: expected driver,lap,ms",
        ),
        ("driver,lap,ms,tyre\nVega,1,70000,s\n", "line 2: bad tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,\n", "line 2: bad tyre"),
        ("driver,lap,ms,tyre\nVega,1,70000,SS\n", "line 2: bad tyre"),
        (
            "driver,lap,ms,tyre\nVega,1,70000,S\nVega,2,70100,X\n",
            "line 3: bad tyre",
        ),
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
fn unreadable_file() {
    assert_eq!(
        run_args(&["summary", "missing.csv"]).unwrap_err(),
        "cannot read missing.csv"
    );
}
