//! Offline workload for the standalone TestKit, separate from the production app.

#![cfg_attr(windows, windows_subsystem = "windows")]

use anyhow::{bail, ensure, Context, Result};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use zalo_rust::media_resources::ResourceLru;
use zalo_rust::socket::{extract_queue_cursor, pull_frame_with_cursor, CMD_CTRL_PULL_CTRL};
use zalo_rust::store::{MessageStore, StoredMessage, StoredThread};

const THREADS: usize = 512;
const PAGE: usize = 240;
const AVATARS: usize = 16;
const CACHE_BYTES: u64 = 12 * 1024 * 1024;

fn thread_id(index: usize) -> String {
    format!("100000000000000{:04}", index)
}

fn sqlite_fixture(path: &Path, datasets: &[usize]) -> Result<MessageStore> {
    let database = path.join("synthetic.db");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&database)?;
    drop(file);
    let mut store = MessageStore::open(database.to_str().context("fixture path must be Unicode")?)?;
    for thread in 0..THREADS {
        let tid = thread_id(thread);
        store.upsert_thread(&StoredThread {
            thread_id: tid.clone(),
            name: format!("Hội thoại {thread:04}"),
            ..Default::default()
        })?;
        for row in 0..datasets.get(thread).copied().unwrap_or(1) {
            store.upsert_message(&StoredMessage {
                msg_id: format!("2{:04}{:014}", thread, row),
                thread_id: tid.clone(),
                sender_id: "1000000000000000001".into(),
                sender_name: "Người gửi tổng hợp".into(),
                text: format!("Tin nhắn tổng hợp {row:04} · Hội thoại {thread:02}"),
                msg_type: "chat.msg".into(),
                ts: 1_700_000_000_000 + row as i64 * 1000,
                is_outgoing: row % 2 == 0,
                raw_json: "{}".into(),
            })?;
        }
    }
    store.quick_check_for_testkit()?;
    for (thread, &count) in datasets.iter().enumerate() {
        let id = thread_id(thread);
        ensure!(
            store.count_messages(&id)? == count,
            "SQLite fixture incomplete"
        );
        let mut history = zalo_rust::chat::Thread {
            id,
            ..Default::default()
        };
        ensure!(
            store.hydrate_thread_page(&mut history, PAGE)? == PAGE,
            "history page incomplete"
        );
    }
    Ok(store)
}

fn reconnect_cursor(sequence: u64) -> Result<()> {
    let last = (1_000_000_000 + sequence).to_string();
    let payload = json!({"data":{"controls":[{"actionId":last,"content":{"act":"upload_batch"}}]}});
    let cursor = extract_queue_cursor(CMD_CTRL_PULL_CTRL, 1, &payload);
    ensure!(cursor.is_some(), "fixture cursor missing");
    let frame = pull_frame_with_cursor(CMD_CTRL_PULL_CTRL, 1, "fixture", cursor.as_ref());
    let body: serde_json::Value = serde_json::from_slice(&frame[4..])?;
    ensure!(
        body["first"] == false && body.get("lastId") == cursor.as_ref(),
        "reconnect cursor mismatch"
    );
    Ok(())
}

fn generated_image(seed: u8) -> Result<ColorImage> {
    use image::{DynamicImage, ImageFormat, RgbaImage};
    let image = RgbaImage::from_fn(448, 252, |x, y| {
        image::Rgba([
            (x as u8).wrapping_add(seed),
            (y as u8).wrapping_mul(2),
            ((x ^ y) as u8).rotate_left(1),
            255,
        ])
    });
    let mut png = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image).write_to(&mut png, ImageFormat::Png)?;
    let decoded = image::load_from_memory(png.get_ref())?.to_rgba8();
    // Feed synthetic letterboxed frames through the same crop as the call renderer.
    let mut padded = RgbaImage::new(448, 268);
    image::imageops::replace(&mut padded, &decoded, 0, 8);
    let (width, height, pixels) =
        zalo_rust::media::crop_testkit_video_frame(padded.as_raw(), 448, 268);
    ensure!(
        (width, height) == (448, 252),
        "video frame crop did not remove the synthetic letterbox"
    );
    Ok(ColorImage::from_rgba_unmultiplied([width, height], &pixels))
}

struct Request {
    thread: usize,
    image: Option<u8>,
    reconnect: u64,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum FixtureStage {
    History,
    Media,
    Release,
    Idle,
}

impl FixtureStage {
    fn at(elapsed: Duration, target: Duration) -> Self {
        match elapsed.as_millis() * 4 / target.as_millis() {
            0 => Self::History,
            1 => Self::Media,
            2 => Self::Release,
            _ => Self::Idle,
        }
    }

