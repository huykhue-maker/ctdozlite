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
use zalo_rust::store::{MessageStore, StoredMessage};

const THREADS: usize = 12;
const ROWS: usize = 1000;
const CACHE_BYTES: u64 = 12 * 1024 * 1024;

fn thread_id(index: usize) -> String {
    format!("100000000000000{:04}", index)
}

fn sqlite_fixture(path: &Path) -> Result<MessageStore> {
    let database = path.join("synthetic.db");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&database)?;
    drop(file);
    let mut store = MessageStore::open(database.to_str().context("fixture path must be Unicode")?)?;
    for thread in 0..THREADS {
        let tid = thread_id(thread);
        for row in 0..ROWS {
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
    ensure!(
        store.messages_for(&thread_id(0), ROWS)?.len() == ROWS,
        "SQLite fixture incomplete"
    );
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
    Ok(ColorImage::from_rgba_unmultiplied(
        [448, 252],
        decoded.as_raw(),
    ))
}

struct Request {
    thread: usize,
    image: Option<u8>,
    reconnect: u64,
}
struct Reply {
    thread: usize,
    messages: Vec<StoredMessage>,
    image: Option<(u8, ColorImage)>,
}

fn worker(store: MessageStore) -> (Sender<Request>, Receiver<Result<Reply>>) {
    let (request, commands) = channel::<Request>();
    let (events, reply) = channel();
    std::thread::spawn(move || {
        while let Ok(cmd) = commands.recv() {
            let result = (|| -> Result<Reply> {
                reconnect_cursor(cmd.reconnect)?;
                let messages = store.messages_for(&thread_id(cmd.thread), ROWS)?;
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
    (request, reply)
}

struct Harness {
    start: Instant,
    duration: Duration,
    requests: Sender<Request>,
    replies: Receiver<Result<Reply>>,
    pending: bool,
    thread: usize,
    cycle: u64,
    last_action: Instant,
    stage: u8,
    rows: Vec<StoredMessage>,
    textures: HashMap<String, TextureHandle>,
    image_cache: ResourceLru,
    completed: bool,
    failed: bool,
    result: std::path::PathBuf,
}

impl eframe::App for Harness {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let elapsed = self.start.elapsed();
        if elapsed >= self.duration {
            self.completed = !self.failed;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // Alternate chat/scroll, media, then idle to observe post-media release.
        let stage = ((elapsed.as_secs() * 4 / self.duration.as_secs().max(1)).min(3)) as u8;
        if stage != self.stage {
            self.stage = stage;
            std::fs::write(&self.result, stage.to_string()).ok();
            if stage >= 2 {
                self.textures.clear();
                self.image_cache = ResourceLru::new(CACHE_BYTES);
            }
        }
        if !self.pending && self.last_action.elapsed() >= Duration::from_millis(700) && stage < 3 {
            self.last_action = Instant::now();
            self.cycle += 1;
            let thread = (self.cycle / 3) as usize % THREADS;
            let image = (stage == 1).then_some(self.cycle as u8 % 60);
            self.pending = self
                .requests
                .send(Request {
                    thread,
                    image,
                    reconnect: self.cycle,
                })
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
                    if let Some((id, data)) = reply.image.filter(|_| stage == 1) {
                        let key = id.to_string();
                        let size = (data.size[0] * data.size[1] * 4) as u64;
                        let texture = ctx.load_texture(key.clone(), data, TextureOptions::LINEAR);
                        self.textures.insert(key.clone(), texture);
                        for evicted in self.image_cache.insert(key, size) {
                            self.textures.remove(&evicted);
                        }
                    }
                }
                Err(_) => {
                    self.failed = true;
                }
            }
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Zalo Lite TestKit · Full synthetic");
            ui.label(format!(
                "{} / {} giây · giai đoạn {stage} · hội thoại {}",
                elapsed.as_secs(),
                self.duration.as_secs(),
                self.thread + 1
            ));
            if stage == 1 {
                ui.horizontal_wrapped(|ui| {
                    for texture in self.textures.values().take(8) {
                        ui.image((texture.id(), egui::vec2(125.0, 70.0)));
                    }
                });
            }
            zalo_rust::gui::testkit_fixture::render_messages(
                ui,
                &self.rows,
                (stage < 3).then(|| (elapsed.as_secs_f32() * 220.0) % 18_000.0),
            );
        });
        ctx.request_repaint_after(Duration::from_millis(if stage < 3 { 33 } else { 1000 }));
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        if self.completed {
            let _ = std::fs::write(&self.result, "complete");
        }
    }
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
    ensure!(
        args.next().is_none() && duration <= 1200,
        "invalid fixture arguments"
    );
    let store = sqlite_fixture(&directory)?;
    reconnect_cursor(1)?;
    let _ = generated_image(1)?;
    if duration == 0 {
        let ctx = egui::Context::default();
        zalo_rust::gui::testkit_fixture::install_fonts(&ctx);
        let messages = store.messages_for(&thread_id(0), ROWS)?;
        let frame = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                zalo_rust::gui::testkit_fixture::render_messages(ui, &messages, Some(100.0));
            });
        });
        ensure!(!frame.shapes.is_empty(), "fixture production renderer did not emit shapes");
        std::fs::write(directory.join("status"), "data_verified")?;
        return Ok(());
    }
    if duration < 8 {
        bail!("interactive fixture too short");
    }
    let (requests, replies) = worker(store);
    let result = directory.join("status");
    std::fs::write(&result, "0")?;
    let proof = result.clone();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 650.0]),
        ..eframe::NativeOptions::default()
    };
    eframe::run_native(
        "Zalo Lite TestKit Fixture",
        options,
        Box::new(move |cc| {
            zalo_rust::gui::testkit_fixture::install_fonts(&cc.egui_ctx);
            Ok(Box::new(Harness {
                start: Instant::now(),
                duration: Duration::from_secs(duration),
                requests,
                replies,
                pending: false,
                thread: 0,
                cycle: 0,
                last_action: Instant::now(),
                stage: 0,
                rows: Vec::new(),
                textures: HashMap::new(),
                image_cache: ResourceLru::new(CACHE_BYTES),
                completed: false,
                failed: false,
                result,
            }))
        }),
    )
    .map_err(|_| anyhow::anyhow!("fixture GUI could not run"))?;
    ensure!(
        std::fs::read_to_string(proof).as_deref().ok() == Some("complete"),
        "fixture did not complete"
    );
    Ok(())
}

fn main() {
    if run().is_err() {
        std::process::exit(1);
    }
}
