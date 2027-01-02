"""Return a short-lived URL for public, compatible, unencrypted audio only."""
import re
from urllib.parse import urlsplit

def resolve(video):
    soundcloud = re.fullmatch(r"sc:/[a-zA-Z0-9_-]+/[a-zA-Z0-9_-]+", video)
    if soundcloud:
        page = "https://soundcloud.com" + video[3:]
        formats = "bestaudio[ext=m4a][protocol^=m3u8]/bestaudio[ext=mp3][protocol=https]"
        hosts = (".soundcloud.cloud", ".sndcdn.com")
    elif re.fullmatch(r"[a-zA-Z0-9_-]{11}", video):
        page = "https://music.youtube.com/watch?v=" + video
        formats = "bestaudio[ext=m4a][protocol=https]"
        hosts = (".googlevideo.com",)
    else:
        raise ValueError("Invalid track identifier")
    import yt_dlp
    options = {
        "quiet": True, "no_warnings": True, "cachedir": False,
        "noplaylist": True, "skip_download": True, "socket_timeout": 8,
        "retries": 0, "extractor_retries": 0, "js_runtimes": {},
        "format": formats,
    }
    with yt_dlp.YoutubeDL(options) as client:
        info = client.extract_info(page, download=False)
    url = info["url"]
    dest = urlsplit(url)
    if ((not soundcloud and info.get("id") != video)
            or info.get("availability") not in (None, "public", "unlisted")
            or info.get("is_live") or info.get("is_preview") or info.get("ext") not in ("m4a", "mp3")
            or dest.username or dest.password or dest.port not in (None, 443)
            or info.get("has_drm") or dest.scheme != "https" or not dest.hostname
            or not dest.hostname.endswith(hosts)):
        raise ValueError("Unsupported media")
    return url
