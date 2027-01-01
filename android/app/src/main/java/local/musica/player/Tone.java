package local.musica.player;

import android.content.SharedPreferences;
import androidx.media3.common.C;
import androidx.media3.common.audio.AudioProcessor.AudioFormat;
import androidx.media3.common.audio.BaseAudioProcessor;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** The service publishes immutable curves. Each deck owns its PCM filter history. */
@androidx.annotation.OptIn(markerClass = androidx.media3.common.util.UnstableApi.class)
final class Tone {
    private static native String preset(int index, int[] values);
    private static native int size();
    private static native boolean configureFilter(ByteBuffer state, int rate, int[] gains, boolean fresh);
    private static native boolean render(ByteBuffer state, ByteBuffer pcm, int bytes, int channels);

    static final int[] HZ = new int[7];
    static final int[] FLAT = new int[HZ.length];
    static final List<String> names = new ArrayList<>();
    static final List<int[]> curves = new ArrayList<>();
    static {
        System.loadLibrary("musica");
        preset(-1, HZ);
        for (int i = 0; ; i++) {
            int[] values = new int[HZ.length];
            String name = preset(i, values);
            if (name == null) break;
            names.add(name);
            curves.add(values);
        }
    }

    static final class Setting {
        final boolean enabled;
        final int[] db;
        Setting(boolean enabled, int[] gains) {
            this.enabled = enabled;
            db = Arrays.copyOf(gains, HZ.length);
            for (int i=0; i<db.length; i++) db[i] = Math.min(12, Math.max(-12, db[i]));
        }
        int presetIndex() {
            for (int i=0; i<curves.size(); i++) if (Arrays.equals(db, curves.get(i))) return i;
            return -1;
        }
    }

    volatile Setting current;
    private final SharedPreferences prefs;

    Tone(SharedPreferences prefs) {
        this.prefs = prefs;
        int[] gains = new int[HZ.length];
        for (int i=0; i<gains.length; i++) gains[i] = prefs.getInt("eq_" + HZ[i], 0);
        current = new Setting(prefs.getBoolean("eq_enabled", false), gains);
    }

    void set(boolean enabled, int[] db) {
        current = new Setting(enabled, db);
    }
    void save() {
        Setting saved = current;
        SharedPreferences.Editor editor = prefs.edit().putBoolean("eq_enabled", saved.enabled);
        for (int i=0; i<HZ.length; i++) editor.putInt("eq_" + HZ[i], saved.db[i]);
        editor.apply();
    }

    final class Processor extends BaseAudioProcessor {
        private final ByteBuffer state = ByteBuffer.allocateDirect(size());
        private Setting applied;
        private boolean filtering;
        @Override protected AudioFormat onConfigure(AudioFormat format) {
            return format.encoding == C.ENCODING_PCM_16BIT && (format.channelCount == 1 || format.channelCount == 2)
                ? format : AudioFormat.NOT_SET;
        }
        @Override protected void onFlush() {
            applied = null;
            filtering = false;
        }
        @Override public void queueInput(ByteBuffer input) {
            int count = input.remaining();
            if (count == 0) return;
            ByteBuffer output = replaceOutputBuffer(count);
            output.put(input).flip();
            Setting next = current;
            if (applied != next) {
                int[] gains = next.enabled ? next.db : FLAT;
                boolean fresh = applied == null;
                filtering = configureFilter(state, inputAudioFormat.sampleRate, gains, fresh)
                    && (filtering || !Arrays.equals(gains, FLAT));
                applied = next;
            }
            if (filtering) filtering = render(state, output, count, inputAudioFormat.channelCount);
        }
    }
}
