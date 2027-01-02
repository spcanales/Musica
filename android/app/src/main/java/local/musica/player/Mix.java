package local.musica.player;

import android.content.Context;
import android.media.*;
import android.net.Uri;
import android.os.SystemClock;
import androidx.media3.exoplayer.hls.playlist.*;
import java.io.*;
import java.nio.*;
import java.util.*;
import java.util.function.BooleanSupplier;

@androidx.annotation.OptIn(markerClass = androidx.media3.common.util.UnstableApi.class)
final class Mix {
    static { System.loadLibrary("musica"); }
    static native float[] analyse(float[] pcm, int count, int sampleRate);
    static native long start(long end, long fade, float bpm, float phase, float nextBpm, float nextPhase);

    static Track next(List<Track> queue, Track current, Set<Track> played, boolean dj) {
        int index = queue.indexOf(current);
        if (index < 0) return null;
        if (!dj) return index + 1 < queue.size() ? queue.get(index + 1) : null;
        Track best = null;
        float distance = Float.MAX_VALUE;
        for (int n = 1; n < queue.size(); n++) {
            Track candidate = queue.get((index + n) % queue.size());
            if (played.contains(candidate)) continue;
            float d = current.bpm > 0 && candidate.bpm > 0 ?
                Math.abs(current.bpm - candidate.bpm) : Float.MAX_VALUE;
            if (best == null || d < distance) { best = candidate; distance = d; }
        }
        return best;
    }

    // A bounded probe is independent from the player. Never consume a whole stream for BPM.
    private static class Probe extends MediaDataSource {
        final byte[] bytes;
        static final int LIMIT = 1024 * 1024;
        Probe(Sources.Audio source, BooleanSupplier cancelled) throws IOException {
            bytes = source.mime == null ? read(source.url, 0, LIMIT) : hls(source.url, cancelled);
        }

        private static byte[] read(String url, long offset, int max) throws IOException {
            if (!Sources.accepts(url) || offset < 0 || max <= 0) throw new IOException();
            okhttp3.Request request = new okhttp3.Request.Builder().url(url)
                .header("User-Agent", Sources.UA).header("Range", "bytes=" + offset + "-" + (offset+max-1)).build();
            try (okhttp3.Response r = Sources.HTTP.newCall(request).execute()) {
                if (!r.isSuccessful() || (offset > 0 && r.code() != 206)) throw new IOException();
                return r.peekBody(max).bytes();
            }
        }

        private static HlsPlaylist manifest(String url) throws IOException {
            return new HlsPlaylistParser().parse(Uri.parse(url), new ByteArrayInputStream(read(url,0,256*1024)));
        }

        private static void append(ByteArrayOutputStream out, String base, HlsMediaPlaylist.Segment part) throws IOException {
            if (part.drmInitData != null || part.fullSegmentEncryptionKeyUri != null) throw new IOException();
            int remaining = LIMIT-out.size();
            int len = part.byteRangeLength < 0 ? remaining : (int)Math.min(part.byteRangeLength,remaining);
            out.write(read(java.net.URI.create(base).resolve(part.url).toString(),part.byteRangeOffset,len));
        }

        private static byte[] hls(String url, BooleanSupplier cancelled) throws IOException {
            HlsPlaylist parsed = manifest(url);
            if (parsed instanceof HlsMultivariantPlaylist master && !master.variants.isEmpty()) {
                url = master.variants.get(0).url.toString();
                parsed = manifest(url);
            }
            if (!(parsed instanceof HlsMediaPlaylist list) || !list.hasEndTag) throw new IOException();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            long timeUs = 0;
            int parts = 0;
            for (HlsMediaPlaylist.Segment part : list.segments) {
                if (cancelled.getAsBoolean() || parts++ >= 6 || timeUs >= 15_000_000 || out.size() >= LIMIT) break;
                if (out.size() == 0 && part.initializationSegment != null) append(out,url,part.initializationSegment);
                append(out,url,part);
                timeUs += part.durationUs;
            }
            return out.toByteArray();
        }
        @Override public int readAt(long pos, byte[] b, int off, int len) {
            if (pos < 0 || pos >= bytes.length) return -1;
            int n = Math.min(len, bytes.length - (int)pos);
            System.arraycopy(bytes,(int)pos,b,off,n);
            return n;
        }
        @Override public long getSize() { return bytes.length; }
        @Override public void close() {}
    }

