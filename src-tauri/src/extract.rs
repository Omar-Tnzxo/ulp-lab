use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use regex::Regex;
use serde::Serialize;
use walkdir::WalkDir;

#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchMode {
    #[default]
    Domains,
    Regex,
}

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanOptions {
    #[serde(default)]
    pub strict_domain: bool,
    #[serde(default)]
    pub strip_www: bool,
    #[serde(default)]
    pub dedupe_lines: bool,
    #[serde(default = "default_extensions")]
    pub file_extensions: Vec<String>,
    #[serde(default)]
    pub match_mode: MatchMode,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            strict_domain: true,
            strip_www: true,
            dedupe_lines: false,
            file_extensions: default_extensions(),
            match_mode: MatchMode::Domains,
        }
    }
}

fn default_extensions() -> Vec<String> {
    vec!["txt".to_string()]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractionSummary {
    pub files_processed: usize,
    pub files_total_txt: usize,
    pub total_matches: usize,
    pub per_domain: HashMap<String, usize>,
    pub results_dir: String,
    pub log: Vec<String>,
    pub cancelled: bool,
    pub duration_ms: u64,
    pub lines_read: u64,
    pub bytes_read: u64,
    pub lines_per_sec: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DedupeSummary {
    pub files_processed: usize,
    pub lines_removed: usize,
}

const MAX_LOG_LINES: usize = 500;
const CANCEL_CHECK_INTERVAL: usize = 4096;

fn push_log(log: &mut Vec<String>, line: String) {
    if log.len() >= MAX_LOG_LINES {
        if log.len() == MAX_LOG_LINES {
            log.push("... (log truncated)".into());
        }
        return;
    }
    log.push(line);
}

fn domain_safe_filename(label: &str) -> String {
    label
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn normalize_for_match(line: &str, strip_www: bool) -> String {
    let mut s = line.to_lowercase();
    if strip_www {
        s = s.replace("www.", "");
    }
    s
}

/// Strict: domain must appear with non-alphanumeric boundaries (avoids `badexample.com` matching `example.com`).
fn domain_matches(line_normalized: &str, domain: &str, strict: bool) -> bool {
    let dom = domain.to_lowercase();
    if !line_normalized.contains(&dom) {
        return false;
    }
    if !strict {
        return true;
    }
    let mut start = 0usize;
    while let Some(rel) = line_normalized[start..].find(&dom) {
        let i = start + rel;
        let before_ok = i == 0 || !line_normalized.as_bytes()[i - 1].is_ascii_alphanumeric();
        let after_idx = i + dom.len();
        let after_ok =
            after_idx >= line_normalized.len() || !line_normalized.as_bytes()[after_idx].is_ascii_alphanumeric();
        if before_ok && after_ok {
            return true;
        }
        start = i + 1;
    }
    false
}

fn extension_matches(path: &Path, extensions: &[String]) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .map(|ext| {
            let ext_lower = ext.to_lowercase();
            extensions.iter().any(|e| {
                let e = e.trim().trim_start_matches('.').to_lowercase();
                !e.is_empty() && ext_lower == e
            })
        })
        .unwrap_or(false)
}

fn get_writer<'a>(
    writers: &'a mut HashMap<String, BufWriter<File>>,
    results_dir: &Path,
    key: &str,
) -> Result<&'a mut BufWriter<File>, String> {
    if !writers.contains_key(key) {
        let safe = domain_safe_filename(key);
        let p = results_dir.join(format!("matches_{}.txt", safe));
        let f = File::create(&p).map_err(|e| format!("create {}: {}", p.display(), e))?;
        writers.insert(key.to_string(), BufWriter::new(f));
    }
    writers
        .get_mut(key)
        .ok_or_else(|| "writer missing".to_string())
}

fn compile_regex_patterns(queries: &str) -> Result<Vec<(String, Regex)>, String> {
    let mut out = Vec::new();
    for line in queries.lines() {
        let p = line.trim();
        if p.is_empty() {
            continue;
        }
        if p.len() > 8000 {
            return Err("Regex pattern exceeds maximum length".into());
        }
        let re = Regex::new(p).map_err(|e| format!("Invalid regex {:?}: {}", p, e))?;
        out.push((p.to_string(), re));
    }
    if out.is_empty() {
        return Err("Enter at least one regex pattern (one per line)".into());
    }
    Ok(out)
}

