"""Real end-to-end checks, limited to two NASA mission voice recordings."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

root = Path(__file__).resolve().parents[1]
app = root / "dist/Musica.app/Contents/MacOS/Musica"
qa = root / "target/qa"
qa.mkdir(parents=True, exist_ok=True)
cases = [
    ("youtube", "NASA Apollo 11 Excerpt 2", {"YouTube": "MRxSKFYdJQQ"}, "YouTube Music"),
    ("soundcloud", "NASA Apollo 11 one small step Houston", {"Url": "https://soundcloud.com/nasa/apollo-11-thats-one-small-step-for-a-man"}, "SoundCloud"),
]

def test(service, query, source, label):
    with tempfile.TemporaryDirectory(dir=qa) as folder:
        home = Path(folder)
        env = {**os.environ, "MUSICA_HOME": folder, "PATH": "/usr/bin:/bin:/usr/sbin:/sbin"}
        result = subprocess.run([app, "--provider-search", query, "--source", service],
                                env=env, capture_output=True, timeout=90, check=True)
        tracks = json.loads(result.stdout)
        track = next((t for t in tracks if t["source"] == source), None)
        assert track is not None, (label, "NASA voice clip not in results")
        print(label, "search OK", len(tracks), track["title"], flush=True)
        data = home / "data"
        data.mkdir(exist_ok=True)
        state = dict(last_queue=[track], last_index=0, settings=dict(volume=0,preload=False,autoplay_radio=False))
        (data / "library.json").write_text(json.dumps(state))
        start = time.monotonic()
        shot = qa / f"{service}.png"
        proc = subprocess.run([app, "--resume","--volume","0","--screenshot",shot,"--play-seconds","3"],
                              env=env, capture_output=True, text=True, timeout=95)
        print(label, "elapsed", round(time.monotonic()-start,1), flush=True)
        print("\n".join(line for line in proc.stderr.splitlines() if line.startswith("[Musica]")),flush=True)
        assert proc.returncode == 0 and f"direct stream ready: {label}" in proc.stderr
        key, position = json.loads((data / "position.json").read_text())
        assert position >= 3000 and shot.is_file(), (key, position)
        print(label, "OK", position, "ms", flush=True)

if __name__ == "__main__":
    for case in cases:
        test(*case)
