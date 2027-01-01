"""Run the real SayHand Windows CLI against a synthetic desktop and local model stub.

No user screen or account credentials. The stub determines its answer by
decoding the actual captured crop, and blocks until both requests overlap.
"""
from __future__ import annotations

import argparse
import base64
import ctypes
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from PIL import Image, ImageGrab


COLORS = {"read-red": (220, 24, 24), "read-blue": (24, 90, 220)}
CROP = (104, 104)


def check_crop(pixels: Image.Image, question: str) -> tuple[int, int, int]:
    if pixels.size != CROP:
        raise AssertionError(f"unexpected crop size: {pixels.size}")
    expected = COLORS[question]
    r, g, b = pixels.convert("RGB").getpixel((CROP[0] // 2, CROP[1] // 2))
    if max(abs(r - expected[0]), abs(g - expected[1]), abs(b - expected[2])) > 32:
        raise AssertionError(f"wrong real crop for {question}: {(r, g, b)}")
    return r, g, b


def make_handler(report: dict, evidence: Path):
    barrier = threading.Barrier(2, timeout=20)
    lock = threading.Lock()

    class Handler(BaseHTTPRequestHandler):
        def do_POST(self):
            try:
                assert self.path.endswith("/responses"), self.path
                assert self.headers.get("Authorization") == "Bearer smoke-local-only"
                request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                assert not request.get("tools"), "unexpected input tools"
                assert "previous_response_id" not in request
                parts = request["input"][0]["content"]
                assert len(parts) == 2
                question = parts[0]["text"]
                assert question in COLORS
                assert parts[1]["type"] == "input_image"
                prefix, encoded = parts[1]["image_url"].split(",", 1)
                assert prefix == "data:image/jpeg;base64"
                jpeg = base64.b64decode(encoded, validate=True)
                with Image.open(io.BytesIO(jpeg)) as crop:
                    rgb = check_crop(crop, question)
                with lock:
                    assert question not in report["requests"], "duplicate request"
                    report["requests"][question] = {"size": list(CROP), "rgb": list(rgb)}
                    (evidence / f"{question}.jpg").write_bytes(jpeg)
                # This can only pass when two requests are executing concurrently.
                barrier.wait()
                time.sleep(1.5)  # leave real worker windows visible for enumeration
                answer = f"observed-{question.removeprefix('read-')}"
                events = [
                    {"type": "response.output_text.delta", "delta": answer},
                    {"type": "response.completed", "response": {
                        "id": question, "service_tier": "default",
                        "usage": {"input_tokens": 1, "output_tokens": 1}}},
                ]
                payload = "".join("event: x\ndata: " + json.dumps(e) + "\n\n" for e in events).encode()
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.send_header("Content-Length", str(len(payload)))
                self.end_headers()
                self.wfile.write(payload)
            except Exception as e:
                with lock:
                    report["errors"].append(str(e))
                try:
                    barrier.abort()
                    self.send_error(500, "desktop smoke assertion failed")
                except OSError:
                    pass

        def log_message(self, *_):
            pass

    return Handler


def actual_worker_windows(pid: int) -> int:
    from ctypes import wintypes
    user = ctypes.windll.user32
    count = 0
    callback = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user.EnumWindows.argtypes = [callback, wintypes.LPARAM]
    user.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
    user.IsWindowVisible.argtypes = [wintypes.HWND]
    user.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
    @callback
    def visit(hwnd, _):
        nonlocal count
        owner = wintypes.DWORD()
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user.IsWindowVisible(hwnd):
            title = ctypes.create_unicode_buffer(120)
            user.GetWindowTextW(hwnd, title, len(title))
            if title.value == "sayhand pointer":
                count += 1
        return True
    user.EnumWindows(visit, 0)
    return count


def write_result(report, evidence):
    (evidence / "result.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps(report, ensure_ascii=False), flush=True)
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as f:
            f.write("\n### Native desktop runtime smoke\n\n")
            f.write(f"**{report['status']}**\n\n")
            f.write(f"```json\n{json.dumps(report, indent=2)}\n```\n")


def run(exe: Path, evidence: Path):
    evidence.mkdir(parents=True, exist_ok=True)
    report = {"status": "FAILED", "requests": {}, "peak_visible_worker_windows": 0, "errors": []}
    if sys.platform != "win32":
        raise RuntimeError("native desktop runtime smoke requires Windows")
    from ctypes import wintypes
    user = ctypes.windll.user32
    user.SetProcessDpiAwarenessContext.argtypes = [wintypes.HANDLE]
    user.SetProcessDpiAwarenessContext(wintypes.HANDLE(-4))
    user.OpenInputDesktop.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    user.OpenInputDesktop.restype = wintypes.HANDLE
    user.CloseDesktop.argtypes = [wintypes.HANDLE]
    desktop = user.OpenInputDesktop(0, False, 1)
    if not desktop:
        report.update(status="SKIPPED", reason="Windows runner has no accessible interactive desktop")
        write_result(report, evidence)
        return
    user.CloseDesktop(desktop)

    import tkinter as tk
    root = None
    proc = None
    server = None
    try:
        root = tk.Tk()
        root.title("SayHand synthetic desktop fixture")
        root.overrideredirect(True)
        root.attributes("-topmost", True)
        if root.winfo_screenwidth() < 600 or root.winfo_screenheight() < 300:
            report.update(status="SKIPPED", reason="runner desktop too small for the controlled fixture")
            return
        root.geometry("550x240+30+30")
        canvas = tk.Canvas(root, width=550, height=240, bg="#ffffff", highlightthickness=0)
        canvas.pack()
        canvas.create_rectangle(10, 10, 260, 230, fill="#dc1818", outline="")
        canvas.create_rectangle(290, 10, 540, 230, fill="#185adc", outline="")
        root.update()
        time.sleep(0.5)
        root.update()
        x, y = canvas.winfo_rootx(), canvas.winfo_rooty()
        rects = {"read-red": [x+60, y+60, x+164, y+164],
                 "read-blue": [x+340, y+60, x+444, y+164]}

        # Verify that the fixture really is visible before the program sends anything.
        # Capture only the two synthetic areas, not the full desktop.
        for name, rect in rects.items():
            with ImageGrab.grab(bbox=tuple(rect)) as crop:
                check_crop(crop, name)
        server = ThreadingHTTPServer(("127.0.0.1", 0), make_handler(report, evidence))
        server.daemon_threads = True
        threading.Thread(target=server.serve_forever, daemon=True).start()
        with tempfile.TemporaryDirectory(prefix="sayhand-smoke-") as tmp:
            home = Path(tmp)
            config = home / "settings.toml"
            config.write_text(f"""[app]
proxy = "none"
check_updates = false
[model]
provider = "openai"
[provider.openai]
auth = "api_key"
model = "gpt-6.1-terra"
tier = "default"
url = "http://127.0.0.1:{server.server_port}/v1"
key_env = "SAYHAND_SMOKE_KEY"
[mouse]
look = "neon"
[log]
dir = "logs"
pictures = false
text = false
""", encoding="utf-8")
            tasks = home / "tasks.json"
            tasks.write_text(json.dumps({"display": 1, "jobs": [
                {"name": name, "rect": rect, "question": name}
                for name, rect in rects.items()
            ]}), encoding="utf-8")
            env = {**os.environ, "SAYHAND_SMOKE_KEY": "smoke-local-only"}
            proc = subprocess.Popen([str(exe), "--config", str(config),
                "parallel-inspect", str(tasks), "--send-crops"],
                cwd=home, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                encoding="utf-8", errors="replace")
            deadline = time.monotonic() + 115
            while proc.poll() is None and time.monotonic() < deadline:
                root.update()
                report["peak_visible_worker_windows"] = max(
                    report["peak_visible_worker_windows"], actual_worker_windows(proc.pid))
                time.sleep(0.05)
            if proc.poll() is None:
                proc.kill()
                raise AssertionError("real CLI exceeded timeout")
            output, _ = proc.communicate(timeout=5)
            report["process_exit"] = proc.returncode
            report["stdout"] = output[-5000:]
            assert proc.returncode == 0, output
            assert not report["errors"], report["errors"]
            assert set(report["requests"]) == set(COLORS), report["requests"]
            assert all(f"observed-{k.removeprefix('read-')}" in output for k in COLORS), output
            assert report["peak_visible_worker_windows"] >= 2, "actual worker overlay windows were not both visible"
            report["status"] = "PASSED"
    except Exception as e:
        report["errors"].append(str(e))
        raise
    finally:
        if proc and proc.poll() is None:
            proc.kill()
        if server:
            server.shutdown()
            server.server_close()
        if root:
            root.destroy()
        write_result(report, evidence)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("exe", type=Path)
    parser.add_argument("--evidence", type=Path, default=Path("desktop-smoke-evidence"))
    args = parser.parse_args()
    run(args.exe.resolve(), args.evidence.resolve())
