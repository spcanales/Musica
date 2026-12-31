"""Resident public-catalogue resolver. Only JSON goes over the private stdio pipe."""
import concurrent.futures
import json
import pathlib
import sys
import threading
import time

sys.path[:0] = [str(p) for p in sorted(pathlib.Path(__file__).with_name("runtime").glob("*.whl"))]
import yt_dlp

out = sys.stdout
sys.stdout = sys.stderr
mutex = threading.Lock()
sessions = threading.local()
endpoints = {}


class Quiet:
    def debug(self, *_): pass
    def warning(self, *_): pass
    def error(self, *_): pass


def session(fmt):
    if getattr(sessions, "fmt", None) != fmt:
        if hasattr(sessions, "ydl"):
            sessions.ydl.close()
        sessions.ydl = yt_dlp.YoutubeDL({
            "quiet": True, "logger": Quiet(), "noplaylist": True, "format": fmt,
            "extract_flat": "in_playlist", "socket_timeout": 7,
            "retries": 1, "extractor_retries": 1,
            "extractor_args": {"youtube": {"skip": ["hls", "dash"]}},
        })
        sessions.fmt = fmt
    return sessions.ydl


def lookup(request):
    fmt = request["format"]
    if "query" in request:
        data = session(fmt).extract_info("scsearch25:" + request["query"], download=False)
        return {"entries": [
            {k: row.get(k) for k in ("url", "webpage_url", "title", "duration", "uploader",
                                     "thumbnails", "genre", "policy", "availability", "is_preview")}
            for row in data.get("entries", []) if row
        ]}
    page = request["page"]
    if not page.startswith(("https://music.youtube.com/watch?v=", "https://soundcloud.com/",
                            "https://www.soundcloud.com/", "https://api.soundcloud.com/tracks/")):
        raise ValueError("provider")
    key = (page, fmt)
    with mutex:
        now = time.monotonic()
        for k in [k for k, (expiry, _) in endpoints.items() if expiry <= now]:
            del endpoints[k]
        if key in endpoints and not request.get("refresh"):
            return endpoints[key][1]
    data = session(fmt).extract_info(page, download=False)
    # Some playlist rows omit the duration. Supply the selected recording's
    # length so a truncated pipe can be distinguished from a natural ending.
    endpoint = {"url": data["url"], "duration": data.get("duration")}
    with mutex:
        if len(endpoints) >= 24:
            del endpoints[next(iter(endpoints))]
        endpoints[key] = (time.monotonic() + 150, endpoint)
    return endpoint


def respond(request):
    try:
        result = lookup(request)
    except Exception:
        result = None
    with mutex:
        print(json.dumps([request["id"], result], ensure_ascii=True), file=out, flush=True)


with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
    # Import the engines up front, without contacting either service.
    pool.submit(session, "bestaudio[ext=m4a]/bestaudio")
    for line in sys.stdin:
        pool.submit(respond, json.loads(line))
