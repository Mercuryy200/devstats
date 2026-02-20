use clap::{Parser, Subcommand};
use colored::*;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use walkdir::WalkDir;

// ── CLI Definition ────────────────────────────────────────────────────────────

#[derive(Parser)]
#[command(name = "devstats")]
#[command(version = "0.2.0")]
#[command(about = "Analyze Git repos and game build pipeline KPIs", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Path to Git repository (default: current directory)
    #[arg(default_value = ".")]
    path: String,
}

#[derive(Subcommand)]
enum Commands {
    /// Analyze Unity/game CI build logs and emit a KPI report
    Pipeline {
        /// Path to a Unity build log file (or directory of logs)
        #[arg(short, long)]
        log: String,

        /// Write JSON report to this file (default: pipeline_report.json)
        #[arg(short, long, default_value = "pipeline_report.json")]
        output: String,

        /// Pretty-print the JSON output
        #[arg(short, long)]
        pretty: bool,
    },
}

// ── Pipeline data model ───────────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize, Default)]
struct BuildRun {
    /// Source log file name
    source_file: String,
    /// ISO-8601 timestamp parsed from the log, or file mtime fallback
    timestamp: String,
    /// Total wall-clock build duration in seconds (None if unparseable)
    build_duration_secs: Option<f64>,
    /// Asset import / compilation phase duration in seconds
    asset_compile_secs: Option<f64>,
    /// Script compilation phase duration in seconds
    script_compile_secs: Option<f64>,
    /// Packaging / export phase duration in seconds
    packaging_secs: Option<f64>,
    /// Unity EditMode + PlayMode test results
    tests: TestSummary,
    /// Warning count
    warnings: u32,
    /// Error count (non-fatal messages logged as "error")
    errors: u32,
    /// Fatal build failure flag
    build_failed: bool,
    /// Peak memory reported by Unity (MB)
    peak_memory_mb: Option<f64>,
    /// Free-form notes extracted from the log (first ERROR line if failed)
    failure_reason: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
struct TestSummary {
    passed: u32,
    failed: u32,
    skipped: u32,
    total: u32,
}

#[derive(Debug, Serialize, Deserialize)]
struct PipelineReport {
    generated_at: String,
    runs: Vec<BuildRun>,
    aggregate: AggregateKPIs,
}

#[derive(Debug, Serialize, Deserialize, Default)]
struct AggregateKPIs {
    total_runs: u32,
    successful_runs: u32,
    failed_runs: u32,
    success_rate_pct: f64,
    avg_build_duration_secs: f64,
    avg_asset_compile_secs: f64,
    total_tests_passed: u32,
    total_tests_failed: u32,
    total_warnings: u32,
    total_errors: u32,
}

// ── Parser logic ──────────────────────────────────────────────────────────────

/// Extract a duration in seconds from a Unity log line like:
///   "Finished in 3 minutes 42 seconds"
///   "Finished in 0.456 seconds"
///   "Time: 4.312s"
fn parse_duration_secs(line: &str) -> Option<f64> {
    // Pattern: "X minutes Y seconds" or "X minutes Y.Z seconds"
    let re_min_sec = Regex::new(r"(\d+)\s+minutes?\s+([\d.]+)\s+seconds?").unwrap();
    if let Some(caps) = re_min_sec.captures(line) {
        let mins: f64 = caps[1].parse().ok()?;
        let secs: f64 = caps[2].parse().ok()?;
        return Some(mins * 60.0 + secs);
    }
    // Pattern: "X.Y seconds"
    let re_sec = Regex::new(r"([\d.]+)\s+seconds?").unwrap();
    if let Some(caps) = re_sec.captures(line) {
        return caps[1].parse().ok();
    }
    // Pattern: "Time: X.Ys"
    let re_time = Regex::new(r"Time:\s*([\d.]+)s").unwrap();
    if let Some(caps) = re_time.captures(line) {
        return caps[1].parse().ok();
    }
    None
}

/// Parse a single Unity build log file into a `BuildRun`.
fn parse_log_file(path: &Path) -> BuildRun {
    let source_file = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    let contents = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{} Could not read {}: {}", "Warning:".yellow().bold(), source_file, e);
            return BuildRun {
                source_file,
                ..Default::default()
            };
        }
    };

    let mut run = BuildRun {
        source_file,
        ..Default::default()
    };

    // Regex patterns compiled once
    let re_timestamp  = Regex::new(r"(\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2})").unwrap();
    let re_total_build = Regex::new(r"(?i)(total build time|build completed in|finished building)").unwrap();
    let re_asset      = Regex::new(r"(?i)(asset.*import|compiling assets|importing assets)").unwrap();
    let re_script     = Regex::new(r"(?i)(script compilation|compiling scripts|player scripts compiled)").unwrap();
    let re_packaging  = Regex::new(r"(?i)(packaging|exporting|writing build)").unwrap();
    let re_test_line  = Regex::new(r"(?i)tests?\s+passed[:\s]+(\d+).*failed[:\s]+(\d+)").unwrap();
    let re_test_ran   = Regex::new(r"(?i)ran\s+(\d+)\s+tests?.*(\d+)\s+passed.*(\d+)\s+failed").unwrap();
    let re_test_skip  = Regex::new(r"(?i)(\d+)\s+skipped").unwrap();
    let re_memory     = Regex::new(r"(?i)peak\s+memory[:\s]+([\d.]+)\s*(mb|gb)?").unwrap();
    let re_warning    = Regex::new(r"(?i)\bwarning\b").unwrap();
    let re_error      = Regex::new(r"(?i)\berror\b").unwrap();
    let re_failed     = Regex::new(r"(?i)(build\s+failed|compilation\s+failed|exit code [^0])").unwrap();

    let mut first_timestamp_found = false;
    let mut first_error_line: Option<String> = None;

    for line in contents.lines() {
        // Timestamp — grab the first one as the run's start time
        if !first_timestamp_found {
            if let Some(caps) = re_timestamp.captures(line) {
                run.timestamp = caps[1].to_string();
                first_timestamp_found = true;
            }
        }

        // Build duration
        if re_total_build.is_match(line) {
            if run.build_duration_secs.is_none() {
                run.build_duration_secs = parse_duration_secs(line);
            }
        }

        // Asset compilation phase
        if re_asset.is_match(line) && run.asset_compile_secs.is_none() {
            run.asset_compile_secs = parse_duration_secs(line);
        }

        // Script compilation phase
        if re_script.is_match(line) && run.script_compile_secs.is_none() {
            run.script_compile_secs = parse_duration_secs(line);
        }

        // Packaging phase
        if re_packaging.is_match(line) && run.packaging_secs.is_none() {
            run.packaging_secs = parse_duration_secs(line);
        }

        // Test results — "passed: X, failed: Y" style
        if let Some(caps) = re_test_line.captures(line) {
            run.tests.passed  = caps[1].parse().unwrap_or(0);
            run.tests.failed  = caps[2].parse().unwrap_or(0);
        }
        // "Ran X tests, Y passed, Z failed" style
        if let Some(caps) = re_test_ran.captures(line) {
            run.tests.total   = caps[1].parse().unwrap_or(0);
            run.tests.passed  = caps[2].parse().unwrap_or(0);
            run.tests.failed  = caps[3].parse().unwrap_or(0);
        }
        if let Some(caps) = re_test_skip.captures(line) {
            run.tests.skipped = caps[1].parse().unwrap_or(0);
        }

        // Memory
        if let Some(caps) = re_memory.captures(line) {
            if let Ok(mb) = caps[1].parse::<f64>() {
                let unit = caps.get(2).map(|m| m.as_str()).unwrap_or("mb").to_lowercase();
                run.peak_memory_mb = Some(if unit == "gb" { mb * 1024.0 } else { mb });
            }
        }

        // Warnings and errors
        if re_warning.is_match(line) {
            run.warnings += 1;
        }
        if re_error.is_match(line) {
            run.errors += 1;
            if first_error_line.is_none() {
                first_error_line = Some(line.trim().to_string());
            }
        }

        // Failure flag
        if re_failed.is_match(line) {
            run.build_failed = true;
            if run.failure_reason.is_none() {
                run.failure_reason = Some(line.trim().to_string());
            }
        }
    }

    // Derive totals
    if run.tests.total == 0 {
        run.tests.total = run.tests.passed + run.tests.failed + run.tests.skipped;
    }

    run
}

