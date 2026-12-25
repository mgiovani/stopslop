// loose bounds: catch quadratics, tolerate slow CI

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn inputs() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/stress-inputs");
    // sentinel must be the newest generated input
    if !dir.join("code_2mb.ts").exists() {
        let status = Command::new("python3")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("bench/gen_inputs.py"))
            .arg(&dir)
            .stdout(Stdio::null())
            .status()
            .expect("python3 is needed to generate the stress inputs");
        assert!(status.success(), "bench/gen_inputs.py failed");
    }
    dir
}

fn assert_finishes_within(input: &str, bound: Duration) {
    let path = inputs().join(input);
    let start = Instant::now();
    let status = Command::new(env!("CARGO_BIN_EXE_stopslop"))
        .args(["--no-config", "--format", "json"])
        .arg(&path)
        .env("STOPSLOP_NO_UPDATE_CHECK", "1")
        .stdout(Stdio::null())
        .status()
        .unwrap();
    let elapsed = start.elapsed();
    assert!(
        status.code().is_some_and(|c| c <= 1),
        "{input}: unexpected exit {status}"
    );
    assert!(
        elapsed <= bound,
        "{input}: took {elapsed:.2?}, bound is {bound:.2?}"
    );
}

#[test]
#[ignore]
fn headings_20mb_stays_linear() {
    assert_finishes_within("headings_20mb.md", Duration::from_secs(20));
}

#[test]
#[ignore]
fn prose_8mb_with_em_dashes_stays_fast() {
    assert_finishes_within("prose_8mb_emdash.md", Duration::from_secs(8));
}

#[test]
#[ignore]
fn one_line_file_stays_linear() {
    assert_finishes_within("oneline_700k.md", Duration::from_secs(8));
}

#[test]
#[ignore]
fn text_without_spaces_stays_linear() {
    let units = [
        "__", "**a", "](", "http://", "<http://", "delve.", "?a", "<!--",
    ];
    for (i, unit) in units.iter().enumerate() {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("unbroken_{i}.md"));
        std::fs::write(&path, unit.repeat(200_000 / unit.len())).unwrap();
        assert_finishes_within(path.to_str().unwrap(), Duration::from_secs(3));
    }
}

#[test]
#[ignore]
fn code_file_stays_fast() {
    assert_finishes_within("code_2mb.ts", Duration::from_secs(3));
}

#[test]
#[ignore]
fn backward_columns_on_minified_html() {
    use stopslop::{prose::ProseDoc, style::StyleDoc};
    let fragment = "<i style='color:red'>é</i>";
    let source = fragment.repeat(40_000);
    let prose = ProseDoc::parse_html(&source);
    let style = StyleDoc::from_html(&prose, &source);
    let start = Instant::now();
    for n in (0..40_000).rev() {
        let byte = n * fragment.len();
        let expected = (1, 1 + n * fragment.chars().count());
        assert_eq!(prose.line_col(byte), expected);
        assert_eq!(style.line_col(byte), expected);
    }
    let elapsed = start.elapsed();
    eprintln!("backward column queries: {elapsed:.2?}");
    assert!(elapsed < Duration::from_secs(1));
}
