"""Run the packaged DJ with a simulated provider and synthetic PCM. No library changes."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
from dj_smoke import binary, clicks, qa

# Only the temporary copy sees the stub provider and decoder.
WORKER = """
import sys, json
for line in sys.stdin:
    msg = json.loads(line)
    name = msg.get('page', '').split('=')[-1]
    host = 'test.googlevideo.com' if 'youtube.com' in msg.get('page', '') else 'test.sndcdn.com'
    path = '/first' if name == 'fixture0000' else '/next'
    print(json.dumps([msg['id'], 'https://' + host + path]), flush=True)
"""
DECODER = """
import os, sys, time, struct
rate = int(sys.argv[sys.argv.index('-ar')+1])
block = struct.pack('<ff', .15, .15) * 2048
first = sys.argv[sys.argv.index('-i')+1].endswith('/first')
if rate != 22050 and not first:
    time.sleep(float(os.environ['START_DELAY']))
    sys.stdout.buffer.write(block)
    sys.stdout.buffer.flush()
    time.sleep(float(os.environ['STALL']))
for _ in range(rate * 80 // 2048):
    sys.stdout.buffer.write(block)
"""

def run(delay, stall, baseline=False, long_mix=False):
    with tempfile.TemporaryDirectory(dir=qa) as tmp:
        home = Path(tmp)
        exe = home / 'MacOS/Musica'
        exe.parent.mkdir()
        shutil.copy2(binary, exe)
        worker = home / 'Resources/stream_worker.py'
        worker.parent.mkdir()
        worker.write_text(WORKER)
        decoder = home / 'data/bin/ffmpeg'
        decoder.parent.mkdir(parents=True)
        decoder.write_text(f'#!{sys.executable}\n' + DECODER)
        decoder.chmod(0o755)
        tracks = [clicks(home, 120), dict(title='Synthetic PCM', artist='Test',
                  source=dict(Url='https://soundcloud.com/musica-fixture/test'), duration_ms=32000)]
        settings = dict(volume=0, fast_start=False, preload=False, autoplay_radio=False,
                        dj_seconds=10, dj_fade=3)
        if long_mix:
            tracks = [dict(title=f'Synthetic PCM {i}', artist='Test',
                           source=dict(YouTube=f'fixture{i:04d}'), duration_ms=80000)
                      for i in range(82)]
            settings.update(fast_start=True, dj_seconds=60, dj_fade=12)
        state = dict(settings=settings, last_queue=tracks, last_index=0)
        (home / 'data/library.json').write_text(json.dumps(state))
        cmd = [exe, '--screenshot', home/'result.png', '--resume', '--test-dj',
               '--volume', '0', '--page', 'queue', '--play-seconds', '1']
        env = dict(os.environ, MUSICA_HOME=tmp, START_DELAY=str(delay), STALL=str(stall))
        started = time.monotonic()
        proc = subprocess.Popen(cmd, env=env, stderr=subprocess.PIPE, text=True)
        try:
            _, log = proc.communicate(timeout=75 if long_mix else 23)
        except subprocess.TimeoutExpired:
            proc.kill()
            _, log = proc.communicate()
        elapsed = time.monotonic() - started
        print(log[-1200:], flush=True)
        if baseline:
            return
        assert proc.returncode == 0 and 'DJ fade 0 -> 1' in log and 'crossfade finished' in log
        assert 'DJ missing_frames=0' in log
        assert log.count('first_pcm') == 1
        key, position = json.loads((home / 'data/position.json').read_text())
        if long_mix:
            assert key == 'yt:fixture0001' and 11900 <= position < 13000, position
            assert 59 < elapsed < 65, elapsed
        else:
            assert key.startswith('url:') and 2600 <= position < 4500, position
        print(f'DJ OK · delay={delay}s stall={stall}s position={position}ms elapsed={elapsed:.2f}s', flush=True)

if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--baseline', action='store_true')
    parser.add_argument('--long', action='store_true', help='82 simulated streams, 60 seconds per track, 12 second fade')
    args = parser.parse_args()
    if args.long:
        run(31, 0, args.baseline, long_mix=True)
        sys.exit(0)
    run(14, 0, args.baseline)
    if not args.baseline:
        run(0, 12, False)
