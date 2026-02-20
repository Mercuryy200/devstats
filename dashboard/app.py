"""
dashboard/app.py
----------------
Streamlit dashboard that reads the JSON report produced by:

    devstats pipeline --log logs/ --output pipeline_report.json --pretty

Run with:
    streamlit run dashboard/app.py
"""

import json
import os
import subprocess
import sys
from pathlib import Path

import streamlit as st

# ── Page config ───────────────────────────────────────────────────────────────
st.set_page_config(
    page_title="Fairgames · Build Pipeline KPIs",
    page_icon="🎮",
    layout="wide",
)

# ── Helpers ───────────────────────────────────────────────────────────────────

def fmt_secs(s):
    """Convert seconds to a human-readable string."""
    if s is None:
        return "—"
    m, sec = divmod(int(s), 60)
    return f"{m}m {sec:02d}s" if m else f"{sec}s"


def load_report(path: str) -> dict:
    with open(path) as f:
        return json.load(f)


def generate_report(logs_dir: str, output: str):
    """Run the Rust CLI to regenerate the JSON report."""
    binary = Path(__file__).parent.parent / "target" / "release" / "devstats"
    if not binary.exists():
        binary = Path(__file__).parent.parent / "target" / "debug" / "devstats"
    cmd = [str(binary), "pipeline", "--log", logs_dir, "--output", output, "--pretty"]
    result = subprocess.run(cmd, capture_output=True, text=True)
    return result.returncode == 0, result.stdout + result.stderr


# ── Sidebar ───────────────────────────────────────────────────────────────────
st.sidebar.title("DevStats Pipeline")
st.sidebar.markdown("---")

report_path = st.sidebar.text_input(
    "Report JSON path",
    value="pipeline_report.json",
    help="Output file from: devstats pipeline --log logs/ --output pipeline_report.json",
)

logs_dir = st.sidebar.text_input(
    "Logs directory (for re-analysis)",
    value="logs/",
)

if st.sidebar.button("Re-run Analysis"):
    ok, output = generate_report(logs_dir, report_path)
    if ok:
        st.sidebar.success("Report updated!")
    else:
        st.sidebar.error(f"CLI error:\n{output}")

st.sidebar.markdown("---")
st.sidebar.caption("devstats v0.2.0 · Haven Studios Demo")

# ── Load data ─────────────────────────────────────────────────────────────────
if not Path(report_path).exists():
    st.error(
        f"Report not found at **{report_path}**.  \n"
        "Run `devstats pipeline --log logs/ --output pipeline_report.json --pretty` first."
    )
    st.stop()

report = load_report(report_path)
agg = report["aggregate"]
runs = report["runs"]

# ── Header ────────────────────────────────────────────────────────────────────
st.title("🎮 Fairgames Build Pipeline KPIs")
st.caption(f"Report generated: {report.get('generated_at', '—')}")

# ── Top KPI cards ─────────────────────────────────────────────────────────────
c1, c2, c3, c4, c5, c6 = st.columns(6)
c1.metric("Total Runs",       agg["total_runs"])
c2.metric("Success Rate",     f"{agg['success_rate_pct']:.1f}%",
          delta=f"{agg['successful_runs']} passed",
          delta_color="normal")
c3.metric("Failed Runs",      agg["failed_runs"],
          delta_color="inverse")
c4.metric("Avg Build Time",   fmt_secs(agg["avg_build_duration_secs"]))
c5.metric("Tests Passed",     agg["total_tests_passed"],
          delta=f"{agg['total_tests_failed']} failed",
          delta_color="inverse" if agg["total_tests_failed"] > 0 else "off")
c6.metric("Total Warnings",   agg["total_warnings"])

st.markdown("---")

# ── Build timeline chart ───────────────────────────────────────────────────────

import pandas as pd

st.subheader("Build Duration Over Time")

chart_data = []
for r in runs:
    chart_data.append({
        "Run": r["source_file"].replace(".log", ""),
        "Total Build (s)": r["build_duration_secs"],
        "Asset Import (s)": r["asset_compile_secs"],
        "Script Compile (s)": r["script_compile_secs"],
        "Packaging (s)": r["packaging_secs"],
        "Status": "Failed" if r["build_failed"] else "Passed",
    })

df = pd.DataFrame(chart_data)

# Stacked bar using streamlit native (simple)
col_left, col_right = st.columns([2, 1])

with col_left:
    phase_df = df[["Run", "Asset Import (s)", "Script Compile (s)", "Packaging (s)"]].set_index("Run")
    phase_df = phase_df.fillna(0)
    st.bar_chart(phase_df, height=280)
    st.caption("Build phase breakdown per run (stacked)")

with col_right:
    st.subheader("Build Status")
    status_counts = df["Status"].value_counts().reset_index()
    status_counts.columns = ["Status", "Count"]
    # Simple metric display
    for _, row in status_counts.iterrows():
        colour = "✅" if row["Status"] == "Passed" else "❌"
        st.metric(f"{colour} {row['Status']}", row["Count"])

st.markdown("---")

# ── Test results chart ────────────────────────────────────────────────────────
st.subheader("Test Results Per Run")

test_data = []
for r in runs:
    test_data.append({
        "Run": r["source_file"].replace(".log", ""),
        "Passed": r["tests"]["passed"],
        "Failed": r["tests"]["failed"],
        "Skipped": r["tests"]["skipped"],
    })

test_df = pd.DataFrame(test_data).set_index("Run")
st.bar_chart(test_df[["Passed", "Failed", "Skipped"]], height=260)

st.markdown("---")

# ── Warnings & Errors trend ────────────────────────────────────────────────────
st.subheader("Warnings & Errors Per Run")

we_df = pd.DataFrame([{
    "Run": r["source_file"].replace(".log", ""),
    "Warnings": r["warnings"],
    "Errors": r["errors"],
} for r in runs]).set_index("Run")

st.line_chart(we_df, height=220)

st.markdown("---")

# ── Detailed run table ─────────────────────────────────────────────────────────
st.subheader("Run Details")

table_rows = []
for r in runs:
    table_rows.append({
        "Log File": r["source_file"],
        "Timestamp": r.get("timestamp", "—"),
        "Status": "FAIL" if r["build_failed"] else "PASS",
        "Build Time": fmt_secs(r["build_duration_secs"]),
        "Asset Import": fmt_secs(r["asset_compile_secs"]),
        "Script Compile": fmt_secs(r["script_compile_secs"]),
        "Packaging": fmt_secs(r["packaging_secs"]),
        "Tests ✓": r["tests"]["passed"],
        "Tests ✗": r["tests"]["failed"],
        "Warnings": r["warnings"],
        "Errors": r["errors"],
        "Peak Mem (MB)": r.get("peak_memory_mb") or "—",
        "Failure Reason": r.get("failure_reason") or "",
    })

table_df = pd.DataFrame(table_rows)

# Colour the Status column
def highlight_status(val):
    if val == "FAIL":
        return "background-color: #ffcccc; color: #cc0000; font-weight: bold"
    return "background-color: #ccffcc; color: #006600; font-weight: bold"

styled = table_df.style.applymap(highlight_status, subset=["Status"])
st.dataframe(styled, use_container_width=True, hide_index=True)

# ── Footer ─────────────────────────────────────────────────────────────────────
st.markdown("---")
st.caption(
    "DevStats Pipeline Dashboard · "
    "Data sourced from Unity CI build logs via `devstats pipeline` · "
    "Built with Rust + Streamlit"
)