    fn status(self) -> &'static str {
        match self {
            Self::History => "0",
            Self::Media => "1",
            Self::Release => "2",
            Self::Idle => "3",
        }
    }

    fn has_textures(self) -> bool {
        matches!(self, Self::History | Self::Media)
    }
}

enum Work {
    Load(Request),
    Stage(FixtureStage),
}

struct Reply {
    thread: usize,
    messages: Vec<StoredMessage>,
    image: Option<(u8, ColorImage)>,
}

fn worker(
    store: MessageStore,
    status: std::path::PathBuf,
) -> (
    Sender<Work>,
    Receiver<Result<Reply>>,
    std::thread::JoinHandle<()>,
) {
    let (request, commands) = channel::<Work>();
    let (events, reply) = channel();
    let handle = std::thread::spawn(move || {
        while let Ok(work) = commands.recv() {
            let cmd = match work {
                Work::Load(cmd) => cmd,
                Work::Stage(stage) => {
                    let _ = std::fs::write(&status, stage.status());
                    continue;
                }
            };
            let result = (|| -> Result<Reply> {
                reconnect_cursor(cmd.reconnect)?;
                let messages = store.messages_for(&thread_id(cmd.thread), PAGE)?;
                let image = cmd
                    .image
                    .map(|id| generated_image(id).map(|data| (id, data)))
                    .transpose()?;
                Ok(Reply {
                    thread: cmd.thread,
                    messages,
                    image,
                })
            })();
            if events.send(result).is_err() {
                break;
            }
        }
    });
    (request, reply, handle)
}

struct Harness {
    start: Instant,
    duration: Duration,
    requests: Sender<Work>,
    replies: Receiver<Result<Reply>>,
    pending: bool,
    thread: usize,
    cycle: u64,
    last_action: Instant,
    stage: FixtureStage,
    rows: Vec<StoredMessage>,
    textures: HashMap<String, TextureHandle>,
    image_cache: ResourceLru,
    completed: bool,
    failed: bool,
    finished: Sender<(bool, u64, usize, bool)>,
    conversation_count: usize,
    rendered: u64,
    peak_textures: usize,
    texture_release: bool,
    avatar_sources: Vec<(String, ColorImage)>,
    avatar_urls: Vec<String>,
    avatars: HashMap<String, TextureHandle>,
    avatar_loading: std::collections::HashSet<String>,
}

impl eframe::App for Harness {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let elapsed = self.start.elapsed();
        if elapsed >= self.duration {
            self.completed = !self.failed;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let stage = FixtureStage::at(elapsed, self.duration);
        if stage != self.stage {
            self.stage = stage;
            self.failed |= self.requests.send(Work::Stage(stage)).is_err();
            if stage == FixtureStage::Release {
                self.textures.clear();
                self.avatars.clear();
                let empty = std::collections::HashSet::new();
                self.image_cache.shrink_to_budget(0, &empty);
                self.texture_release = self.image_cache.used() == 0;
            }
        }
        if !self.pending
            && self.last_action.elapsed() >= Duration::from_millis(700)
            && stage != FixtureStage::Idle
        {
            self.last_action = Instant::now();
            self.cycle += 1;
            let thread = (self.cycle / 3) as usize % self.conversation_count;
            let image = (stage == FixtureStage::Media).then_some(self.cycle as u8 % 60);
            self.pending = self
                .requests
                .send(Work::Load(Request {
                    thread,
                    image,
                    reconnect: self.cycle,
                }))
                .is_ok();
            if !self.pending {
                self.failed = true;
            }
        }
        if let Ok(reply) = self.replies.try_recv() {
            self.pending = false;
            match reply {
                Ok(reply) => {
                    self.thread = reply.thread;
                    self.rows = reply.messages;
                    if let Some((id, data)) = reply.image.filter(|_| stage == FixtureStage::Media) {
                        let key = id.to_string();
                        let size = (data.size[0] * data.size[1] * 4) as u64;
                        let texture = ctx.load_texture(key.clone(), data, TextureOptions::LINEAR);
                        self.textures.insert(key.clone(), texture);
                        for evicted in self.image_cache.insert(key, size) {
                            self.textures.remove(&evicted);
                        }
                        self.peak_textures = self.peak_textures.max(self.textures.len());
                    }
                }
                Err(_) => {
                    self.failed = true;
                }
            }
        }
        self.rendered += 1;
        for (key, image) in self.avatar_sources.drain(..) {
            let texture = ctx.load_texture(&key, image, TextureOptions::LINEAR);
            self.avatars.insert(key, texture);
        }
        egui::SidePanel::left("synthetic_conversations").show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .vertical_scroll_offset(((self.cycle as usize * 9) % THREADS * 24) as f32)
                .show_rows(ui, 24.0, THREADS, |ui, range| {
                    for n in range {
                        ui.horizontal(|ui| {
                            let (rect, _) = ui
                                .allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                            if stage.has_textures() {
                                zalo_rust::gui::testkit_fixture::render_avatar(
                                    ui,
                                    rect,
                                    &self.avatar_urls[n % AVATARS],
                                    &self.avatars,
                                    &mut self.avatar_loading,
                                );
                            }
                            ui.label(format!("Hội thoại {n:04}"));
                        });
                    }
                });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Nhevio TestKit · Full synthetic");
            ui.label(format!(
                "{} / {} giây · giai đoạn {} · hội thoại {}",
                elapsed.as_secs(),
                self.duration.as_secs(),
                stage.status(),
                self.thread + 1
            ));
            if stage == FixtureStage::Media {
                ui.horizontal_wrapped(|ui| {
                    for texture in self.textures.values().take(8) {
                        ui.image((texture.id(), egui::vec2(125.0, 70.0)));
                    }
                });
            }
            let scroll_extent = (self.rows.len().saturating_sub(24) * 24).max(1) as f32;
            zalo_rust::gui::testkit_fixture::render_messages(
                ui,
                &self.rows,
                (stage != FixtureStage::Idle)
                    .then(|| (elapsed.as_secs_f32() * 220.0) % scroll_extent),
            );
        });
        ctx.request_repaint_after(Duration::from_millis(if stage != FixtureStage::Idle {
            33
        } else {
            1000
        }));
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = self.finished.send((
            self.completed,
            self.rendered,
            self.peak_textures,
            self.texture_release,
        ));
    }
}

