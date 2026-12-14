//! Versioned, local-only report formats.

use serde::Serialize;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use zip::write::SimpleFileOptions;

const FILES: &[&str] = &[
    "REPORT.html",
    "SUMMARY.md",
    "HARDWARE.json",
    "BENCHMARK.json",
    "METRICS.csv",
    "ERRORS.log",
    "OPTIMIZATION_RECOMMENDATIONS.md",
];

#[derive(Clone, Serialize)]
pub(crate) struct Step {
    pub name: &'static str,
    pub status: &'static str,
    pub reason: &'static str,
    pub milliseconds: Option<u64>,
    pub exit_code: Option<i32>,
}

#[derive(Serialize, Default)]
pub(crate) struct Sample {
    pub elapsed_ms: u64,
    pub interval_ms: u64,
    pub unix_ms: u64,
    pub attempt: Option<u32>,
    pub phase: &'static str,
    pub client: &'static str,
    pub processes: usize,
    pub expected_processes: Option<usize>,
    pub cpu_processes: usize,
    pub cpu_seconds_delta: Option<f64>,
    pub cpu_percent_core: Option<f64>,
    pub cpu_percent_machine: Option<f64>,
    pub memory_processes: usize,
    pub working_set_bytes: Option<u64>,
    pub private_bytes: Option<u64>,
    pub private_working_set_bytes: Option<u64>,
    pub private_working_set_processes: usize,
    pub threads: Option<u64>,
    pub handles: Option<u64>,
    pub transfer_read_bytes_delta: Option<u64>,
    pub transfer_write_bytes_delta: Option<u64>,
    pub system_commit_bytes: Option<u64>,
    pub system_disk_read_bytes_per_second: Option<u64>,
    pub system_disk_write_bytes_per_second: Option<u64>,
    pub system_hard_fault_read_ops_per_second: Option<u64>,
    pub gpu_max_engine_percent: Option<u64>,
    pub collector_ms: u64,
    pub collector_cpu_ms: Option<f64>,
    pub counter_worker_ms: Option<u64>,
    pub counter_worker_cpu_ms: Option<f64>,
    pub counter_age_ms: Option<u64>,
}

pub(crate) fn create(root: &Path, utc: &str) -> io::Result<PathBuf> {
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let reports = root.join("Reports");
    fs::create_dir_all(&reports)?;
    let path = reports.join(format!("{utc}-{:09x}", unix.subsec_nanos()));
    fs::create_dir(&path)?;
    Ok(path)
}

fn json_file(path: &Path, value: &Value) -> io::Result<()> {
    serde_json::to_writer_pretty(File::create(path)?, value).map_err(io::Error::other)
}

pub(crate) fn export(path: &Path) -> io::Result<()> {
    export_to(path, &path.join("AI_HANDOFF.zip"))
}

pub(crate) fn export_to(path: &Path, target: &Path) -> io::Result<()> {
    let temp = path.join(".handoff.tmp");
    let mut archive = zip::ZipWriter::new(File::create_new(&temp)?);
    for file in FILES.iter().copied().chain(
        ["COMPARISON.csv"]
            .into_iter()
            .filter(|file| path.join(file).is_file()),
    ) {
        archive.start_file(file, SimpleFileOptions::default())?;
        io::copy(&mut File::open(path.join(file))?, &mut archive)?;
    }
    archive.finish()?.sync_all()?;
    fs::rename(temp, target)
}

fn report_name(name: &str) -> bool {
    let Some((utc, run)) = name.split_once('-') else {
        return false;
    };
    utc.len() == 16
        && utc.ends_with('Z')
        && utc.as_bytes()[8] == b'T'
        && utc
            .bytes()
            .enumerate()
            .all(|(i, c)| i == 8 || i == 15 || c.is_ascii_digit())
        && run.len() == 9
        && run.bytes().all(|c| c.is_ascii_hexdigit())
}

