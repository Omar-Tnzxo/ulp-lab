use std::fs;
use std::sync::atomic::AtomicBool;

use tauri_app_lib::extract::{dedupe_txt_files_in_dir, run_scan, MatchMode, ScanOptions};

#[test]
fn integration_domain_scan_writes_results() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fs::write(root.join("a.txt"), "visit https://example.com/path\n").unwrap();
    let sub = root.join("nested");
    fs::create_dir_all(&sub).unwrap();
    fs::write(sub.join("b.txt"), "also example.com here\n").unwrap();

    let cancel = AtomicBool::new(false);
    let opts = ScanOptions {
        match_mode: MatchMode::Domains,
        ..Default::default()
    };
    let summary = run_scan(root, "example.com", &cancel, |_| {}, &opts).expect("scan");

    assert!(!summary.cancelled);
    assert_eq!(summary.files_total_txt, 2);
    assert!(summary.total_matches >= 2);
    let results = root.join("results");
    assert!(results.is_dir());
    assert!(results.join("matches_example.com.txt").is_file());
}

#[test]
fn integration_regex_mode_matches_line() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("digits.txt"), "42\n").unwrap();

    let cancel = AtomicBool::new(false);
    let opts = ScanOptions {
        match_mode: MatchMode::Regex,
        ..Default::default()
    };
    let summary = run_scan(root, r"^\d+$", &cancel, |_| {}, &opts).expect("scan");
    assert_eq!(summary.total_matches, 1);
    assert!(summary.per_domain.contains_key(r"^\d+$"));
}

#[test]
fn integration_dedupe_results_folder() {
    let dir = tempfile::tempdir().unwrap();
    let results = dir.path().join("results");
    fs::create_dir_all(&results).unwrap();
    fs::write(results.join("x.txt"), "a\nb\na\n").unwrap();

    let s = dedupe_txt_files_in_dir(&results).expect("dedupe");
    assert_eq!(s.files_processed, 1);
    assert_eq!(s.lines_removed, 1);
    let body = fs::read_to_string(results.join("x.txt")).unwrap();
    assert_eq!(body, "a\nb\n");
}