fn avatar_fixture() -> (Vec<String>, Vec<(String, ColorImage)>) {
    let urls: Vec<_> = (0..AVATARS)
        .map(|index| format!("https://fixture.invalid/avatar/synthetic-{index}.png"))
        .collect();
    let assets = urls
        .iter()
        .enumerate()
        .map(|(index, url)| {
            let key = zalo_rust::chat::avatar_file_key(Some(url)).unwrap_or_else(|| url.clone());
            let asset = egui::ColorImage::new(
                [64, 64],
                egui::Color32::from_rgb(40 + 10 * index as u8, 100, 180),
            );
            (format!("avt_{}", zalo_rust::crypto::md5_hex(&key)), asset)
        })
        .collect();
    (urls, assets)
}

fn audio_fixture() -> Result<usize> {
    let pcm: Vec<_> = (0..16_000)
        .map(|i| (i as f32 * 0.1728).sin() * 0.1)
        .collect();
    let encoded = zalo_rust::audio::encode_mono_mp3_16k(&pcm)?;
    ensure!(
        encoded.len() > 1000,
        "audio encoder produced insufficient data"
    );
    Ok(encoded.len())
}

fn run() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let directory = std::path::PathBuf::from(args.next().context("fixture directory missing")?);
    ensure!(
        directory.is_absolute() && directory.is_dir(),
        "fixture requires a private directory"
    );
    let duration = args
        .next()
        .and_then(|value| value.to_str()?.parse::<u64>().ok())
        .context("fixture duration missing")?;
    let datasets: Vec<usize> = args
        .next()
        .as_deref()
        .and_then(|value| value.to_str())
        .unwrap_or("1000,10000,50000")
        .split(',')
        .map(str::parse)
        .collect::<std::result::Result<_, _>>()?;
    ensure!(
        matches!(
            datasets.as_slice(),
            [1000] | [1000, 10000] | [1000, 10000, 50000]
        ),
        "unknown dataset"
    );
    ensure!(
        args.next().is_none() && duration <= 3600,
        "invalid fixture arguments"
    );
    let setup = Instant::now();
    let store = sqlite_fixture(&directory, &datasets)?;
    let setup_ms = setup.elapsed().as_millis() as u64;
    let audio_bytes = audio_fixture()?;
    let status = directory.join("status");
    let evidence = directory.join("evidence.json");
    reconnect_cursor(1)?;
    let _ = generated_image(1)?;
    if duration == 0 {
        let ctx = egui::Context::default();
        zalo_rust::gui::testkit_fixture::configure_context(&ctx);
        let messages = store.messages_for(&thread_id(0), PAGE)?;
        let frame = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                zalo_rust::gui::testkit_fixture::render_messages(ui, &messages, Some(100.0));
            });
        });
        ensure!(
            !frame.shapes.is_empty(),
            "fixture production renderer did not emit shapes"
        );
        let (requests, responses, worker) = worker(store, status.clone());
        requests.send(Work::Load(Request {
            thread: 0,
            image: Some(1),
            reconnect: 1,
        }))?;
        let response = responses.recv_timeout(Duration::from_secs(5))??;
        ensure!(
            response.messages.len() == PAGE && response.image.is_some(),
            "worker fixture incomplete"
        );
        drop(requests);
        ensure!(worker.join().is_ok(), "fixture worker did not stop");
        std::fs::write(
            &evidence,
            serde_json::to_vec(&json!({
                "datasets": datasets, "sqlite_quick_check":true, "sqlite_setup_ms":setup_ms,"conversation_count":THREADS,
                "history_page_rows":PAGE,"synthetic_audio_mp3_bytes":audio_bytes,"synthetic_video_crop":[448,252],"worker_joined":true,
                "render_scope":"headless_egui","texture_release":null
            }))?,
        )?;
        std::fs::write(&status, "data_verified")?;
        return Ok(());
    }
    if duration < 8 {
        bail!("interactive fixture too short");
    }
    let (requests, replies, worker) = worker(store, status.clone());
    std::fs::write(&status, "0")?;
    let (avatar_urls, avatar_sources) = avatar_fixture();
    let (finished, outcome) = channel();
    let conversation_count = datasets.len();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 650.0]),
        ..eframe::NativeOptions::default()
    };
    eframe::run_native(
        "Nhevio TestKit Fixture",
        options,
        Box::new(move |cc| {
            zalo_rust::gui::testkit_fixture::configure_context(&cc.egui_ctx);
            Ok(Box::new(Harness {
                start: Instant::now(),
                duration: Duration::from_secs(duration),
                requests,
                replies,
                pending: false,
                thread: 0,
                cycle: 0,
                last_action: Instant::now(),
                stage: FixtureStage::History,
                rows: Vec::new(),
                textures: HashMap::new(),
                image_cache: ResourceLru::new(CACHE_BYTES),
                completed: false,
                failed: false,
                finished,
                conversation_count,
                rendered: 0,
                peak_textures: 0,
                texture_release: false,
                avatar_sources,
                avatar_urls,
                avatars: HashMap::new(),
                avatar_loading: Default::default(),
            }))
        }),
    )
    .map_err(|_| anyhow::anyhow!("fixture GUI could not run"))?;
    ensure!(worker.join().is_ok(), "fixture worker did not stop");
    let (completed, frames, textures, released) = outcome.try_recv()?;
    ensure!(
        completed && released && textures > 0,
        "fixture did not finish rendering and release"
    );
    std::fs::write(
        &evidence,
        serde_json::to_vec(&json!({
            "datasets": datasets, "sqlite_quick_check":true, "sqlite_setup_ms":setup_ms,"conversation_count":THREADS,
            "history_page_rows":PAGE,"synthetic_audio_mp3_bytes":audio_bytes,"synthetic_video_crop":[448,252],"worker_joined":true,
            "render_scope":"interactive_egui","frames":frames,"peak_image_textures":textures,"avatar_fixture_textures":AVATARS,
            "texture_handles_released":released,"gpu_driver_reclamation_verified":false
        }))?,
    )?;
    std::fs::write(&status, "complete")?;
    Ok(())
}

