"""A/B kiểm tra overhead trên Linux Xvfb bằng cùng một binary Lite đã sao chép riêng."""
import ctypes as c
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile
import time

if len(sys.argv) != 3:
    raise SystemExit("Usage: benchmark-runtime-log-linux.py LITE_EXECUTABLE OUTPUT_DIRECTORY")

binary = Path(sys.argv[1]).resolve()
output = Path(sys.argv[2])
output.mkdir(parents=True, exist_ok=True)
version = subprocess.check_output([binary, "--version"], text=True).strip()
if not version.startswith("Nhevio "):
    raise SystemExit("Expected a Nhevio Lite executable. Copy it outside target before running.")
x = c.CDLL("libX11.so.6")
t = c.CDLL("libXtst.so.6")
x.XOpenDisplay.restype = c.c_void_p
x.XSetInputFocus.argtypes = [c.c_void_p, c.c_ulong, c.c_int, c.c_ulong]
x.XKeysymToKeycode.argtypes = [c.c_void_p, c.c_ulong]
x.XKeysymToKeycode.restype = c.c_ubyte
x.XSync.argtypes = [c.c_void_p, c.c_int]
t.XTestFakeKeyEvent.argtypes = [c.c_void_p, c.c_uint, c.c_int, c.c_ulong]
display = x.XOpenDisplay(None)
if not display:
    raise RuntimeError("Xvfb display missing")

def close_window(window):
    x.XSetInputFocus(display, window, 1, 0)
    ctrl, q = [x.XKeysymToKeycode(display, key) for key in (0xffe3, ord("q"))]
    for code, pressed in ((ctrl, 1), (q, 1), (q, 0), (ctrl, 0)):
        t.XTestFakeKeyEvent(display, code, pressed, 0)
        x.XSync(display, 0)
        time.sleep(0.12)

def process_snapshot(pid):
    proc = Path("/proc") / str(pid)
    values = dict(re.findall(r"^([^:\n]+):\s*(\d+)", (proc/"status").read_text(), re.M))
    io = dict(re.findall(r"^(\w+): (\d+)$", (proc/"io").read_text(), re.M))
    ticks = (proc/"stat").read_text().rsplit(")", 1)[1].split()
    return { "rss_kib": int(values["VmRSS"]), "threads": int(values["Threads"]),
             "cpu_ticks": int(ticks[11])+int(ticks[12]), "process_write_bytes": int(io["write_bytes"]) }

def sample(on, profile):
    args = [str(binary), "--gui", "--data-dir", str(profile), "--proxy", "http://127.0.0.1:1"]
    if not on:
        args.append("--no-runtime-log")
    stamp = time.monotonic()
    with (profile/"fixture-console.txt").open("wb") as console:
        with subprocess.Popen(args, stdout=console, stderr=subprocess.STDOUT) as app:
            try:
                window = None
                for _ in range(160):
                    if app.poll() is not None:
                        raise RuntimeError("Nhevio exited before window")
                    tree = subprocess.check_output(["xwininfo", "-root", "-tree"], text=True)
                    match = re.search(r'^\s*(0x[\da-f]+) "Nhevio"', tree, re.M)
                    if match:
                        window = int(match[1], 16)
                        break
                    time.sleep(0.04)
                if window is None:
                    raise RuntimeError("Nhevio window not found")
                startup = time.monotonic() - stamp
                time.sleep(2)
                base = process_snapshot(app.pid)
                time.sleep(8)
                final = process_snapshot(app.pid)
                stamp = time.monotonic()
                close_window(window)
                if app.wait(timeout=8) != 0:
                    raise RuntimeError("Nhevio did not quit cleanly")
                shutdown = time.monotonic() - stamp
            finally:
                if app.poll() is None:
                    app.kill()
                    app.wait()
    runtime_log = profile / "logs" / "NHEVIO_RUNTIME.md"
    assert runtime_log.exists() == on
    assert not (profile/"session.json").exists()
    if on:
        body = runtime_log.read_text()
        lines = [json.loads(line) for line in body.splitlines() if line.startswith('{"build_commit"')]
        assert lines[0]["event"] == "STARTUP_BEGIN"
        assert any(line["event"] == "APPLICATION_READY" for line in lines)
        assert lines[-1]["event"] == "SHUTDOWN_COMPLETE"
        (output/"NHEVIO_RUNTIME.md").write_text(
            "<!-- Mẫu từ hồ sơ tổng hợp, không đăng nhập. Linux Xvfb, không phải dữ liệu ASUS. -->\n\n" + body
        )
    return {"enabled":on,"startup_ms":round(startup*1000),"shutdown_input_window_ms":round(shutdown*1000),
            "idle_rss_mib":round(final["rss_kib"]/1024,3),"threads":final["threads"],
            "idle_process_cpu_ms":(final["cpu_ticks"]-base["cpu_ticks"])*1000/os.sysconf("SC_CLK_TCK"),
            "idle_process_write_bytes":final["process_write_bytes"]-base["process_write_bytes"],
            "runtime_log_bytes":runtime_log.stat().st_size if on else 0}

with tempfile.TemporaryDirectory(prefix="nhevio-runtime-ab-") as tmp:
    results = []
    for i,on in enumerate((False,True,True,False,True,False,False,True)):
        profile = Path(tmp)/f"Hồ sơ tổng hợp {i}"
        profile.mkdir()
        run = sample(on,profile)
        results.append(run)
        print(json.dumps(run), flush=True)
summary = {}
for on in (False,True):
    variants = [run for run in results if run["enabled"] == on]
    summary[str(on)] = {key:statistics.median(run[key] for run in variants) for key in variants[0] if key != "enabled"}
(output/"linux-xvfb-overhead.json").write_text(json.dumps({"method":"same debug binary; 8 isolated profiles; localhost proxy; 8s idle window; external Xvfb","records":results,"median":summary},indent=2)+"\n")
print(json.dumps(summary))