/// Collect all log files from a path (file or directory).
fn collect_log_paths(input: &str) -> Vec<std::path::PathBuf> {
    let p = Path::new(input);
    if p.is_file() {
        return vec![p.to_path_buf()];
    }
    if p.is_dir() {
        return WalkDir::new(p)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_type().is_file()
                    && e.path()
                        .extension()
                        .map(|x| x == "log" || x == "txt")
                        .unwrap_or(false)
            })
            .map(|e| e.path().to_path_buf())
            .collect();
    }
    vec![]
}

// ── Aggregate KPI computation ─────────────────────────────────────────────────

fn compute_aggregate(runs: &[BuildRun]) -> AggregateKPIs {
    let total = runs.len() as u32;
    let failed = runs.iter().filter(|r| r.build_failed).count() as u32;
    let successful = total - failed;

    let durations: Vec<f64> = runs.iter().filter_map(|r| r.build_duration_secs).collect();
    let avg_build = if durations.is_empty() {
        0.0
    } else {
        durations.iter().sum::<f64>() / durations.len() as f64
    };

    let asset_times: Vec<f64> = runs.iter().filter_map(|r| r.asset_compile_secs).collect();
    let avg_asset = if asset_times.is_empty() {
        0.0
    } else {
        asset_times.iter().sum::<f64>() / asset_times.len() as f64
    };

    AggregateKPIs {
        total_runs: total,
        successful_runs: successful,
        failed_runs: failed,
        success_rate_pct: if total == 0 {
            0.0
        } else {
            (successful as f64 / total as f64) * 100.0
        },
        avg_build_duration_secs: avg_build,
        avg_asset_compile_secs: avg_asset,
        total_tests_passed: runs.iter().map(|r| r.tests.passed).sum(),
        total_tests_failed: runs.iter().map(|r| r.tests.failed).sum(),
        total_warnings: runs.iter().map(|r| r.warnings).sum(),
        total_errors: runs.iter().map(|r| r.errors).sum(),
    }
}

