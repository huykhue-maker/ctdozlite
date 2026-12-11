//! Run local FFmpeg fixtures against explicit CPU and hardware-backed paths.

use crate::{
    collector::{Collector, Job},
    report::Sample,
};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

const FRAMES: u64 = 240;
const FRAME_ARGUMENT: &str = "240";
const INPUT: &[&str] = &["-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=30"];
const PREFIX: &[&str] = &[
    "-nostdin",
    "-hide_banner",
    "-loglevel",
    "error",
    "-xerror",
    "-progress",
    "pipe:1",
    "-protocol_whitelist",
    "file,pipe",
    "-threads",
    "2",
];

fn ffmpeg(root: &Path) -> Option<PathBuf> {
    [root.join("App/ffmpeg.exe"), root.join("App/bin/ffmpeg.exe")]
        .into_iter()
        .find(|candidate| candidate.is_file())
}

fn version(path: &Path) -> Option<String> {
    let mut process = Command::new(path)
        .creation_flags(CREATE_NO_WINDOW)
        .arg("-version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut stdout = process.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut output = Vec::new();
        (&mut stdout).take(256).read_to_end(&mut output).ok()?;
        std::io::copy(&mut stdout, &mut std::io::sink()).ok()?;
        let text = String::from_utf8_lossy(&output);
        let token = text
            .lines()
            .next()?
            .strip_prefix("ffmpeg version ")?
            .split_whitespace()
            .next()?;
        (token.len() <= 48
            && token
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || b".+_-".contains(&ch)))
        .then(|| token.to_owned())
    });
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if let Ok(Some(status)) = process.try_wait() {
            if status.success() {
                return reader.join().ok().flatten();
            }
            return None;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let _ = process.kill();
    let _ = process.wait();
    None
}

struct Trial {
    status: &'static str,
    elapsed_ms: u64,
    exit_code: Option<i32>,
    cpu_seconds: Option<f64>,
    peak_job_commit_bytes: Option<u64>,
    remaining: Option<u32>,
    frames: Option<u64>,
    gpu_peak: Option<u64>,
}

impl Trial {
    fn report(&self, backend: &str, operation: &str) -> Value {
        let wall_seconds = self.elapsed_ms as f64 / 1000.0;
        json!({"backend":backend,"operation":operation,"status":self.status,
            "wall_ms":self.elapsed_ms,"exit_code":self.exit_code,"cpu_seconds":self.cpu_seconds,
            "cpu_percent_core":self.cpu_seconds.filter(|_| wall_seconds > 0.0).map(|s| s / wall_seconds * 100.0),
            "frames_per_second":(self.status == "pass" && wall_seconds > 0.0).then(||FRAMES as f64 / wall_seconds),
            "peak_job_commit_bytes":self.peak_job_commit_bytes, "active_processes_before_cleanup":self.remaining,
            "frames_observed":self.frames, "gpu_peak_engine_percent":self.gpu_peak, "dropped_frames":null})
    }
}

struct Runner<'a> {
    exe: &'a Path,
    fixture: &'a Path,
    cancel: &'a AtomicBool,
    collector: &'a mut Collector,
    rows: &'a mut Vec<Sample>,
}