pub fn run_scan<F>(
    folder: &Path,
    queries: &str,
    cancel: &AtomicBool,
    mut on_progress: F,
    options: &ScanOptions,
) -> Result<ExtractionSummary, String>
where
    F: FnMut(&str),
{
    let started = Instant::now();
    let exts: Vec<String> = if options.file_extensions.is_empty() {
        default_extensions()
    } else {
        options.file_extensions.clone()
    };

    if !folder.is_dir() {
        return Err("Folder path is not a valid directory".into());
    }

    let results_dir = folder.join("results");
    std::fs::create_dir_all(&results_dir).map_err(|e| e.to_string())?;

    let mut per_domain: HashMap<String, usize> = HashMap::new();
    let mut domain_lower: Vec<String> = Vec::new();
    let mut regex_patterns: Vec<(String, Regex)> = Vec::new();

    match options.match_mode {
        MatchMode::Domains => {
            domain_lower = queries
                .split(',')
                .map(|d| d.trim().to_lowercase())
                .filter(|d| !d.is_empty())
                .collect();
            if domain_lower.is_empty() {
                return Err("Enter at least one domain".into());
            }
            for d in &domain_lower {
                per_domain.insert(d.clone(), 0);
            }
        }
        MatchMode::Regex => {
            regex_patterns = compile_regex_patterns(queries)?;
            for (p, _) in &regex_patterns {
                per_domain.insert(p.clone(), 0);
            }
        }
    }

    let paths: Vec<PathBuf> = WalkDir::new(folder)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .map(|e| e.into_path())
        .filter(|p| {
            if !p.is_file() {
                return false;
            }
            if p.starts_with(&results_dir) {
                return false;
            }
            extension_matches(p, &exts)
        })
        .collect();

    let txt_count = paths.len();
    let mut log: Vec<String> = Vec::new();
    let mut writers: HashMap<String, BufWriter<File>> = HashMap::new();
    let mut dedupe_sets: HashMap<String, HashSet<String>> = HashMap::new();
    if options.dedupe_lines {
        for k in per_domain.keys() {
            dedupe_sets.insert(k.clone(), HashSet::new());
        }
    }
    let mut files_processed = 0;
    let mut cancelled = false;
    let mut lines_read: u64 = 0;
    let mut bytes_read: u64 = 0;

    for (idx, path) in paths.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            cancelled = true;
            break;
        }

        let msg = format!(
            "Processing {}/{}: {}",
            idx + 1,
            txt_count,
            path.file_name().and_then(|n| n.to_str()).unwrap_or("?")
        );
        push_log(&mut log, msg.clone());
        on_progress(&msg);

        let file = File::open(path).map_err(|e| format!("open {}: {}", path.display(), e))?;
        let reader = std::io::BufReader::new(file);

        for (line_idx, line) in reader.lines().enumerate() {
            if line_idx > 0 && line_idx % CANCEL_CHECK_INTERVAL == 0 && cancel.load(Ordering::SeqCst) {
                cancelled = true;
                break;
            }

            let line = line.map_err(|e| e.to_string())?;
            lines_read += 1;
            bytes_read += line.len() as u64;

            match options.match_mode {
                MatchMode::Domains => {
                    let normalized = normalize_for_match(&line, options.strip_www);
                    for domain in &domain_lower {
                        if !domain_matches(&normalized, domain, options.strict_domain) {
                            continue;
                        }

                        if options.dedupe_lines {
                            let set = dedupe_sets.get_mut(domain).unwrap();
                            if !set.insert(line.clone()) {
                                continue;
                            }
                        }

                        *per_domain.get_mut(domain).unwrap() += 1;
                        let w = get_writer(&mut writers, &results_dir, domain)?;
                        writeln!(w, "{}", line).map_err(|e| e.to_string())?;
                    }
                }
                MatchMode::Regex => {
                    for (label, re) in &regex_patterns {
                        if !re.is_match(&line) {
                            continue;
                        }
                        if options.dedupe_lines {
                            let set = dedupe_sets.get_mut(label).unwrap();
                            if !set.insert(line.clone()) {
                                continue;
                            }
                        }
                        *per_domain.get_mut(label).unwrap() += 1;
                        let w = get_writer(&mut writers, &results_dir, label)?;
                        writeln!(w, "{}", line).map_err(|e| e.to_string())?;
                    }
                }
            }
        }

        if cancelled {
            break;
        }
        files_processed += 1;
    }

    for w in writers.values_mut() {
        w.flush().map_err(|e| e.to_string())?;
    }

    let total_matches: usize = per_domain.values().sum();
    let elapsed = started.elapsed();
    let duration_ms = elapsed.as_millis() as u64;
    let secs = elapsed.as_secs_f64();
    let lines_per_sec = if secs > 0.001 {
        lines_read as f64 / secs
    } else {
        lines_read as f64
    };

    let done_msg = if cancelled {
        format!(
            "Stopped. {} match events (sum), {} files fully processed.",
            total_matches, files_processed
        )
    } else {
        format!("Done. {} match events (sum).", total_matches)
    };
    push_log(&mut log, done_msg.clone());
    on_progress(&done_msg);

    Ok(ExtractionSummary {
        files_processed,
        files_total_txt: txt_count,
        total_matches,
        per_domain,
        results_dir: results_dir.to_string_lossy().into_owned(),
        log,
        cancelled,
        duration_ms,
        lines_read,
        bytes_read,
        lines_per_sec,
    })
}