// ── Terminal summary printer ──────────────────────────────────────────────────

fn print_pipeline_summary(report: &PipelineReport) {
    let agg = &report.aggregate;
    println!("\n{}", "Pipeline KPI Summary".bold().cyan());
    println!("{}", "═".repeat(50).cyan());

    println!(
        "  Runs analysed : {}",
        agg.total_runs.to_string().green().bold()
    );
    println!(
        "  Success rate  : {:.1}%  ({} passed / {} failed)",
        agg.success_rate_pct,
        agg.successful_runs.to_string().green(),
        agg.failed_runs.to_string().red()
    );
    println!(
        "  Avg build time: {:.1}s",
        agg.avg_build_duration_secs
    );
    println!(
        "  Avg asset time: {:.1}s",
        agg.avg_asset_compile_secs
    );
    println!(
        "  Tests passed  : {}  |  failed: {}",
        agg.total_tests_passed.to_string().green(),
        agg.total_tests_failed.to_string().red()
    );
    println!(
        "  Warnings      : {}  |  errors: {}",
        agg.total_warnings.to_string().yellow(),
        agg.total_errors.to_string().red()
    );
    println!();

    for run in &report.runs {
        let status = if run.build_failed {
            "FAIL".red().bold()
        } else {
            "PASS".green().bold()
        };
        let dur = run
            .build_duration_secs
            .map(|d| format!("{:.1}s", d))
            .unwrap_or_else(|| "?".to_string());
        println!(
            "  [{}] {} — build: {}  warnings: {}  errors: {}  tests: {}/{}",
            status,
            run.source_file.cyan(),
            dur,
            run.warnings.to_string().yellow(),
            run.errors.to_string().red(),
            run.tests.passed,
            run.tests.total,
        );
        if let Some(reason) = &run.failure_reason {
            println!("         {}", reason.red());
        }
    }
    println!();
}

// ── Original Git analysis (unchanged) ────────────────────────────────────────

fn analyze_commits(repo_path: &str) {
    println!("\n{}", "Git History:".bold());

    let commit_output = Command::new("git")
        .args(["log", "--oneline"])
        .current_dir(repo_path)
        .output()
        .expect("Failed to execute git log");

    let commit_lines = String::from_utf8_lossy(&commit_output.stdout);
    let total_commits = commit_lines.lines().count();

    println!("  Total commits: {}", total_commits.to_string().green());

    let author_output = Command::new("git")
        .args(["log", "--format=%an"])
        .current_dir(repo_path)
        .output()
        .expect("Failed to get authors");

    let authors = String::from_utf8_lossy(&author_output.stdout);
    let mut author_counts: HashMap<String, usize> = HashMap::new();

    for author in authors.lines() {
        *author_counts.entry(author.to_string()).or_insert(0) += 1;
    }

    let mut sorted_authors: Vec<_> = author_counts.iter().collect();
    sorted_authors.sort_by(|a, b| b.1.cmp(a.1));

    println!("\n  {}", "Contributors:".bold());
    for (author, count) in &sorted_authors {
        let percentage = if total_commits > 0 { (*count * 100) / total_commits } else { 0 };
        println!(
            "    {}: {} commits ({}%)",
            author.yellow(),
            count.to_string().green(),
            percentage.to_string().cyan()
        );
    }

    let first_commit = Command::new("git")
        .args(["log", "--reverse", "--format=%ai", "--max-count=1"])
        .current_dir(repo_path)
        .output()
        .expect("Failed to get first commit");

    let last_commit = Command::new("git")
        .args(["log", "--format=%ai", "--max-count=1"])
        .current_dir(repo_path)
        .output()
        .expect("Failed to get last commit");

    let first_date = String::from_utf8_lossy(&first_commit.stdout).trim().to_string();
    let last_date  = String::from_utf8_lossy(&last_commit.stdout).trim().to_string();

    if !first_date.is_empty() {
        println!(
            "\n  First commit: {}",
            first_date.split_whitespace().next().unwrap_or("Unknown").blue()
        );
    }
    if !last_date.is_empty() {
        println!(
            "  Latest commit: {}",
            last_date.split_whitespace().next().unwrap_or("Unknown").blue()
        );
    }
}

