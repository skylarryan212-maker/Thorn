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

fn temp_file(name: &str, text: &str) -> String {
    let dir = std::env::temp_dir().join(format!("laps-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn median_odd_and_even() {
    let path = temp_file(
        "median.csv",
        "driver,lap,ms\nA,1,300\nA,2,100\nA,3,200\nB,1,100\nB,2,201\nC,1,86400000\nC,2,86400000\n",
    );
    assert_eq!(
        run_args(&["summary", &path]).unwrap(),
        concat!(
            r#"{"file":"median.csv","results":["#,
            r#"{"driver":"A","laps":3,"best_ms":100,"mean_ms":200,"median_ms":200,"tyres":[]},"#,
            r#"{"driver":"B","laps":2,"best_ms":100,"mean_ms":150,"median_ms":150,"tyres":[]},"#,
            r#"{"driver":"C","laps":2,"best_ms":86400000,"mean_ms":86400000,"median_ms":86400000,"tyres":[]}]}"#
        )
    );
}

#[test]
fn min_laps_filters_and_changes_leader() {
    let path = temp_file(
        "min.csv",
        "driver,lap,ms\nFast,1,60000\nSlow,1,70000\nSlow,2,71000\n",
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "2", &path]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 Slow            2 1:10.000 1:10.500 1:10.500        -"
    );
    assert_eq!(
        run_args(&["summary", "--min-laps", "1", &path]).unwrap(),
        run_args(&["summary", &path]).unwrap()
    );
    assert_eq!(
        run_args(&["summary", "--min-laps", "3", &path]).unwrap(),
        r#"{"file":"min.csv","results":[]}"#
    );
    assert_eq!(
        run_args(&["table", "--min-laps", "000000002", &path]).unwrap(),
        run_args(&["table", "--min-laps", "2", &path]).unwrap()
    );
}

#[test]
fn bad_min_laps() {
    let fixture = fixture();
    for n in [
        "0",
        "-1",
        "+1",
        "",
        "x",
        "1.5",
        "1234567890",
        "0000000000",
        " 1",
    ] {
        assert_eq!(
            run_args(&["table", "--min-laps", n, &fixture]).unwrap_err(),
            USAGE,
            "{n:?}"
        );
    }
    for args in [
        &["table", "--min-laps", &fixture][..],
        &["summary", "--min-laps", "2"][..],
        &["summary", "--min-laps", "2", "--min-laps", "2", &fixture][..],
        &["summary", &fixture, "--min-laps", "2"][..],
        &["driver", "--min-laps", "2", &fixture, "Vega"][..],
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
        &["tyres", "--min-laps", "2", &fixture][..],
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

#[test]
fn gap_is_from_the_leader() {
    let path = temp_file(
        "gap.csv",
        "driver,lap,ms\nA,1,71425\nB,1,71900\nC,1,72100\nD,1,72100\n",
    );
    assert_eq!(
        run_args(&["table", &path]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 A               1 1:11.425 1:11.425 1:11.425        -\n\
         \x20 2 B               1 1:11.900 1:11.900 1:11.900   +0.475\n\
         \x20 3 C               1 1:12.100 1:12.100 1:12.100   +0.675\n\
         \x20 4 D               1 1:12.100 1:12.100 1:12.100   +0.675"
    );
}

#[test]
fn seconds_are_zero_padded_everywhere() {
    let path = temp_file(
        "pad.csv",
        "driver,lap,ms\nA,1,65123\nA,2,60000\nA,3,9999\nB,1,125007\n",
    );
    assert_eq!(
        run_args(&["table", &path]).unwrap(),
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n\
         \x20 1 A               3 0:09.999 0:45.040 1:00.000        -\n\
         \x20 2 B               1 2:05.007 2:05.007 2:05.007 +115.008"
    );
    assert_eq!(
        run_args(&["driver", &path, "A"]).unwrap(),
        "A: 3 laps, best 0:09.999 on lap 3\n\
         \x20 1 1:05.123 +55.124\n\
         \x20 2 1:00.000 +50.001\n\
         \x20 3 0:09.999 best"
    );
}

fn tyre_fixture() -> String {
    format!("{}/fixtures/tyres.csv", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn usage_message_lists_tyres() {
    assert_eq!(
        USAGE,
        "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE"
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
fn tyres_command_without_tyres_is_empty() {
    assert_eq!(run_args(&["tyres", &fixture()]).unwrap(), "");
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
}

#[test]
fn tyres_listed_in_compound_order() {
    let path = temp_file(
        "order.csv",
        "driver,lap,ms,tyre
A,1,70000,H
A,2,71000,M
A,3,72000,S
A,4,73000,H
",
    );
    assert!(run_args(&["summary", &path])
        .unwrap()
        .ends_with(r#""tyres":["S","M","H"]}]}"#));
    assert_eq!(
        run_args(&["tyres", &path]).unwrap(),
        "A S 1 1:12.000 1:12.000\n\
         A M 1 1:11.000 1:11.000\n\
         A H 2 1:10.000 1:11.500"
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
fn table_with_tyres_is_unchanged() {
    let with = run_args(&["table", &tyre_fixture()]).unwrap();
    assert!(with.starts_with(
        "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
"
    ));
    assert!(with.contains("  1 Vega            4 1:11.425"));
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
Vega,1,70000,S,S
",
            "line 2: expected driver,lap,ms,tyre",
        ),
        (
            "driver,lap,ms
Vega,1,70000,S
",
            "line 2: expected driver,lap,ms",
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
Vega,1,70000,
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
Ve ga,1,70000,S
",
            "line 2: bad driver",
        ),
        (
            "driver,lap,ms,tyre
Vega,1,0,S
",
            "line 2: lap or time out of range",
        ),
        (
            "driver,lap,ms,tyre
Vega,2,70000,S
Vega,2,70000,S
",
            "line 3: lap out of order",
        ),
        (
            "driver,lap,ms,tyres
",
            "line 1: expected driver,lap,ms",
        ),
        (
            "driver,lap,tyre,ms
",
            "line 1: expected driver,lap,ms",
        ),
        (
            "driver,lap,ms,tyre,x
",
            "line 1: expected driver,lap,ms",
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
fn tyre_header_only_is_valid() {
    assert_eq!(
        parse_laps(
            "driver,lap,ms,tyre
"
        )
        .unwrap(),
        vec![]
    );
    let path = temp_file(
        "only.csv",
        "driver,lap,ms,tyre
",
    );
    assert_eq!(run_args(&["tyres", &path]).unwrap(), "");
}

#[test]
fn old_car_headers_are_still_accepted() {
    let plain = temp_file("old.csv", "car,lap,ms\nVega,1,70000\nVega,2,71000\n");
    let new_plain = temp_file("new.csv", "driver,lap,ms\nVega,1,70000\nVega,2,71000\n");
    assert_eq!(
        run_args(&["table", &plain]).unwrap(),
        run_args(&["table", &new_plain]).unwrap()
    );
    assert_eq!(
        run_args(&["summary", &plain]).unwrap(),
        r#"{"file":"old.csv","results":[{"driver":"Vega","laps":2,"best_ms":70000,"mean_ms":70500,"median_ms":70500,"tyres":[]}]}"#
    );
    let tyres = temp_file("old_tyre.csv", "car,lap,ms,tyre\nVega,1,70000,S\n");
    assert_eq!(
        run_args(&["tyres", &tyres]).unwrap(),
        "Vega S 1 1:10.000 1:10.000"
    );
    assert_eq!(parse_laps("car,lap,ms,tyre\n").unwrap(), vec![]);
}

#[test]
fn old_headers_give_new_messages() {
    let cases = [
        ("car,lap,ms\nVega,1\n", "line 2: expected driver,lap,ms"),
        (
            "car,lap,ms,tyre\nVega,1,70000\n",
            "line 2: expected driver,lap,ms,tyre",
        ),
        ("car,lap,ms\nVe ga,1,70000\n", "line 2: bad driver"),
        ("car,lap\n", "line 1: expected driver,lap,ms"),
        ("driver,lap\n", "line 1: expected driver,lap,ms"),
        ("driver,lap,ms,x\n", "line 1: expected driver,lap,ms"),
        ("Driver,lap,ms\n", "line 1: expected driver,lap,ms"),
        ("car,lap,ms,tyre\nVega,1,70000,X\n", "line 2: bad tyre"),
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
fn car_is_an_alias_of_driver() {
    let fixture = fixture();
    let expected = run_args(&["driver", &fixture, "Vega"]).unwrap();
    assert!(expected.starts_with("Vega: 3 laps, best 1:11.425 on lap 2\n"));
    assert_eq!(run_args(&["car", &fixture, "Vega"]).unwrap(), expected);
    assert_eq!(
        run_args(&["car", &fixture, "Zed"]).unwrap_err(),
        "no such driver: Zed"
    );
    assert_eq!(
        run_args(&["driver", &fixture, "Zed"]).unwrap_err(),
        "no such driver: Zed"
    );
    assert_eq!(run_args(&["driver", &fixture]).unwrap_err(), USAGE);
}
