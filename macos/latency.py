"""Time a muted Play through the first CoreAudio callback, with isolated NASA voice fixtures."""
from stream_smoke import app, cases, qa
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

def run(service, query, source, label):
    with tempfile.TemporaryDirectory(dir=qa) as folder:
        env = {**os.environ, "MUSICA_HOME":folder, "PATH":"/usr/bin:/bin:/usr/sbin:/sbin"}
        result = subprocess.run([app, "--provider-search", query, "--source", service],
                                env=env, capture_output=True, timeout=90, check=True)
        track = next(t for t in json.loads(result.stdout) if t["source"] == source)
        print(label, "search OK",track["title"], flush=True)
        for mode in sys.argv[1:] or ["cold", "prepared", "joined"]:
            with tempfile.TemporaryDirectory(dir=folder) as home:
                env["MUSICA_HOME"] = home
                data = Path(home) / "data"
                data.mkdir()
                offset = 1000 if mode == "resume" else 0
                state = dict(last_position_ms=offset, last_queue=[track], last_index=0, settings=dict(volume=0,preload=False,
                    autoplay_radio=False,fast_start=True,prefer_video=False))
                (data / "library.json").write_text(json.dumps(state))
                shot = qa / f"{service}-{mode}.png"
                proc = subprocess.run([app,"--bench-stream",mode,"--volume","0","--screenshot",shot,
                    "--play-seconds",str(1 + offset // 1000)], env=env, capture_output=True, text=True, timeout=80)
                print(label, mode, proc.returncode, flush=True)
                print("\n".join(s for s in proc.stderr.splitlines() if s.startswith("[Musica]")),flush=True)
                assert proc.returncode == 0 and f"direct stream ready: {label}" in proc.stderr
                assert "device=No sound device" not in proc.stderr
                expected = {"startup":"cold", "resume":"prepared"}.get(mode, mode)
                assert re.search(r"first_pcm mode="+expected+r" ms=[1-9]",proc.stderr)
                _, pos = json.loads((data / "position.json").read_text())
                assert pos >= offset + 1000 and shot.is_file(), pos

if __name__ == "__main__":
    if "--installed" in sys.argv:
        sys.argv.remove("--installed")
        app = Path.home() / "Applications/Musica.app/Contents/MacOS/Musica"
    for case in cases:
        run(*case)