fn analyze_files(repo_path: &str) {
    println!("\n{}", "Codebase Analysis:".bold());

    let mut extension_counts: HashMap<String, usize> = HashMap::new();
    let mut total_lines = 0;
    let mut total_files = 0;

    for entry in WalkDir::new(repo_path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        let path = entry.path();

        if path.to_string_lossy().contains("/.") ||
            path.to_string_lossy().contains("/node_modules/") ||
            path.to_string_lossy().contains("/target/") ||
            path.to_string_lossy().contains("/.git/") {
            continue;
        }

        if let Some(ext) = path.extension() {
            let ext_str = ext.to_string_lossy().to_lowercase();
            *extension_counts.entry(ext_str.clone()).or_insert(0) += 1;
            total_files += 1;

            if is_code_file(&ext_str) {
                if let Ok(contents) = std::fs::read_to_string(path) {
                    total_lines += contents.lines().count();
                }
            }
        }
    }

    println!("  Total files: {}", total_files.to_string().green());
    println!("  Total lines of code: {}", total_lines.to_string().green());

    let mut sorted_exts: Vec<_> = extension_counts.iter().collect();
    sorted_exts.sort_by(|a, b| b.1.cmp(a.1));

    println!("\n  {}", "Top file types:".bold());
    for (ext, count) in sorted_exts.iter().take(5) {
        let percentage = (**count as f64 / total_files as f64 * 100.0) as usize;
        println!(
            "    .{}: {} files ({}%)",
            ext.cyan(),
            count.to_string().yellow(),
            percentage.to_string().green()
        );
    }
}

fn is_code_file(extension: &str) -> bool {
    matches!(
        extension,
        "rs" | "js" | "ts" | "jsx" | "tsx" | "py" | "java" |
        "c" | "cpp" | "h" | "cs" | "swift" | "kt" | "php" |
        "go" | "rb" | "vue" | "html" | "css" | "scss"
    )
}

// ── Entry point ───────────────────────────────────────────────────────────────

fn main() {
    let cli = Cli::parse();

    match cli.command {
        // ── pipeline subcommand ──────────────────────────────────────────────
        Some(Commands::Pipeline { log, output, pretty }) => {
            println!("\n{}", "DevStats Pipeline Analyser".bold().cyan());
            println!("{}", "═".repeat(50).cyan());

            let log_paths = collect_log_paths(&log);
            if log_paths.is_empty() {
                eprintln!(
                    "{} No .log or .txt files found at: {}",
                    "Error:".red().bold(),
                    log
                );
                std::process::exit(1);
            }

            println!("  Parsing {} log file(s)...", log_paths.len().to_string().cyan());

            let runs: Vec<BuildRun> = log_paths
                .iter()
                .map(|p| parse_log_file(p))
                .collect();

            let aggregate = compute_aggregate(&runs);
            let report = PipelineReport {
                generated_at: chrono::Local::now().to_rfc3339(),
                runs,
                aggregate,
            };

            print_pipeline_summary(&report);

            // Write JSON
            let json = if pretty {
                serde_json::to_string_pretty(&report)
            } else {
                serde_json::to_string(&report)
            }
            .expect("Failed to serialize report");

            fs::write(&output, &json).expect("Failed to write report file");
            println!(
                "  {} Report written to {}",
                "Done!".green().bold(),
                output.cyan()
            );
        }

        // ── default: original git analysis ───────────────────────────────────
        None => {
            if !Path::new(&cli.path).exists() {
                eprintln!(
                    "{} Path does not exist: {}",
                    "Error:".red().bold(),
                    cli.path
                );
                std::process::exit(1);
            }
            if !Path::new(&cli.path).join(".git").exists() {
                eprintln!(
                    "{} Not a Git repository: {}",
                    "Error:".red().bold(),
                    cli.path
                );
                eprintln!(
                    "{} Run 'git init' first or specify a valid Git repository",
                    "Hint:".yellow().bold()
                );
                std::process::exit(1);
            }

            println!(
                "\n{} {}",
                "Analyze".bold(),
                "Repository Statistics".bold().cyan()
            );
            println!("{}", "=".repeat(50).cyan());

            analyze_commits(&cli.path);
            analyze_files(&cli.path);

            println!("\n{}", "Analysis complete!".green().bold());
            println!();
        }
    }
}