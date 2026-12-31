"""Exercise the real non-DJ queue with silent local fixtures and interrupted pipes.
Run with python3 macos/stream_recovery_smoke.py target/release/musica.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import wave

# No streaming services are used. Only the test copy sees this resolver and FFmpeg.
WORKER = """
import sys, json, os
for line in sys.stdin:
    msg = json.loads(line)
    host = 'test.googlevideo.com' if 'youtube.com' in msg['page'] else 'test.sndcdn.com'
    path = 'new' if msg.get('refresh') else 'old'
    result = 'https://' + host + '/' + path
    if os.environ['DROP_MODE'] == 'reported':
        result = {'url': result, 'duration': 7.0}
    print(json.dumps([msg['id'], result]), flush=True)
"""
DECODER = """
import os, sys
args = sys.argv
mode = os.environ['DROP_MODE']
rate = int(args[args.index('-ar')+1])
start = float(args[args.index('-ss')+1]) if '-ss' in args else 0.
endpoint = args[args.index('-i')+1].split('/')[-1]
with open(os.environ['CALLS'], 'a') as f:
    print(endpoint, start, file=f)
if endpoint == 'new' and mode == 'offline':
    sys.exit(1)
cut = {'tail': 5.5, 'tail_error': 6.5, 'rounded': 6.75}.get(mode, 2)
end = 7 if endpoint == 'new' else cut
sys.stdout.buffer.write(bytes(round(rate * (end-start)) * 8))
sys.stdout.buffer.flush()
if mode in ('error', 'tail_error') and endpoint == 'old':
    sys.exit(1)
"""


def check(binary, mode, baseline):
    with tempfile.TemporaryDirectory(suffix=".noindex") as tmp:
        home = Path(tmp)
        exe = home / "MacOS/Musica"
        exe.parent.mkdir()
        shutil.copy2(binary, exe)
        resources = home / "Resources"
        resources.mkdir()
        (resources / "stream_worker.py").write_text(WORKER)
        decoder = home / "data/bin/ffmpeg"
        decoder.parent.mkdir(parents=True)
        decoder.write_text(f"#!{sys.executable}\n" + DECODER)
        decoder.chmod(0o755)
        queue = []
        for i in range(4):
            path = home / f"silent-{i}.wav"
            with wave.open(str(path), "wb") as f:
                f.setparams((2, 2, 48000, 0, 'NONE', ''))
                f.writeframes(bytes(4 * 48000))
            queue.append(dict(title=f"Silent {i}", artist="Test", source=dict(Local=str(path)),
                              duration_ms=1000))
        remote = dict(Url="https://soundcloud.com/musica-fixture/test") if mode == "error" else dict(YouTube="fixture0000")
        queue.insert(3, dict(title="Synthetic PCM", artist="Test", source=remote,
                             duration_ms=0 if mode in ("error", "reported") else 7000))
        settings = dict(language="en", volume=0, fast_start=True, preload=False,
                        autoplay_radio=False, check_updates_on_start=False, crossfade_ms=0)
        library = home / "data/library.json"
        library.write_text(json.dumps(dict(settings=settings, last_queue=queue)))
        calls = home / "calls"
        log = home / "log"
        with log.open("w") as err:
            proc = subprocess.Popen([exe, "--volume", "0", "--page", "queue", "--resume"],
                                    env=dict(os.environ, MUSICA_HOME=tmp, DROP_MODE=mode, CALLS=str(calls)),
                                    stderr=err)
            started = time.monotonic()
            remote_at = None
            try:
                while time.monotonic() - started < 22:
                    assert proc.poll() is None, log.read_text()[-500:]
                    state = json.loads(library.read_bytes())
                    index = state.get("last_index", 0)
                    if index == 3 and remote_at is None:
                        remote_at = time.monotonic()
                    if index == 4 or "Press Play to retry" in log.read_text():
                        break
                    time.sleep(0.04)
                assert remote_at and calls.exists(), log.read_text()[-500:]
                elapsed = time.monotonic() - remote_at
                events = calls.read_text().splitlines()
                print(f"{mode}: track 4 played for {elapsed:.2f}s, index={index}, opens={events}", flush=True)
                cut = {"tail": 5.5, "tail_error": 6.5}.get(mode, 2.0)
                if baseline:
                    assert index == 4 and elapsed < cut + .45 and events == ["old 0.0"]
                elif mode == "rounded":
                    assert index == 4 and 6.7 <= elapsed < 8 and events == ["old 0.0"]
                elif mode == "offline":
                    assert index == 3 and "Press Play to retry" in log.read_text()
                    assert events == ["old 0.0", "new 2.0", "new 2.0"]
                    assert json.loads((home / "data/position.json").read_text()) == ["yt:fixture0000", 2000]
                else:
                    assert index == 4 and 6.9 <= elapsed < 9.0
                    assert events == ["old 0.0", f"new {cut}"]
            finally:
                if proc.poll() is None:
                    proc.terminate()
                proc.wait(timeout=5)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--baseline", action="store_true")
    parser.add_argument("--tail", action="store_true", help="focus on the last two seconds")
    args = parser.parse_args()
    tests = ["tail", "tail_error"]
    if not args.tail:
        tests.extend(["early", "error", "offline"])
    if not args.baseline:
        tests.append("rounded")
        if not args.tail:
            tests.append("reported")
    for test in tests:
        check(args.binary, test, args.baseline)
