"""Run against an installed or extracted .deb inside an isolated desktop session."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / 'macos'))
from dj_smoke import clicks

binary = Path(sys.argv[1]).resolve()
screenshot = Path(sys.argv[2]).resolve()
print(subprocess.check_output([binary, '--version'], text=True).strip(), flush=True)
helper = binary.parents[1] / 'lib/musica/yt-dlp'
print('yt-dlp', subprocess.check_output([helper, '--version'], text=True).strip(), flush=True)

with tempfile.TemporaryDirectory() as folder:
    home = Path(folder)
    data = home / 'data'
    data.mkdir()
    tracks = [clicks(home, bpm) for bpm in (120, 90, 122, 140)]
    env = dict(os.environ, MUSICA_HOME=folder)
    decoded = subprocess.check_output([binary, '--decode-test', home/'120.wav'], env=env, text=True)
    print(decoded.strip(), flush=True)
    assert 'reported 24000 ms' in decoded
    settings = dict(volume=0, language='es', autoplay_radio=False, dj_seconds=10, dj_fade=3)
    state = dict(last_queue=tracks, last_index=0, local_tracks=tracks, settings=settings)
    (data / 'library.json').write_text(json.dumps(state))
    cmd = [binary, '--screenshot', screenshot, '--resume', '--test-dj', '--page', 'queue',
           '--play-seconds', '0', '--volume', '0']
    with subprocess.Popen(cmd, env=env) as player:
        try:
            deadline = time.monotonic() + 60
            while player.poll() is None and time.monotonic() < deadline:
                result = subprocess.run(['playerctl', '-p', 'musica', 'status'],
                                        capture_output=True, text=True, timeout=5)
                if result.stdout.strip() == 'Playing':
                    print('MPRIS OK', flush=True)
                    break
                time.sleep(0.25)
            else:
                raise AssertionError('MPRIS player not found or not playing')
            # Software rendering under CPU emulation can take longer than a track.
            # Hold the first mix for the screenshot even on these slow displays.
            while player.poll() is None and time.monotonic() < deadline:
                saved = json.loads((data / 'library.json').read_text())
                if saved['last_index'] == 2:
                    subprocess.run(['playerctl', '-p', 'musica', 'pause'], timeout=5)
                    break
                time.sleep(0.1)
            if '--capture-xvfb' in sys.argv:
                # Under CPU emulation, waiting for 120 software-rendered frames
                # can exceed the app's screenshot timeout. Use isolated Xvfb only.
                time.sleep(2)
                subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-f', 'x11grab',
                                '-video_size', '1280x800', '-i', os.environ['DISPLAY'],
                                '-frames:v', '1', str(screenshot)], check=True, timeout=10)
                assert player.poll() is None
                player.terminate()
                player.wait(timeout=5)
            else:
                assert player.wait(timeout=150) == 0
        finally:
            if player.poll() is None:
                player.kill()
    assert screenshot.read_bytes().startswith(b'\x89PNG')
    state = json.loads((data / 'library.json').read_text())
    assert state['last_index'] == 2, state['last_index']
    key, ms = json.loads((data / 'position.json').read_text())
    assert key.endswith('122.wav') and ms >= 2500, (key, ms)
    print('DJ 120 -> 122 OK', ms, 'ms')
