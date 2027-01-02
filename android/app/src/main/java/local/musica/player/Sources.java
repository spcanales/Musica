package local.musica.player;

import android.net.Uri;
import android.os.SystemClock;
import java.io.*;
import java.net.URI;
import java.util.*;
import java.util.concurrent.*;
import androidx.media3.common.MimeTypes;
import okhttp3.OkHttpClient;
import okhttp3.RequestBody;
import org.schabi.newpipe.extractor.*;
import org.schabi.newpipe.extractor.downloader.*;
import org.schabi.newpipe.extractor.playlist.PlaylistInfo;
import org.schabi.newpipe.extractor.search.SearchExtractor;
import org.schabi.newpipe.extractor.services.soundcloud.linkHandler.SoundcloudSearchQueryHandlerFactory;
import org.schabi.newpipe.extractor.services.youtube.linkHandler.YoutubeSearchQueryHandlerFactory;
import org.schabi.newpipe.extractor.stream.*;

final class Sources {
    static final String UA = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/132.0.0.0 Safari/537.36";
    static final OkHttpClient HTTP = new OkHttpClient.Builder().connectTimeout(7, TimeUnit.SECONDS)
        .readTimeout(12, TimeUnit.SECONDS).callTimeout(22, TimeUnit.SECONDS)
        .followSslRedirects(false).build();

    static {
        NewPipe.init(new Downloader() {
            @Override public Response execute(Request req) throws IOException {
                if (!req.url().startsWith("https://")) throw new IOException("Solo conexiones HTTPS");
                okhttp3.Request.Builder b = new okhttp3.Request.Builder().url(req.url()).header("User-Agent", UA);
                for (Map.Entry<String,List<String>> header : req.headers().entrySet()) {
                    b.removeHeader(header.getKey());
                    for (String v : header.getValue()) b.addHeader(header.getKey(), v);
                }
                byte[] data = req.dataToSend();
                b.method(req.httpMethod(), data == null ? null : RequestBody.create(data, null));
                try (okhttp3.Response r = HTTP.newCall(b.build()).execute()) {
                    return new Response(r.code(), r.message(), r.headers().toMultimap(),
                        r.body() == null ? "" : r.body().string(), r.request().url().toString());
                }
            }
        });
    }

    static class Audio {
        final String url, mime;
        final long created = SystemClock.elapsedRealtime();
        Audio(String url, boolean hls) {
            this.url = url;
            this.mime = hls ? MimeTypes.APPLICATION_M3U8 : null;
        }
    }

    // A DJ analysis and the next deck can request the same track concurrently.
    private final Map<String,FutureTask<Audio>> cache = new LinkedHashMap<>();
    Audio resolve(Track t, boolean refresh) throws Exception {
        FutureTask<Audio> pending;
        synchronized (cache) {
            if (refresh) cache.remove(t.url);
            pending = cache.get(t.url);
            if (pending != null && pending.isDone()) {
                try {
                    if (SystemClock.elapsedRealtime() - pending.get().created > 150_000) pending = null;
                } catch (Exception e) { pending = null; }
            }
            if (pending == null) {
                pending = new FutureTask<>(() -> open(t));
                if (cache.size() >= 16) cache.remove(cache.keySet().iterator().next());
                cache.put(t.url, pending);
            }
        }
        pending.run();
        return pending.get();
    }

    static boolean accepts(String url) {
        return (url.startsWith("https://") && Uri.parse(url).getHost() != null)
            || (BuildConfig.DEBUG && url.startsWith("http://127.0.0.1:") && "127.0.0.1".equals(Uri.parse(url).getHost()));
    }

    private static Audio open(Track track) throws Exception {
        String url = track.url;
        if (url.startsWith("content://")) return new Audio(url, false);
        if (!accepts(url)) throw new IOException("Enlace no compatible");
        String provider = Track.provider(url);
        if (provider.equals("Stream")) return new Audio(url, url.toLowerCase(Locale.ROOT).split("\\?")[0].endsWith(".m3u8"));
        StreamInfo info = StreamInfo.getInfo(provider.equals("SoundCloud") ? ServiceList.SoundCloud : ServiceList.YouTube, url);
        AudioStream chosen = null;
        int best = -1;
        for (AudioStream s : info.getAudioStreams()) {
            DeliveryMethod method = s.getDeliveryMethod();
            if (!s.isUrl() || !s.getContent().startsWith("https://")
                || (method != DeliveryMethod.PROGRESSIVE_HTTP && method != DeliveryMethod.HLS)) continue;
            int score = (method == DeliveryMethod.PROGRESSIVE_HTTP ? 1000 : 0)
                + Math.max(0, Math.min(s.getAverageBitrate(), 192));
            if (score > best) { chosen = s; best = score; }
        }
        if (chosen == null) throw new IOException("Sin audio público compatible");
        return new Audio(chosen.getContent(), chosen.getDeliveryMethod() == DeliveryMethod.HLS);
    }