fn main() {
    let execute = || {
        #[cfg(feature = "testkit-ui-preview")]
        if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--preview-ui")) {
            return run_preview();
        }
        run()
    };
    if let Err(error) = execute() {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
}

#[cfg(feature = "testkit-ui-preview")]
fn run_preview() -> Result<()> {
    let mut args = std::env::args().skip(2);
    let directory = std::path::PathBuf::from(args.next().context("preview directory missing")?);
    ensure!(directory.is_absolute(), "preview directory must be absolute");
    // A new directory prevents the preview from opening any saved profile.
    std::fs::create_dir(&directory)?;
    std::env::set_current_dir(directory)?;
    let scene = args.next().context("preview scene missing")?;
    let dark = match args.next().as_deref() {
        Some("dark") => true,
        Some("light") => false,
        _ => bail!("expected light or dark"),
    };
    let width = args.next().as_deref().unwrap_or("1080").parse::<u32>()?;
    let height = args.next().as_deref().unwrap_or("700").parse::<u32>()?;
    ensure!(args.next().is_none(), "unexpected preview arguments");
    ensure!((480..=1600).contains(&width) && (360..=1200).contains(&height), "invalid preview size");
    let title = "Nhevio — Xem trước";
    let viewport = egui::ViewportBuilder::default()
        .with_decorations(false)
        .with_inner_size([width as f32, height as f32]);
    eframe::run_native(
        title,
        eframe::NativeOptions { viewport, ..Default::default() },
        Box::new(move |cc| Ok(Box::new(zalo_rust::gui::testkit_fixture::preview(cc, &scene, dark)?))),
    )
    .map_err(|error| anyhow::anyhow!("preview failed: {error}"))
}