impl Runner<'_> {
    fn trial(&mut self, phase: &'static str, options: &[&str], output: &str) -> Trial {
        let mut result = Trial {
            status: "spawn_failed",
            elapsed_ms: 0,
            exit_code: None,
            cpu_seconds: None,
            peak_job_commit_bytes: None,
            remaining: None,
            frames: None,
            gpu_peak: None,
        };
        if self.cancel.load(Ordering::Relaxed) {
            result.status = "cancelled";
            return result;
        }
        let mut command = Command::new(self.exe);
        command
            .current_dir(self.fixture)
            .creation_flags(CREATE_NO_WINDOW)
            .args(PREFIX)
            .args(options)
            .args(["-frames:v", FRAME_ARGUMENT, "-an", "-y"])
            .args(if output == "NUL" {
                ["-f", "null", "NUL"]
            } else {
                ["-f", "h264", output]
            })
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let start = Instant::now();
        let Ok(mut process) = command.spawn() else {
            return result;
        };
        let Ok(job) = Job::own(&mut process) else {
            result.status = "job_failed";
            return result;
        };
        let frames = process.stdout.take().map(|pipe| {
            std::thread::spawn(move || {
                BufReader::new(pipe.take(1024 * 1024))
                    .lines()
                    .map_while(Result::ok)
                    .filter_map(|line| line.strip_prefix("frame=")?.trim().parse::<u64>().ok())
                    .last()
            })
        });
        let row_start = self.rows.len();
        let mut next_sample = Instant::now();
        loop {
            if let Ok(Some(status)) = process.try_wait() {
                result.exit_code = status.code();
                result.status = if status.success() {
                    "pass"
                } else {
                    "backend_or_fixture_failed"
                };
                break;
            }
            if self.cancel.load(Ordering::Relaxed) {
                result.status = "cancelled";
                break;
            }
            if start.elapsed() >= Duration::from_secs(35) {
                result.status = "timeout";
                break;
            }
            if Instant::now() >= next_sample {
                let mut row = self.collector.sample(&job, phase);
                row.client = "ffmpeg_fixture";
                self.rows.push(row);
                if process.try_wait().is_ok_and(|exit| exit.is_none()) {
                    next_sample = Instant::now() + Duration::from_millis(500);
                } else {
                    continue;
                }
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        result.elapsed_ms = if result.exit_code.is_some() {
            crate::collector::exited_wall_ms(&process)
        } else {
            None
        }
        .unwrap_or_else(|| start.elapsed().as_millis() as u64);
        result.cpu_seconds = job.cpu_seconds();
        result.peak_job_commit_bytes = job.peak_commit();
        result.remaining = job.active();
        drop(job);
        let _ = process.wait();
        result.frames = frames.and_then(|reader| reader.join().ok().flatten());
        result.gpu_peak = self.rows[row_start..]
            .iter()
            .filter_map(|row| row.gpu_max_engine_percent)
            .max();
        if result.status == "pass" && result.frames != Some(FRAMES) {
            result.status = "frame_count_mismatch";
        }
        result
    }
}

pub(crate) fn run(
    root: &Path,
    scratch: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(&str),
    collector: &mut Collector,
    rows: &mut Vec<Sample>,
    software_only: bool,
) -> Value {
    let Some(exe) = ffmpeg(root) else {
        return json!({"status":"skip","reason":"install_app_local_ffmpeg"});
    };
    let Some(version) = version(&exe) else {
        return json!({"status":"fail","reason":"ffmpeg_version_unavailable"});
    };
    let mut runs = Vec::new();
    progress("Media · tạo video H.264 từ hình ảnh tổng hợp.");
    let software: Vec<&str> = INPUT
        .iter()
        .copied()
        .chain(["-c:v", "libx264", "-preset", "fast", "-pix_fmt", "yuv420p"])
        .collect();
    let mut runner = Runner {
        exe: &exe,
        fixture: scratch,
        cancel,
        collector,
        rows,
    };
    let fixture = runner.trial("h264_fixture", &software, "fixture.h264");
    if fixture.status == "pass" {
        runs.push(
            runner
                .trial("h264_sw_encode", &software, "NUL")
                .report("libx264", "encode"),
        );
        let decode = runner.trial(
            "h264_sw_decode",
            &["-c:v", "h264", "-i", "fixture.h264"],
            "NUL",
        );
        runs.push(decode.report("software", "decode"));
        if !software_only {
            for (name, phase, options) in [
                (
                    "D3D11VA",
                    "h264_d3d11_decode",
                    &[
                        "-hwaccel",
                        "d3d11va",
                        "-hwaccel_output_format",
                        "d3d11",
                        "-i",
                        "fixture.h264",
                        "-vf",
                        "hwdownload,format=nv12",
                    ][..],
                ),
                (
                    "QSV",
                    "h264_qsv_decode",
                    &["-c:v", "h264_qsv", "-i", "fixture.h264"][..],
                ),
            ] {
                progress(&format!("Media · giải mã H.264 bằng {name}."));
                runs.push(runner.trial(phase, options, "NUL").report(name, "decode"));
            }
            for (name, phase, codec) in [
                (
                    "QSV",
                    "h264_qsv_encode",
                    &["-vf", "format=nv12", "-c:v", "h264_qsv"][..],
                ),
                (
                    "Media Foundation",
                    "h264_mf_encode",
                    &["-vf", "format=nv12", "-c:v", "h264_mf", "-hw_encoding", "1"][..],
                ),
            ] {
                progress(&format!("Media · mã hóa H.264 bằng {name}."));
                let options: Vec<_> = INPUT.iter().chain(codec).copied().collect();
                runs.push(runner.trial(phase, &options, "NUL").report(name, "encode"));
            }
        }
    }
    let ok = ["software", "libx264"].iter().all(|name| {
        runs.iter()
            .any(|trial| trial["backend"] == *name && trial["status"] == "pass")
    });
    let mut candidates = Vec::new();
    for (operation, software_name) in [("encode", "libx264"), ("decode", "software")] {
        let baseline = runs
            .iter()
            .find(|trial| trial["backend"] == software_name && trial["status"] == "pass");
        if let Some((speed, cpu)) = baseline.and_then(|trial| {
            Some((
                trial["frames_per_second"].as_f64()?,
                trial["cpu_seconds"].as_f64()?,
            ))
        }) {
            candidates.extend(runs.iter().filter(|trial| trial["operation"] == operation && trial["status"] == "pass"
                && trial["frames_per_second"].as_f64().is_some_and(|v| v >= speed)
                && trial["cpu_seconds"].as_f64().is_some_and(|v| v < cpu))
                .map(|trial| json!({"backend":trial["backend"],"operation":operation,
                    "basis":"at least software throughput with lower measured CPU seconds",
                    "validation":"repeat on target with power measurement before changing defaults"})));
        }
    }
    json!({"status":if ok {"pass"} else {"fail"},"ffmpeg_version":version,
        "fixture_setup":fixture.report("libx264","fixture_generation"),
        "fixture":{"width":1280,"height":720,"frames":FRAMES,"frames_per_second":30},
        "runs":runs,"candidates":candidates,"limits":["one trial per backend", "capability only when the forced backend completes",
            "throughput includes startup; process timestamps are preferred over collector wall time", "no per-backend power or dropped-frame measurement"]})
}
