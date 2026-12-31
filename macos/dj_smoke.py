"""Exercise DJ playback with isolated metronome clicks, never the user's library."""
from pathlib import Path
import argparse
import json
import os
import struct
import subprocess
import tempfile
import wave

root = Path(__file__).resolve().parents[1]
binary = root / 'dist/Musica.app/Contents/MacOS/Musica'
qa = root / 'target/qa'
qa.mkdir(parents=True, exist_ok=True)

def clicks(folder, bpm):
    rate = 22050
    path = folder / f"{bpm}.wav"
    data = bytearray(24 * rate * 2)
    for beat in range(80):
        first = round(rate * (beat * 60 / bpm + 0.175))
        if first + 400 >= len(data) // 2:
            break
        for n in range(400):
            struct.pack_into('<h', data, (first+n)*2, (400-n)*40 * (1 if n % 80 < 40 else -1))
    with wave.open(str(path), 'wb') as wav:
        wav.setparams((1, 2, rate, 0, 'NONE', ''))
        wav.writeframes(data)
    return dict(source=dict(Local=str(path)), title=f'Pulso {bpm}', artist='Musica', album='Tempo', duration_ms=24000)

def check(disable=False, streaming=False):
    with tempfile.TemporaryDirectory(dir=qa) as folder:
        home = Path(folder)
        data = home / 'data'
        data.mkdir()
        if streaming:
            from stream_smoke import cases
            tracks = [dict(source=case[2], title=case[1], artist='NASA', duration_ms=duration)
                      for case, duration in zip(cases, (30000, 13029))]
            image = qa / 'dj-stream.png'
        else:
            tracks = [clicks(home, b) for b in (120, 90, 122, 140)]
            image = qa / ('dj-off.png' if disable else 'dj.png')

        settings = dict(volume=0, language="es", autoplay_radio=False, preload=False,
                        prefer_video=False, dj_seconds=12 if streaming else 10, dj_fade=3)
        state = dict(last_queue=tracks, last_index=0, local_tracks=[] if streaming else tracks,
                     settings=settings)
        (data / 'library.json').write_text(json.dumps(state))
        command = [binary, '--screenshot', image, '--resume', '--test-dj',
                   '--volume', '0', '--page', 'queue', '--play-seconds', '11' if disable else '1']
        if disable:
            command.append('--test-dj-off')
        result = subprocess.run(command, env={**os.environ, 'MUSICA_HOME': folder},
                                capture_output=True, text=True, timeout=65 if streaming else 32)
        print('\n'.join(line[:160] for line in result.stderr.splitlines()
                        if line.startswith(('[Musica]', '[senthym] crossfade'))), flush=True)
        target = 1 if streaming else 2
        assert result.returncode == 0 and f'DJ fade 0 -> {target}' in result.stderr
        final = json.loads((data / 'library.json').read_text())
        assert final['last_index'] == (0 if disable else target)
        assert [t['source'] for t in final['last_queue']] == [t['source'] for t in tracks]
        key, position = json.loads((data / 'position.json').read_text())
        if disable:
            assert 'DJ disabled at' in result.stderr
            assert key.endswith('120.wav') and position >= 11000, (key, position)
        elif streaming:
            assert key == 'url:' + tracks[1]['source']['Url'] and position > 1500
        else:
            assert key.endswith('122.wav') and 1800 <= position < 5000, (key, position)
        print("DJ OK", final['last_index'], position, flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--stream', action='store_true', help="Test with NASA speech on YouTube and SoundCloud")
    if parser.parse_args().stream:
        check(streaming=True)
    else:
        check()
        check(disable=True)
