package local.musica.player;

import android.net.Uri;
import org.json.JSONException;
import org.json.JSONObject;

final class Track {
    final String url;
    String title, artist, cover;
    long duration;
    float bpm, phase = -1;
    boolean scanned;

    Track(String url, String title, String artist, String cover, long duration) {
        this.url = url;
        this.title = title;
        this.artist = artist;
        this.cover = cover;
        this.duration = Math.max(duration, 0);
    }

    static String provider(String url) {
        String host = Uri.parse(url).getHost();
        if (host == null) return "Archivo";
        host = host.toLowerCase(java.util.Locale.ROOT);
        if (host.equals("youtube.com") || host.endsWith(".youtube.com") || host.equals("youtu.be")) return "YouTube Music";
        if (host.equals("soundcloud.com") || host.endsWith(".soundcloud.com")) return "SoundCloud";
        return "Stream";
    }

    static Track direct(String url) {
        String name = Uri.parse(url).getLastPathSegment();
        return new Track(url, name == null ? "Audio" : name, provider(url), "", 0);
    }

    String tempo() {
        return bpm > 0 ? Math.round(bpm) + " BPM" : "";
    }

    JSONObject json() throws JSONException {
        // Never persist a provider's transient playback address.
        return new JSONObject().put("url", url).put("name", title).put("artist", artist)
            .put("cover", cover).put("length", duration).put("bpm", bpm).put("phase", phase);
    }

    static Track from(JSONObject o) throws JSONException {
        Track t = new Track(o.getString("url"), o.getString("name"), o.getString("artist"),
            o.optString("cover"), o.optLong("length"));
        t.bpm = (float)o.optDouble("bpm", 0);
        t.phase = (float)o.optDouble("phase", -1);
        return t;
    }
}