    static float[] scan(Context context, Sources.Audio audio, BooleanSupplier cancelled) throws Exception {
        if (cancelled.getAsBoolean()) return null;
        MediaExtractor extractor = new MediaExtractor();
        MediaCodec codec = null;
        try {
            if (audio.url.startsWith("content:") || audio.url.startsWith("file:")) extractor.setDataSource(context, Uri.parse(audio.url), null);
            else extractor.setDataSource(new Probe(audio,cancelled));
            int stream = -1;
            for (int i = 0; i < extractor.getTrackCount(); i++) {
                if (extractor.getTrackFormat(i).getString(MediaFormat.KEY_MIME).startsWith("audio/")) {
                    stream = i;
                    break;
                }
            }
            if (stream < 0 || cancelled.getAsBoolean()) return null;
            extractor.selectTrack(stream);
            MediaFormat f = extractor.getTrackFormat(stream);
            codec = MediaCodec.createDecoderByType(f.getString(MediaFormat.KEY_MIME));
            codec.configure(f, null, null, 0);
            codec.start();
            int rate = f.getInteger(MediaFormat.KEY_SAMPLE_RATE);
            if (rate < 8000 || rate > 96000) return null;
            int channels = f.getInteger(MediaFormat.KEY_CHANNEL_COUNT);
            float[] pcm = new float[rate * 15];
            int frames = 0;
            boolean eos = false, floating = false;
            MediaCodec.BufferInfo out = new MediaCodec.BufferInfo();
            long until = SystemClock.elapsedRealtime() + 8500;
            while (frames < pcm.length && !cancelled.getAsBoolean() && SystemClock.elapsedRealtime() < until) {
                int in = eos ? -1 : codec.dequeueInputBuffer(3000);
                if (in >= 0) {
                    int n = extractor.readSampleData(codec.getInputBuffer(in), 0);
                    eos = n < 0;
                    codec.queueInputBuffer(in, 0, Math.max(n,0), eos ? 0 : extractor.getSampleTime(),
                        eos ? MediaCodec.BUFFER_FLAG_END_OF_STREAM : 0);
                    if (!eos) extractor.advance();
                }
                int idx = codec.dequeueOutputBuffer(out, 3000);
                if (idx == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                    MediaFormat fmt = codec.getOutputFormat();
                    rate = fmt.getInteger(MediaFormat.KEY_SAMPLE_RATE);
                    channels = fmt.getInteger(MediaFormat.KEY_CHANNEL_COUNT);
                    floating = fmt.containsKey(MediaFormat.KEY_PCM_ENCODING)
                        && fmt.getInteger(MediaFormat.KEY_PCM_ENCODING) == AudioFormat.ENCODING_PCM_FLOAT;
                } else if (idx >= 0) {
                    ByteBuffer buf = codec.getOutputBuffer(idx).order(ByteOrder.nativeOrder());
                    if (channels < 1 || channels > 16) return null;
                    while (frames < pcm.length && buf.remaining() >= (floating ? 4 : 2) * channels) {
                        float v = 0;
                        for (int ch = 0; ch < channels; ch++) v += floating ? buf.getFloat() : buf.getShort()/32768f;
                        pcm[frames++] = v/channels;
                    }
                    codec.releaseOutputBuffer(idx, false);
                    if ((out.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) break;
                }
            }
            return cancelled.getAsBoolean() ? null : analyse(pcm, frames, rate);
        } finally {
            if (codec != null) codec.release();
            extractor.release();
        }
    }
}