#[cfg(windows)]
pub(crate) fn completed_names(root: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(root.join("Reports"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| entry.path().join("AI_HANDOFF.zip").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| report_name(name))
        .collect();
    names.sort_unstable_by(|left, right| right.cmp(left));
    names.truncate(256);
    names
}

pub(crate) fn export_batch(root: &Path, names: &[String]) -> io::Result<()> {
    let reports = root.join("Reports").canonicalize()?;
    let target = reports.join("AI_HANDOFF_ALL.zip");
    let (temporary, file) = (0..32)
        .find_map(|attempt| {
            let path = reports.join(format!(
                ".handoff-batch-{}-{attempt}.tmp",
                std::process::id()
            ));
            let file = File::create_new(&path).ok()?;
            Some((path, file))
        })
        .ok_or_else(|| io::Error::other("cannot create batch archive"))?;
    let result = (|| -> io::Result<()> {
        use std::collections::HashSet;
        let mut selected = HashSet::new();
        let mut archive = zip::ZipWriter::new(file);
        for name in names {
            if !report_name(name) || !selected.insert(name) {
                continue;
            }
            let folder = reports.join(name).canonicalize()?;
            let path = folder.join("AI_HANDOFF.zip").canonicalize()?;
            if folder.parent() != Some(reports.as_path()) || path.parent() != Some(folder.as_path())
            {
                return Err(io::Error::other("handoff outside local reports"));
            }
            let mut input = zip::ZipArchive::new(File::open(path)?)?;
            for item in FILES.iter().copied().chain(["COMPARISON.csv"]) {
                let file = input.by_name(item);
                if item == "COMPARISON.csv"
                    && matches!(file, Err(zip::result::ZipError::FileNotFound))
                {
                    continue;
                }
                let mut file = file?;
                if !file.is_file() || file.size() > 32 * 1024 * 1024 {
                    return Err(io::Error::other("invalid handoff entry"));
                }
                archive.start_file(format!("{name}/{item}"), SimpleFileOptions::default())?;
                io::copy(&mut file, &mut archive)?;
            }
        }
        if selected.is_empty() {
            return Err(io::Error::other("no completed reports selected"));
        }
        archive.finish()?.sync_all()?;
        fs::rename(&temporary, &target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn cpu_stats<'a>(
    samples: impl IntoIterator<Item = &'a Sample>,
    field: impl Fn(&Sample) -> Option<f64>,
) -> Value {
    let mut values: Vec<_> = samples
        .into_iter()
        .filter_map(|sample| field(sample).map(|value| (value, sample.interval_ms)))
        .collect();
    if values.is_empty() {
        return Value::Null;
    }
    values.sort_by(|a, b| a.0.total_cmp(&b.0));
    let duration: u64 = values.iter().map(|value| value.1).sum();
    json!({
        "average": (duration > 0).then(|| values.iter().map(|(v, dt)| v * *dt as f64).sum::<f64>() / duration as f64),
        "peak": values.last().unwrap().0,
        "median": (values[(values.len()-1)/2].0 + values[values.len()/2].0) / 2.0,
        "p95": values[(values.len() * 95).div_ceil(100) - 1].0,
        "intervals": values.len(),
        "observed_ms": duration,
    })
}

fn complete_memory_sample(row: &Sample) -> bool {
    row.memory_processes > 0 && row.expected_processes == Some(row.memory_processes)
}

/// Only display measured totals when the observed process set was covered.
pub(crate) fn observed_private_bytes(row: &Sample) -> Option<u64> {
    row.private_bytes.filter(|_| complete_memory_sample(row))
}

/// The collector matches PID + creation time. Requiring both endpoint counts
/// also excludes an exiting child whose absence would look like a CPU drop.
pub(crate) fn matched_interval(previous: Option<&Sample>, row: &Sample) -> bool {
    previous.is_some_and(|prev| {
        row.phase == prev.phase
            && row.client == prev.client
            && row.attempt == prev.attempt
            && row.interval_ms > 0
            && row.elapsed_ms.checked_sub(prev.elapsed_ms) == Some(row.interval_ms)
            && row.processes > 0
            && prev.processes == row.processes
            && prev.expected_processes == Some(prev.processes)
            && row.expected_processes == Some(row.processes)
            && row.cpu_processes == row.processes
            && row.cpu_seconds_delta.is_some()
            && row.cpu_percent_core.is_some()
            && row.cpu_percent_machine.is_some()
    })
}

fn matched_cpu(samples: &[Sample]) -> impl Iterator<Item = &Sample> + Clone {
    samples
        .windows(2)
        .filter_map(|pair| matched_interval(Some(&pair[0]), &pair[1]).then_some(&pair[1]))
}

/// Weighted by the elapsed time of usable intervals, never total phase time.
pub(crate) fn comparison_cpu_core(samples: &[Sample]) -> Option<f64> {
    let (seconds, ms) = matched_cpu(samples)
        .filter_map(|s| s.cpu_seconds_delta.map(|cpu| (cpu, s.interval_ms)))
        .fold((0.0, 0u64), |(total, ms), (cpu, delta)| {
            (total + cpu, ms + delta)
        });
    (ms > 0).then(|| seconds * 100_000.0 / ms as f64)
}

fn memory_stats(samples: &[&Sample], field: impl Fn(&Sample) -> Option<u64>) -> Value {
    let points: Vec<_> = samples
        .iter()
        .filter(|row| complete_memory_sample(row))
        .filter_map(|row| {
            field(row).map(|value| (row.elapsed_ms, value))
        })
        .collect();
    let Some((&(start, first), &(stop, last))) = points.first().zip(points.last()) else {
        return Value::Null;
    };
    let mut values: Vec<_> = points.iter().map(|point| point.1).collect();
    values.sort_unstable();
    let n = values.len() as f64;
    let mean_time = points
        .iter()
        .map(|point| (point.0 - start) as f64 / 1000.0)
        .sum::<f64>()
        / n;
    let mean_bytes = values.iter().map(|value| *value as f64).sum::<f64>() / n;
    let (cross, variance) = points
        .iter()
        .fold((0.0, 0.0), |(cross, variance), (time, bytes)| {
            let dt = (*time - start) as f64 / 1000.0 - mean_time;
            (
                cross + dt * (*bytes as f64 - mean_bytes),
                variance + dt * dt,
            )
        });
    json!({
        "samples": values.len(),
        "observed_ms": stop - start,
        "peak": values.last(),
        "median": (values[(values.len() - 1)/2] as f64 + values[values.len()/2] as f64) / 2.0,
        "p95": values[(values.len() * 95).div_ceil(100) - 1],
        "growth_bytes": (values.len() >= 2).then_some(last as i64 - first as i64),
        "slope_bytes_per_second": (values.len() >= 3 && variance > 0.0).then(|| cross / variance)
    })
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn plot(
    samples: &[Sample],
    title: &str,
    value: impl Fn(Option<&Sample>, &Sample) -> Option<f64>,
) -> String {
    let points: Vec<_> = samples
        .iter()
        .enumerate()
        .filter_map(|(i, s)| value(i.checked_sub(1).map(|j| &samples[j]), s).map(|v| (i, v)))
        .collect();
    if points.is_empty() {
        return format!("<h2>{title}</h2><p>N/A</p>");
    }
    let x = samples.last().unwrap().elapsed_ms.max(1) as f64;
    let y = points.iter().map(|p| p.1).fold(1.0, f64::max);
    let mut dots = String::new();
    let mut previous = None;
    for (i, v) in points {
        let row = &samples[i];
        // Never draw a connecting line through missing observations or phase boundaries.
        let continuous = previous == Some(i)
            && row.interval_ms > 0
            && i > 0
            && row.phase == samples[i - 1].phase
            && row.client == samples[i - 1].client
            && row.attempt == samples[i - 1].attempt;
        let _ = write!(
            dots,
            "{}{:.1},{:.1}{} ",
            if continuous { "L" } else { "M" },
            590.0 * row.elapsed_ms as f64 / x + 4.0,
            125.0 - 115.0 * v / y,
            if continuous { "" } else { "h0" }
        );
        previous = Some(i + 1);
    }
    format!("<h2>{title}</h2><p>Thang dọc 0–{y:.2} · Trục ngang 0–{:.1} giây</p><svg viewBox='0 0 600 130' role='img' aria-label='{title}'><path d='{dots}' fill='none' stroke='#17614e' stroke-width='2' stroke-linecap='round'/></svg>", x / 1000.0)
}

pub(crate) fn write(
    path: &Path,
    mode: &str,
    app_hash: Option<&str>,
    hardware: &Value,
    steps: &[Step],
    samples: &[Sample],
    previous: Option<&Path>,
) -> io::Result<()> {
    write_files(path, mode, app_hash, hardware, steps, samples, previous)?;
    export(path)
}

pub(crate) fn write_files(
    path: &Path,
    mode: &str,
    app_hash: Option<&str>,
    hardware: &Value,
    steps: &[Step],
    samples: &[Sample],
    previous: Option<&Path>,
) -> io::Result<()> {
    let profile = json!({"schema_version": 1, "toolkit_version": env!("CARGO_PKG_VERSION"), "hardware": hardware});
    json_file(&path.join("HARDWARE.json"), &profile)?;
    json_file(&path.join("hardware-profile.json"), &profile)?;
    let complete = samples.iter().filter(|row| complete_memory_sample(row));
    let private_peak = complete.clone().filter_map(|s| s.private_bytes).max();
    let ws_peak = complete.filter_map(|s| s.working_set_bytes).max();
    let stability: Vec<_> = samples.iter().filter(|row| row.phase == "idle").collect();
    let growth = memory_stats(&stability, |row| row.private_bytes)["growth_bytes"].as_i64();
    let startup = steps
        .iter()
        .find(|step| step.name == "first_launch")
        .and_then(|step| step.milliseconds);
    let responsive = steps
        .iter()
        .find(|step| step.name == "first_window_responsive")
        .and_then(|step| step.milliseconds);
    let groups: std::collections::BTreeSet<_> = samples
        .iter()
        .map(|row| (row.client, row.phase, row.attempt))
        .collect();
    let phase_summaries: Vec<_> = groups
        .into_iter()
        .map(|(client, phase, attempt)| {
            let in_group = |row: &&Sample| row.client == client && row.phase == phase && row.attempt == attempt;
            let rows: Vec<_> = samples.iter().filter(in_group).collect();
            let cpu = matched_cpu(samples).filter(in_group);
            let excluded_ms = rows.iter().map(|s| s.interval_ms).sum::<u64>()
                - cpu.clone().map(|s| s.interval_ms).sum::<u64>();
            let private = memory_stats(&rows, |s| s.private_bytes);
            let working_set = memory_stats(&rows, |s| s.working_set_bytes);
            json!({"phase":phase,"client":client,"attempt":attempt,"samples":rows.len(),
            "peak_private_bytes":private.get("peak"),
            "peak_working_set_bytes":working_set.get("peak"),
            "excluded_cpu_ms": excluded_ms,
            "no_cpu_interval_samples": rows.iter().filter(|s| s.interval_ms == 0).count(),
            "attributed_cpu_intervals": rows.iter().filter(|row| row.cpu_processes > 0).count(),
            "complete_memory_samples": rows.iter().filter(|row| complete_memory_sample(row)).count(),
            "private_bytes":private,
            "working_set":working_set,
            "private_working_set":memory_stats(&rows,|s|s.private_working_set_bytes),
            "cpu_core":cpu_stats(cpu.clone(),|s|s.cpu_percent_core),
            "cpu_machine":cpu_stats(cpu,|s|s.cpu_percent_machine)})
        })
        .collect();
    let mut benchmark = json!({
        "schema_version": 1, "toolkit_version": env!("CARGO_PKG_VERSION"), "mode": mode,
        "app_sha256": app_hash, "subsystems": hardware.get("subsystems"), "run_outcome": hardware.get("run_outcome"), "execution_scope": hardware.get("execution_scope"), "test_options": hardware.get("test_options"), "media": hardware.get("media_benchmark"), "usage_markers": hardware.get("usage_markers"), "official_comparison": hardware.get("official_comparison"), "official_workload_comparison": hardware.get("official_workload_comparison"), "battery": hardware.get("battery_test"), "steps": steps, "sample_count": samples.len(),
        "workload_scope": if mode == "full" { "production Quick then separately labelled offline synthetic harness" } else { "see mode and phase" },
        "target_interval_ms": if matches!(mode, "media" | "ci_media") { 500 } else { 2000 }, "first_window_ms": startup,
        "window_message_responsive_ms": responsive, "authenticated_ui_ready_ms": null,
        "phases": phase_summaries, "peak_private_bytes": private_peak, "peak_working_set_bytes": ws_peak,
        "memory_peak_requires_complete_processes": true,
        "idle_private_growth_bytes": growth,
        "cpu_requires_matched_endpoints": true,
        "cpu_seconds_observed": matched_cpu(samples).filter_map(|s| s.cpu_seconds_delta).reduce(|a,b|a+b),
        "cpu_core": cpu_stats(matched_cpu(samples), |s| s.cpu_percent_core),
        "cpu_machine": cpu_stats(matched_cpu(samples), |s| s.cpu_percent_machine),
        "collector_sampling_wall_ms": samples.iter().map(|s| s.collector_ms).sum::<u64>(),
        "collector_sampling_cpu_ms": samples.iter().filter_map(|s| s.collector_cpu_ms).reduce(|a,b|a+b),
        "counter_worker_wall_ms_observed": samples.iter().filter_map(|s| s.counter_worker_ms).reduce(|a,b|a+b),
        "counter_worker_cpu_ms_observed": samples.iter().filter_map(|s| s.counter_worker_cpu_ms).reduce(|a,b|a+b),
        "late_intervals": samples.iter().filter(|s| s.interval_ms > if matches!(mode, "media" | "ci_media") { 800 } else { 2500 }).count(),
        "limits": ["Working Set may count shared pages repeatedly", "Process transfer counters are not disk or network in isolation",
            "Reported memory peaks require full observed process coverage; partial samples remain in the CSV",
            "Sampled CPU requires the same observed processes at both endpoints; excluded_cpu_ms omits zero-duration baselines. Partial CPU remains in METRICS.csv",
            "Short-lived or inaccessible descendants can be missed", "WM_NULL response verifies the window message pump only; authenticated UI readiness is unmeasured",
            "Private Working Set and Working Set share the same PSAPI EX2 observation; invalid or incomplete private totals are blank",
            "Slow samples are attached once with age; Windows provider CPU and final in-flight worker samples are excluded",
            "Intervals reset when the phase changes; process snapshots are not kernel tracing",
            "Frame counters, per-process hard faults, context switches and network counters unavailable",
            "GPU counter reports the highest observed engine instance, not a sum across engines",
            "System hard fault read ops count disk read operations, not the number of page faults"],
    });
    // Compare prior numeric fields only. Never re-emit input paths or arbitrary text.
    if let Some(old) = previous {
        let old_bench: Option<Value> = fs::read(old.join("BENCHMARK.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        let old_hw: Option<Value> = fs::read(old.join("HARDWARE.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        let keys = ["cpu", "gpu", "system", "display", "power_plan"];
        let same = old_hw.as_ref().is_some_and(|v| {
            keys.iter().all(|key| {
                v["hardware"][key] == hardware[*key] && !hardware[*key]["value"].is_null()
            })
        }) && old_bench.as_ref().is_some_and(|v| {
            v["mode"] == mode
                && v["schema_version"] == 1
                && [v, hardware].iter().all(|run| {
                    run["run_outcome"].is_null() || run["run_outcome"] == "pass"
                })
                && v["execution_scope"] == hardware["execution_scope"]
                && v["test_options"]["idle_seconds"] == hardware["test_options"]["idle_seconds"]
                && v["test_options"]["fixture_seconds"]
                    == hardware["test_options"]["fixture_seconds"]
                && v["test_options"]["requested_duration_minutes"]
                    == hardware["test_options"]["requested_duration_minutes"]
                && v["first_window_ms"].is_number()
                && startup.is_some()
        }) && !hardware["power"]["value"]["ACLineStatus"].is_null()
            && old_hw.as_ref().is_some_and(|v| {
                v["hardware"]["power"]["value"]["ACLineStatus"]
                    == hardware["power"]["value"]["ACLineStatus"]
            });
        if let Some(old) = old_bench.filter(|_| same) {
            benchmark["comparison"] = json!({
                "previous_first_window_ms": old["first_window_ms"].as_u64(),
                "previous_peak_private_bytes": old["peak_private_bytes"].as_u64()
                    .filter(|_| old["memory_peak_requires_complete_processes"] == true),
                "scope": "same observed configuration and mode; background load may differ"
            });
        } else {
            benchmark["comparison"] = json!({"status":"skip", "reason":"conditions_not_matched"});
        }
    }
    json_file(&path.join("BENCHMARK.json"), &benchmark)?;

    let records = hardware["official_comparison"]
        .as_array()
        .filter(|records| {
            records.len() == 2
                && records
                    .iter()
                    .all(|row| row["condition_matches"] == true && row["completed"] == true)
        });
    let pairs = hardware["official_workload_comparison"]
        .as_array()
        .filter(|pairs| !pairs.is_empty());
    if records.is_some() || pairs.is_some() {
        let mut csv = File::create(path.join("COMPARISON.csv"))?;
        writeln!(csv, "client,phase,startup_ms,peak_private_bytes,average_cpu_percent_core,executable_bytes,sample_count,duration_ms")?;
        for row in records.into_iter().flatten() {
            writeln!(
                csv,
                "{},logged_out_idle,{},{},{},{},{},{}",
                if row["client"] == "lite" {
                    "lite"
                } else {
                    "official"
                },
                cell(row["startup_ms"].as_u64()),
                cell(row["peak_private_bytes"].as_u64()),
                cell(row["cpu_percent_core"].as_f64()),
                cell(row["executable_bytes"].as_u64()),
                cell(row["sample_count"].as_u64()),
                cell(row["duration_ms"].as_u64())
            )?;
        }
        if let Some(pairs) = pairs {
            const PHASES: &[&str] = &[
                "qr_login",
                "logged_in_warmup",
                "logged_in_steady",
                "minimized_chat",
                "post_media_idle",
                "minimized_active_call",
                "minimized_after_call",
                "post_call_idle",
                "tray_idle",
                "background_sync",
                "direct_chat",
                "group_chat",
                "scroll",
                "image_transfer",
                "file_transfer",
                "voice_call",
                "video_call",
                "minimize_in_use",
                "restore_in_use",
                "end_call",
            ];
            for pair in pairs {
                let Some(phase) = pair["phase"]
                    .as_str()
                    .filter(|phase| PHASES.contains(phase))
                else {
                    continue;
                };
                for client in ["lite", "official"] {
                    let row = &pair[client];
                    writeln!(
                        csv,
                        "{client},{phase},,{},{},,{},{}",
                        cell(row["peak_private_bytes"].as_u64()),
                        cell(row["cpu_percent_core"].as_f64()),
                        cell(row["sample_count"].as_u64()),
                        cell(row["duration_ms"].as_u64())
                    )?;
                }
            }
        }
    }

    let mut csv = File::create(path.join("METRICS.csv"))?;
    writeln!(csv, "elapsed_ms,interval_ms,phase,client,processes,cpu_processes,cpu_seconds_delta,cpu_percent_core,cpu_percent_machine,memory_processes,working_set_bytes,private_bytes,private_working_set_bytes,threads,handles,transfer_read_bytes_delta,transfer_write_bytes_delta,system_commit_bytes,system_disk_read_bytes_per_second,system_disk_write_bytes_per_second,system_hard_fault_read_ops_per_second,gpu_max_engine_percent,collector_ms,collector_cpu_ms,unix_ms,expected_processes,private_working_set_processes,counter_worker_ms,counter_worker_cpu_ms,counter_age_ms,attempt")?;
    fn cell<T: ToString>(value: Option<T>) -> String {
        value.map(|value| value.to_string()).unwrap_or_default()
    }
    for s in samples {
        writeln!(
            csv,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            s.elapsed_ms,
            s.interval_ms,
            s.phase,
            s.client,
            s.processes,
            s.cpu_processes,
            cell(s.cpu_seconds_delta),
            cell(s.cpu_percent_core),
            cell(s.cpu_percent_machine),
            s.memory_processes,
            cell(s.working_set_bytes),
            cell(s.private_bytes),
            cell(s.private_working_set_bytes),
            cell(s.threads),
            cell(s.handles),
            cell(s.transfer_read_bytes_delta),
            cell(s.transfer_write_bytes_delta),
            cell(s.system_commit_bytes),
            cell(s.system_disk_read_bytes_per_second),
            cell(s.system_disk_write_bytes_per_second),
            cell(s.system_hard_fault_read_ops_per_second),
            cell(s.gpu_max_engine_percent),
            s.collector_ms,
            cell(s.collector_cpu_ms),
            s.unix_ms,
            cell(s.expected_processes),
            s.private_working_set_processes,
            cell(s.counter_worker_ms),
            cell(s.counter_worker_cpu_ms),
            cell(s.counter_age_ms),
            cell(s.attempt)
        )?;
    }

    let mut summary = format!(
        "# Nhevio TestKit\n\nChế độ {mode}, {} mẫu.\n\n",
        samples.len()
    );
    let mut errors = String::new();
    for step in steps {
        let _ = writeln!(
            summary,
            "- {} — {} ({})",
            step.name, step.status, step.reason
        );
        if matches!(step.status, "fail" | "skip") {
            let _ = writeln!(errors, "{} {} {}", step.status, step.name, step.reason);
        }
    }
    let advice = crate::advisor::recommendations(hardware, &benchmark);
    let charts = [
        plot(samples, "Private Bytes (MiB)", |_, s| {
            observed_private_bytes(s).map(|bytes| bytes as f64 / 1048576.0)
        }),
        plot(
            samples,
            "CPU nhóm tiến trình (% công suất máy)",
            |prev, s| s.cpu_percent_machine.filter(|_| matched_interval(prev, s)),
        ),
        plot(samples, "GPU engine cao nhất (%)", |_, s| {
            s.gpu_max_engine_percent.map(|v| v as f64)
        }),
    ]
    .join("");
    let mut html = String::from("<!doctype html><html lang='vi'><meta charset='utf-8'><meta name='viewport' content='width=device-width'><meta http-equiv='Content-Security-Policy' content=\"default-src 'none'; style-src 'unsafe-inline'\"><title>Nhevio TestKit</title><style>body{font:16px system-ui;max-width:850px;margin:2rem auto;padding:0 1rem;color:#152f2a}pre{overflow:auto;padding:1rem;background:#f1f6f4}svg{width:100%;max-height:175px;background:#f1f6f4}</style><h1>Nhevio TestKit</h1>");
    html.push_str(&format!("<pre>{}</pre>{charts}<h2>Chỉ số và giới hạn</h2><pre>{}</pre><h2>Phần cứng</h2><pre>{}</pre><h2>Đề xuất</h2><pre>{}</pre></html>",
        html_escape(&summary), html_escape(&serde_json::to_string_pretty(&benchmark).unwrap()),
        html_escape(&serde_json::to_string_pretty(&profile).unwrap()), html_escape(&advice)));
    fs::write(path.join("REPORT.html"), html)?;
    fs::write(path.join("SUMMARY.md"), summary)?;
    fs::write(path.join("ERRORS.log"), errors)?;
    fs::write(path.join("OPTIMIZATION_RECOMMENDATIONS.md"), &advice)?;
    #[cfg(not(windows))]
    fs::write(path.join("optimization-recommendations.md"), advice)?;
    Ok(())
}

#[cfg(test)]
#[path = "../tests/fixtures/independent_report_regressions.rs"]
mod independent_review_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn batch_includes_only_selected_report_allowlist() {
        let base = std::env::temp_dir().join(format!("testkit-batch-{}", std::process::id()));
        let picked = create(&base, "20261211T100000Z").unwrap();
        let other = create(&base, "20261211T100001Z").unwrap();
        for input in [&picked, &other] {
            write(input, "hardware", None, &json!({}), &[], &[], None).unwrap();
            fs::write(input.join("session.json"), "DO_NOT_EXPORT").unwrap();
        }
        let name = picked.file_name().unwrap().to_str().unwrap();
        let selected = vec![name.to_owned(), "../../secret".into()];
        export_batch(&base, &selected).unwrap();
        export_batch(&base, &selected).unwrap();
        let archive =
            zip::ZipArchive::new(File::open(base.join("Reports/AI_HANDOFF_ALL.zip")).unwrap())
                .unwrap();
        assert_eq!(archive.len(), FILES.len());
        assert!(archive
            .file_names()
            .all(|entry| entry
                .is_ok_and(|entry| entry.starts_with(name) && !entry.contains("session"))));
        drop(archive);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn memory_stats_require_complete_observations() {
        let samples = [10, 30, 50, 900].map(|bytes| Sample {
            elapsed_ms: bytes * 100,
            private_bytes: Some(bytes),
            expected_processes: Some(1),
            memory_processes: usize::from(bytes < 900),
            ..Sample::default()
        });
        let samples: Vec<_> = samples.iter().collect();
        let stats = memory_stats(&samples, |s| s.private_bytes);
        assert_eq!(stats["samples"], 3);
        assert_eq!(stats["median"], 30.0);
        assert_eq!(stats["growth_bytes"], 40);
        assert_eq!(stats["slope_bytes_per_second"], 10.0);
    }

    #[test]
    fn reports_allowlist_and_handle_missing_counters() {
        let path = create(
            &std::env::temp_dir().join(format!("testkit-report-{}", std::process::id())),
            "fixture",
        )
        .unwrap();
        fs::write(path.join("session.json"), "DO_NOT_EXPORT").unwrap();
        let rows = [Sample {
            phase: "idle",
            private_bytes: Some(12),
            expected_processes: Some(1),
            memory_processes: 1,
            ..Sample::default()
        }];
        write(&path, "fixture", None, &json!({}), &[], &rows, None).unwrap();
        let mut archive =
            zip::ZipArchive::new(File::open(path.join("AI_HANDOFF.zip")).unwrap()).unwrap();
        assert_eq!(archive.len(), FILES.len());
        assert!(archive.by_name("session.json").is_err());
        let value: Value =
            serde_json::from_reader(archive.by_name("BENCHMARK.json").unwrap()).unwrap();
        assert!(value["cpu_machine"].is_null());
        assert_eq!(value["peak_private_bytes"], 12);
        assert!(fs::read_to_string(path.join("REPORT.html"))
            .unwrap()
            .contains("default-src 'none'"));
        drop(archive);
        fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }
    #[test]
    fn exports_comparison_only_when_both_cohorts_are_comparable() {
        let base = std::env::temp_dir().join(format!("testkit-comparison-{}", std::process::id()));
        let path = create(&base, "fixture").unwrap();
        let hardware = json!({"official_comparison":[
            {"client":"lite","condition_matches":true,"completed":true,"startup_ms":28},
            {"client":"official","condition_matches":true,"completed":true,"startup_ms":42},
        ]});
        write(&path, "comparison", None, &hardware, &[], &[], None).unwrap();
        let csv = fs::read_to_string(path.join("COMPARISON.csv")).unwrap();
        assert!(csv.contains("lite,logged_out_idle,28"));
        let mut archive =
            zip::ZipArchive::new(File::open(path.join("AI_HANDOFF.zip")).unwrap()).unwrap();
        assert!(archive.by_name("COMPARISON.csv").is_ok());
        let other = create(&base, "invalid").unwrap();
        let mut hardware = hardware;
        hardware["official_comparison"][0]["completed"] = json!(false);
        write(&other, "comparison", None, &hardware, &[], &[], None).unwrap();
        assert!(!other.join("COMPARISON.csv").exists());
        drop(archive);
        fs::remove_dir_all(base).unwrap();
    }
}