/// Remove duplicate lines from every `.txt` under `folder` (typically `…/results`).
pub fn dedupe_txt_files_in_dir(folder: &Path) -> Result<DedupeSummary, String> {
    if !folder.is_dir() {
        return Err("Not a directory".into());
    }

    let mut files_processed = 0usize;
    let mut lines_removed = 0usize;

    for entry in std::fs::read_dir(folder).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_txt = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.eq_ignore_ascii_case("txt"))
            .unwrap_or(false);
        if !is_txt {
            continue;
        }

        let text = std::fs::read_to_string(&path).map_err(|e| format!("read {}: {}", path.display(), e))?;
        let lines: Vec<String> = text.lines().map(String::from).collect();
        let mut seen = HashSet::new();
        let mut out: Vec<String> = Vec::new();
        for line in lines {
            if seen.insert(line.clone()) {
                out.push(line);
            } else {
                lines_removed += 1;
            }
        }

        let new_content = if out.is_empty() {
            String::new()
        } else {
            let mut s = out.join("\n");
            s.push('\n');
            s
        };
        std::fs::write(&path, new_content).map_err(|e| format!("write {}: {}", path.display(), e))?;
        files_processed += 1;
    }

    Ok(DedupeSummary {
        files_processed,
        lines_removed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn strict_avoids_substring_host() {
        let line = "user@badexample.com";
        let norm = normalize_for_match(line, false);
        assert!(domain_matches(&norm, "example.com", false));
        assert!(!domain_matches(&norm, "example.com", true));
    }

    #[test]
    fn strict_allows_email() {
        let line = "x@example.com";
        let norm = normalize_for_match(line, false);
        assert!(domain_matches(&norm, "example.com", true));
    }

    #[test]
    fn strip_www() {
        let line = "https://www.foo.com/x";
        let norm = normalize_for_match(line, true);
        assert!(norm.contains("foo.com"));
        assert!(!norm.contains("www."));
    }

    #[test]
    fn extension_matches_filters() {
        let p = PathBuf::from("foo.TXT");
        assert!(extension_matches(&p, &["txt".to_string()]));
        assert!(extension_matches(&p, &["log".to_string(), "txt".to_string()]));
    }

    #[test]
    fn regex_scan_finds_line() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::write(dir.join("a.txt"), "hello 123 world\nno match\n").unwrap();
        let cancel = AtomicBool::new(false);
        let opts = ScanOptions {
            match_mode: MatchMode::Regex,
            file_extensions: vec!["txt".to_string()],
            ..Default::default()
        };
        let sum = run_scan(dir, r"\d+", &cancel, |_| {}, &opts).unwrap();
        assert_eq!(sum.total_matches, 1);
        assert!(sum.lines_read >= 2);
    }

    #[test]
    fn domain_scan_writes_results() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::write(dir.join("x.txt"), "user@test.com pass\n").unwrap();
        let cancel = AtomicBool::new(false);
        let opts = ScanOptions {
            match_mode: MatchMode::Domains,
            strict_domain: false,
            strip_www: false,
            file_extensions: vec!["txt".to_string()],
            ..Default::default()
        };
        let sum = run_scan(dir, "test.com", &cancel, |_| {}, &opts).unwrap();
        assert!(sum.total_matches >= 1);
        let out = dir.join("results").join("matches_test.com.txt");
        assert!(out.is_file());
    }
}
