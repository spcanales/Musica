"""Serve finite, non-musical PCM test pulses to an emulator via adb reverse."""
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import os, struct, subprocess, tempfile, time, wave

class TestHandler(SimpleHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/slow.wav" and self.headers.get("Range") != "bytes=0-1048575":
            time.sleep(10.5)
        super().do_GET()


with tempfile.TemporaryDirectory() as folder:
    os.chdir(folder)
    playlist = ["#EXTM3U"]
    for i, (name, tempo) in enumerate([('Ámbar',120), ('Prisma',80), ('Órbita',122)]):
        file = f"pulse{i}.wav"
        rate = 22050
        data = bytearray(rate*21*2)
        for n in range(tempo):
            offset = round(rate*(.25+n*60/tempo))
            if offset >= rate*21: break
            struct.pack_into("<h",data,offset*2,2048)
        with wave.open(file,'wb') as audio:
            audio.setparams((1,2,rate,0,'NONE',''))
            audio.writeframes(data)
        playlist.extend([f"#EXTINF:21,{name}", file])
    Path('mix.m3u').write_text('\n'.join(playlist)+'\n')
    os.link("pulse2.wav", "slow.wav")
    subprocess.run(["ffmpeg","-v","error","-i","pulse0.wav","-c:a","aac","-b:a","96k",
                    "-f","hls","-hls_time","4","-hls_playlist_type","vod","test.m3u8"],check=True)
    ThreadingHTTPServer(("127.0.0.1", int(os.getenv("PORT","18654"))),TestHandler).serve_forever()
