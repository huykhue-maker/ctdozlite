//! Execute the automatic stage plan and publish one handoff archive.

use super::*;

pub(crate) fn automatic(
    root: &Path,
    preset: crate::orchestrator::Preset,
    cancel: &AtomicBool,
    events: &dyn Fn(crate::orchestrator::Event),
    headless: bool,
) -> std::io::Result<(PathBuf, bool)> {
    use crate::orchestrator::{Event, Preset, Stage};
    use serde_json::json;
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::create_dir_all(root.join("Reports"))?;
    let _lock = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(root.join("Reports/.automatic.lock"))?;
    let path = report::create(root, &hardware::stamp())?;
    let previous = latest_other(root, Some(&path));
    let progress = |label: &str| events(Event::Detail(label.into()));
    let mut run = Runs {
        collector: Collector::new(),
        rows: Vec::new(),
        steps: Vec::new(),
        cancel,
        progress: &progress,
        exit_failed: false,
        options: Options::default(),
        events: Some(events),
    };
    let mut inventory = json!({});
    let mut app_hash = None;
    let mut ready = false;
    let profile = Scratch(path.join(".temporary-profile"));
    let app = App::new(root);
    let express = matches!(preset, Preset::Express);
    for stage in Stage::ALL {
        events(Event::Started(stage));
        let begin = run.steps.len();
        let stop = cancel.load(Ordering::Relaxed);
        let label = match stage {
            Stage::Hardware => "hardware",
            Stage::Package => "package",
            Stage::FirstLaunch => "first_launch",
            Stage::WindowLifecycle => "window_lifecycle",
            Stage::Subsystems => "full_fixture",
            Stage::Media => "media_software_fixture",
            Stage::Export => "handoff",
        };
        if stage != Stage::Export
            && (stop || !ready && !matches!(stage, Stage::Hardware | Stage::Package))
        {
            run.steps.push(step(
                label,
                "skip",
                if stop {
                    "cancelled"
                } else {
                    "package_prerequisite_failed"
                },
            ));
        } else {
            match stage {
                Stage::Hardware => {
                    let probe = path.join(".hardware-probe.json");
                    let result = probe_hardware(&path, &probe, cancel);
                    if let Some(hardware) = result {
                        inventory = hardware;
                        run.steps
                            .push(step(label, "pass", "hardware_probe_completed"));
                    } else if cancel.load(Ordering::Relaxed) {
                        run.steps.push(step(label, "skip", "cancelled"));
                    } else {
                        run.steps
                            .push(step(label, "skip", "hardware_watchdog_or_probe_failure"));
                    }
                    let _ = std::fs::remove_file(probe);
                }
                Stage::Package => match package::verify(root) {
                    Ok(hash) => {
                        app_hash = Some(hash);
                        run.steps
                            .push(step(label, "pass", "checksums_and_amd64_verified"));
                        let version = version(&app);
                        ready = version.status == "pass";
                        run.steps.push(version);
                    }
                    Err(reason) => run.steps.push(step(label, "fail", reason)),
                },
                Stage::FirstLaunch | Stage::WindowLifecycle if headless => {
                    run.steps.push(step(
                        label,
                        "skip",
                        "interactive_desktop_not_exercised_in_ci",
                    ));
                }
                Stage::FirstLaunch => {
                    if std::fs::create_dir(&profile.0).is_ok() {
                        run.launch(&app, &profile.0, false, express, preset.idle_seconds());
                    } else {
                        run.steps
                            .push(step(label, "fail", "temporary_profile_unavailable"));
                    }
                }
                Stage::WindowLifecycle => {
                    if profile.0.is_dir() && !run.exit_failed {
                        run.launch(&app, &profile.0, true, express, preset.idle_seconds());
                    } else {
                        run.steps
                            .push(step(label, "skip", "first_launch_prerequisite_failed"));
                    }
                    if profile
                        .0
                        .join("crash.log")
                        .metadata()
                        .is_ok_and(|file| file.len() > 0)
                    {
                        run.steps.push(step(
                            "crash_marker",
                            "fail",
                            "lite_reported_unexpected_exit_or_panic",
                        ));
                    }
                }
                Stage::Subsystems => {
                    match run.full_fixture(
                        root,
                        &path,
                        if headless {
                            0
                        } else {
                            preset.fixture_seconds()
                        },
                        preset.datasets(),
                    ) {
                        Ok(Some(evidence)) => inventory["subsystems"] = evidence,
                        Ok(None) => {}
                        Err(_) => run.steps.push(step(label, "fail", "fixture_io_failed")),
                    }
                }
                Stage::Media => {
                    let scratch = Scratch(path.join(".media-fixture"));
                    if std::fs::create_dir(&scratch.0).is_ok() {
                        let media = crate::media::run(
                            root,
                            &scratch.0,
                            cancel,
                            &progress,
                            &mut run.collector,
                            &mut run.rows,
                            headless || !matches!(preset, Preset::Deep),
                        );
                        run.steps.push(match media["status"].as_str() {
                            Some("pass") => step(label, "pass", "h264_roundtrip_completed"),
                            Some("skip") => step(label, "skip", "install_app_local_ffmpeg"),
                            _ if cancel.load(Ordering::Relaxed) => step(label, "skip", "cancelled"),
                            _ => step(label, "fail", "h264_roundtrip_failed"),
                        });
                        inventory["media_benchmark"] = media;
                    } else {
                        run.steps.push(step(label, "fail", "fixture_io_failed"));
                    }
                }
                Stage::Export => {
                    if profile.0.is_dir() && std::fs::remove_dir_all(&profile.0).is_err() {
                        run.steps.push(step(
                            "profile_cleanup",
                            "fail",
                            "profile_excluded_from_export",
                        ));
                    }
                    run.steps.push(step(
                        "real_usage",
                        "skip",
                        "requires_user_consent_and_authenticated_participants",
                    ));
                    let failed = run.steps.iter().any(|step| step.status == "fail");
                    inventory["run_outcome"] = json!(if stop {
                        "cancelled"
                    } else if failed {
                        "fail"
                    } else {
                        "pass"
                    });
                    inventory["test_options"] = json!({
                        "idle_seconds": preset.idle_seconds(),
                        "fixture_seconds": if headless { 0 } else { preset.fixture_seconds() },
                    });
                    inventory["execution_scope"] = json!({
                        "gui": if headless { "not_exercised" } else { "owned_lite_temporary_profile" },
                        "subsystems": "offline_synthetic",
                        "datasets": preset.datasets(),
                        "live_calls": false
                    });
                    let mode = if headless {
                        "ci_automatic"
                    } else {
                        preset.name()
                    };
                    report::write_files(
                        &path,
                        mode,
                        app_hash.as_deref(),
                        &inventory,
                        &run.steps,
                        &run.rows,
                        previous.as_deref(),
                    )?;
                    report::export_to(&path, &root.join("Reports/AI_HANDOFF_ALL.zip"))?;
                    run.steps.push(step(label, "pass", "handoff_published"));
                }
            }
        }
        if run.steps.len() == begin {
            run.steps
                .push(step(label, "skip", "no_completed_observation"));
        }
        events(Event::Completed(stage, run.steps[begin..].to_vec()));
    }
    Ok((
        path,
        !cancel.load(Ordering::Relaxed)
            && run.steps.iter().all(|s| s.status != "fail")
            && (!headless || inventory["subsystems"]["datasets"].is_array()),
    ))
}

fn probe_hardware(path: &Path, output: &Path, cancel: &AtomicBool) -> Option<serde_json::Value> {
    let mut child = Command::new(std::env::current_exe().ok()?)
        .arg("--probe-hardware")
        .arg(path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()?;
    let job = Job::own(&mut child).ok()?;
    let deadline = Instant::now() + Duration::from_secs(25);
    let success = loop {
        if let Ok(Some(status)) = child.try_wait() {
            break status.success();
        }
        if Instant::now() >= deadline || cancel.load(Ordering::Relaxed) {
            break false;
        }
        std::thread::sleep(Duration::from_millis(80));
    };
    drop(job);
    let _ = child.wait();
    success
        .then(|| {
            std::fs::read(output)
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        })
        .flatten()
}