    private static Track item(StreamInfoItem row) {
        String image = "";
        for (Image i : row.getThumbnails()) {
            image = i.getUrl();
            if (i.getHeight() >= 220) break;
        }
        return new Track(row.getUrl(), row.getName(), row.getUploaderName(), image, row.getDuration() * 1000);
    }

    // Only page URLs, never a resolved URL, are exposed to the saved queue.
    static List<Track> related(Track seed,boolean sc) throws Exception {
        StreamExtractor stream=(sc?ServiceList.SoundCloud:ServiceList.YouTube).getStreamExtractor(seed.url);
        stream.fetchPage();
        List<Track> tracks=new ArrayList<>();
        InfoItemsCollector<?,?> related=stream.getRelatedItems();
        if(related!=null)for(InfoItem row:related.getItems()){
            if(row instanceof StreamInfoItem)tracks.add(item((StreamInfoItem)row));
        }
        return tracks;
    }

    static List<String> phrases(String q,boolean sc) throws Exception {
        return (sc?ServiceList.SoundCloud:ServiceList.YouTube).getSuggestionExtractor().suggestionList(q);
    }

    static List<Track> search(String term, boolean sc) throws Exception {
        List<Track> result = new ArrayList<>();
        if (accepts(term)) {
            Uri uri = Uri.parse(term);
            String path = uri.getPath() == null ? "" : uri.getPath();
            String provider = Track.provider(term);
            if ((provider.equals("SoundCloud") && path.contains("/sets/"))
                || (provider.equals("YouTube Music") && path.equals("/playlist"))) {
                PlaylistInfo list = PlaylistInfo.getInfo(term);
                for (StreamInfoItem row : list.getRelatedItems()) result.add(item(row));
            } else if (path.toLowerCase(Locale.ROOT).endsWith(".m3u")) {
                try (okhttp3.Response r = HTTP.newCall(new okhttp3.Request.Builder().url(term).build()).execute()) {
                    if (!r.isSuccessful() || r.body() == null) throw new IOException();
                    String[] lines = r.peekBody(262144).string().split("\\r?\\n");
                    String label = null;
                    for (String line : lines) {
                        line = line.trim();
                        if (line.startsWith("#EXTINF:") && line.contains(",")) label = line.substring(line.indexOf(',') + 1);
                        if (line.isEmpty() || line.startsWith("#")) continue;
                        String full = URI.create(term).resolve(line).toString();
                        if (accepts(full)) {
                            Track t = Track.direct(full);
                            if (label != null && !label.isEmpty()) t.title = label;
                            result.add(t);
                            if (result.size() >= 100) break;
                        }
                        label = null;
                    }
                }
            } else if (provider.equals("Stream")) {
                result.add(Track.direct(term));
            } else {
                StreamExtractor ex = (provider.equals("SoundCloud") ? ServiceList.SoundCloud : ServiceList.YouTube)
                    .getStreamExtractor(term);
                ex.fetchPage();
                List<Image> covers = ex.getThumbnails();
                result.add(new Track(ex.getUrl(), ex.getName(), ex.getUploaderName(),
                    covers.isEmpty() ? "" : covers.get(covers.size()-1).getUrl(), ex.getLength() * 1000));
            }
            return result;
        }
        if (term.contains("://")) throw new IOException("Usa HTTPS");
        StreamingService service = sc ? ServiceList.SoundCloud : ServiceList.YouTube;
        String filter = sc ? SoundcloudSearchQueryHandlerFactory.TRACKS : YoutubeSearchQueryHandlerFactory.MUSIC_SONGS;
        SearchExtractor search = service.getSearchExtractor(term, Collections.singletonList(filter), "");
        search.fetchPage();
        for (InfoItem row : search.getInitialPage().getItems()) {
            if (row instanceof StreamInfoItem) result.add(item((StreamInfoItem)row));
        }
        return result;
    }
}
