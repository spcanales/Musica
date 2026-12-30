"""Run the packaged app with silent fixtures and a temporary, isolated library."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import wave

root = Path(__file__).resolve().parents[1]
binary = root / "dist/Musica.app/Contents/MacOS/Musica"
qa = root / "target/qa"
qa.mkdir(parents=True, exist_ok=True)


def launch(home, name, *args):
    image = qa / f"{name}.png"
    subprocess.run(
        [binary, "--screenshot", image, "--volume", "0", *args],
        env={**os.environ, "MUSICA_HOME": str(home)},
        check=True, timeout=25,
    )
    assert image.stat().st_size > 1024


with tempfile.TemporaryDirectory(dir=qa) as folder:
    home = Path(folder)
    audio = home / "Audio"
    audio.mkdir()
    sound = audio / "Musica - Diagnóstico.wav"
    with wave.open(str(sound), "wb") as wav:
        wav.setparams((2, 2, 48000, 0, "NONE", ""))
        wav.writeframes(bytes(48000 * 4 * 16))

    launch(home, "import", "--import", audio)
    library = home / "data/library.json"
    state = json.loads(library.read_text())
    track, = state["local_tracks"]
    assert track["duration_ms"] == 16000
    assert state["settings"]["language"] == "es"
    assert state["settings"]["theme"] == "Musica"
    state["last_queue"] = [track]
    state["last_position_ms"] = 1000
    state["local_tracks"].extend(
        dict(track, title=f"Prueba {i:05}", source={"Local": str(audio / f"{i}.wav")})
        for i in range(1, 20000)
    )
    library.write_text(json.dumps(state))
    launch(home, "library", "--import", audio, "--resume", "--play-seconds", "3")
    assert len(json.loads(library.read_text())["local_tracks"]) == 20000
    position = home / "data/position.json"
    key, first = json.loads(position.read_text())
    assert key == "file:" + str(sound.resolve()) and first >= 3000
    launch(home, "resume", "--resume", "--play-seconds", "2")
    assert json.loads(position.read_text())[1] > first + 1000
    print("OK · 20,000 rows, WAV playback, no duplicates, restored position")
