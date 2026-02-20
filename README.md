# DevStats

A fast command-line tool for analyzing Git repository statistics **and game build pipeline KPIs**, built in Rust.

## Demo

![CLI Demo](demo.png)

---

## Features

### Git Repository Analysis

- Commit history (total commits, contributors, timeline)
- Codebase metrics (file counts, lines of code, language breakdown)
- Colored terminal output

### Game Build Pipeline Analysis _(v0.2)_

- Parse Unity CI/CD build logs from a file or directory of logs
- Extract per-run KPIs: build duration, asset import time, script compilation time, packaging time
- Test result aggregation: passed / failed / skipped counts across EditMode and PlayMode suites
- Warning and error counts; build failure detection with root cause extraction
- Peak memory usage tracking
- Aggregated KPIs across all runs: success rate, average build time, total test counts
- JSON report output (`--pretty` flag for human-readable format)
- Streamlit dashboard for visual KPI monitoring

---

## Installation

```bash
cargo install --path .
```

---

## Usage

### Git analysis (original)

```bash
# Analyze current directory
devstats

# Analyze specific repository
devstats /path/to/repo
```

### Pipeline KPI analysis

```bash
# Analyze a single Unity build log
devstats pipeline --log logs/build_2026-02-10_job142.log --output report.json --pretty

# Analyze an entire directory of logs
devstats pipeline --log logs/ --output pipeline_report.json --pretty

# Minimal (compact JSON, no pretty-print)
devstats pipeline --log logs/ --output pipeline_report.json
```

**Example terminal output:**

```
DevStats Pipeline Analyser
══════════════════════════════════════════════════
  Parsing 4 log file(s)...

Pipeline KPI Summary
══════════════════════════════════════════════════
  Runs analysed : 4
  Success rate  : 75.0%  (3 passed / 1 failed)
  Avg build time: 163.0s
  Avg asset time: 45.0s
  Tests passed  : 231  |  failed: 6
  Warnings      : 7  |  errors: 4

  [PASS] build_2026-02-10_job142.log — build: 197.0s  warnings: 2  errors: 0  tests: 75/75
  [FAIL] build_2026-02-12_job147.log — build: 63.0s   warnings: 3  errors: 3  tests: 0/0
         Build failed: Script compilation error. exit code 1
  [PASS] build_2026-02-14_job151.log — build: 215.0s  warnings: 1  errors: 1  tests: 72/78
  [PASS] build_2026-02-17_job158.log — build: 177.0s  warnings: 1  errors: 0  tests: 84/84

  Done! Report written to pipeline_report.json
```

### Streamlit Dashboard

```bash
pip install streamlit pandas
streamlit run dashboard/app.py
```

The dashboard reads `pipeline_report.json` and displays:

- KPI metric cards (success rate, avg build time, test counts, warnings)
- Build phase breakdown bar chart (asset import / script compile / packaging)
- Test results per run
- Warnings & errors trend line
- Full run details table with colour-coded pass/fail status

---

## Log Format

DevStats parses Unity build logs that follow standard Unity CI output patterns.
See `logs/` for mock examples. The parser handles:

| Pattern           | Example                                             |
| ----------------- | --------------------------------------------------- |
| Total build time  | `Total build time finished in 3 minutes 17 seconds` |
| Asset import      | `Asset import finished in 0 minutes 42 seconds`     |
| Script compile    | `Player scripts compiled in 0 minutes 22 seconds`   |
| Test results      | `Tests passed: 75, failed: 0`                       |
| Failure detection | `Build failed` / `exit code 1`                      |
| Memory            | `Peak memory: 1842 MB`                              |

---

## Project Structure

```
devstats/
├── src/
│   └── main.rs          # Rust CLI — git analysis + pipeline subcommand
├── dashboard/
│   └── app.py           # Streamlit KPI dashboard
├── logs/                # Mock Unity CI build logs (demo data)
│   ├── build_2026-02-10_job142.log   # Successful run
│   ├── build_2026-02-12_job147.log   # Failed run (compile error)
│   ├── build_2026-02-14_job151.log   # Passed build, test failures
│   └── build_2026-02-17_job158.log   # Clean run
├── pipeline_report.json # Generated KPI report
├── Cargo.toml
└── README.md
```

---

## Tech Stack

- **Rust** — CLI, log parsing, JSON serialization (`serde_json`)
- **clap** — CLI argument parsing with subcommand support
- **regex** — log pattern matching
- **colored** — terminal output
- **walkdir** — directory traversal
- **Python / Streamlit** — interactive KPI dashboard
- **pandas** — data transformation for charts

---

## Why This Project?

Originally built as a Scrum Master tool to monitor team Git contributions, DevStats v0.2 extends that vision into the game development context: game studios run hundreds of CI/CD builds weekly, and surfacing build health KPIs (duration trends, test regression rates, warning accumulation) is exactly the kind of developer efficiency tooling a Pipeline Team maintains.

The pipeline parser was designed to mirror real Unity CI output formats, making it directly applicable to studio workflows like those at Haven Studios.

---

## Author

Rima Nafougui · [GitHub](https://github.com/Mercuryy200) · [rimanafougui.com](https://rimanafougui.com)
