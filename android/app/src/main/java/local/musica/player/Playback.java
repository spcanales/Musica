package local.musica.player;

import android.app.*;
import android.content.*;
import android.media.*;
import android.media.session.*;
import android.os.*;
import android.util.Log;
import androidx.media3.common.C;
import androidx.media3.common.MediaItem;
import androidx.media3.common.PlaybackException;
import androidx.media3.common.Player;
import androidx.media3.common.audio.AudioProcessor;
import androidx.media3.exoplayer.audio.AudioSink;
import androidx.media3.exoplayer.audio.DefaultAudioSink;
import androidx.media3.datasource.DefaultDataSource;
import androidx.media3.datasource.DefaultHttpDataSource;
import androidx.media3.exoplayer.*;
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory;
import org.json.*;
import java.util.*;
import java.util.concurrent.*;

/** All deck and queue changes run on the main looper. Only the service owns audio. */
@androidx.annotation.OptIn(markerClass = androidx.media3.common.util.UnstableApi.class)
public final class Playback extends Service {
    final ArrayList<Track> queue = new ArrayList<>();
    final HashSet<Track> played = new HashSet<>();
    final ArrayDeque<Track> history = new ArrayDeque<>();
    final Handler handler = new Handler(Looper.getMainLooper());
    final ExecutorService network = Executors.newFixedThreadPool(2);
    final ExecutorService analyser = Executors.newSingleThreadExecutor();
    final Sources sources = new Sources();
    final class Connection extends Binder { Playback owner() { return Playback.this; } }
    Tone tone;
    private SharedPreferences prefs;
    private MediaSession session;
    private AudioManager sound;
    private AudioFocusRequest focus;
    private boolean focused, resumeFocus, foreground, destroyed;
    private Deck active, standby;
    private long anchor, savedPosition, fadeLength, lastSave;
    private float duck = 1, ratio;
    private int scanned;
    private Track scanning;
    private volatile int scanGeneration;
    boolean dj, playing, mixing;
    int seconds, fade;
    String error;
    Track current;
    Runnable listener;

    @Override public IBinder onBind(Intent intent) { return new Connection(); }
    @Override public void onCreate() {
        super.onCreate();
        prefs = getSharedPreferences("player", MODE_PRIVATE);
        tone = new Tone(prefs);
        seconds = prefs.getInt("seconds", 60);
        fade = prefs.getInt("fade", 6);
        dj = prefs.getBoolean("dj", false);
        try {
            JSONArray saved = new JSONArray(prefs.getString("queue","[]"));
            for (int i = 0; i < saved.length(); i++) queue.add(Track.from(saved.getJSONObject(i)));
            if (!queue.isEmpty()) {
                current = queue.get(Math.min(queue.size()-1, Math.max(0,prefs.getInt("index",0))));
                savedPosition = prefs.getLong("position",0);
            }
        } catch (JSONException ignored) { queue.clear(); }
        getSystemService(NotificationManager.class).createNotificationChannel(
            new NotificationChannel("audio","Reproducción",NotificationManager.IMPORTANCE_LOW));
        session = new MediaSession(this, "Musica");
        session.setCallback(new MediaSession.Callback() {
            @Override public void onPlay() { if (!playing) toggle(); }
            @Override public void onPause() { pause(); }
            @Override public void onSkipToNext() { next(); }
            @Override public void onSkipToPrevious() { previous(); }
            @Override public void onSeekTo(long pos) { seek(pos); }
            @Override public void onStop() { stop(); }
        });
        sound = getSystemService(AudioManager.class);
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
            .setOnAudioFocusChangeListener(change -> {
                if (change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK) duck = .18f;
                else if (change == AudioManager.AUDIOFOCUS_GAIN) {
                    duck = 1;
                    if (resumeFocus && !playing) toggle();
                } else {
                    boolean wasPlaying = playing;
                    pause();
                    resumeFocus = wasPlaying && change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT;
                    if (!resumeFocus) abandonFocus();
                }
                gains();
            }, handler).build();
        IntentFilter filter = new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY);
        if (Build.VERSION.SDK_INT >= 33) registerReceiver(unplug,filter,RECEIVER_NOT_EXPORTED);
        else registerReceiver(unplug,filter);
    }

    private final BroadcastReceiver unplug = new BroadcastReceiver() {
        @Override public void onReceive(Context c, Intent i) { pause(); abandonFocus(); }
    };
    private void abandonFocus() {
        resumeFocus = false;
        if (focused) sound.abandonAudioFocusRequest(focus);
        focused = false;
        duck = 1;
    }
    private PendingIntent action(String op) {
        return PendingIntent.getService(this,0,new Intent(this,Playback.class).setAction(op),
            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }
    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        String cmd = intent == null ? null : intent.getAction();
        if ("toggle".equals(cmd)) toggle();
        else if ("prev".equals(cmd)) previous();
        else if ("next".equals(cmd)) next();
        else if ("stop".equals(cmd)) stop();
        return START_NOT_STICKY;
    }
    private Notification notification() {
        return new Notification.Builder(this,"audio")
            .setSmallIcon(R.drawable.ic_stat).setContentTitle(current.title)
            .setContentText(current.artist).setOnlyAlertOnce(true).setOngoing(playing)
            .setContentIntent(PendingIntent.getActivity(this,0,new Intent(this,MainActivity.class),PendingIntent.FLAG_IMMUTABLE))
            .setDeleteIntent(action("stop"))
            .addAction(android.R.drawable.ic_media_previous,"Anterior",action("prev"))
            .addAction(playing ? android.R.drawable.ic_media_pause : android.R.drawable.ic_media_play,
                playing ? "Pausa" : "Reproducir",action("toggle"))
            .addAction(android.R.drawable.ic_media_next,"Siguiente",action("next"))
            .setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken()).setShowActionsInCompactView(0,1,2))
            .build();
    }
    // This notification always carries the active MediaSession token. Media sessions
    // are exempt from POST_NOTIFICATIONS on Android 13+.
    @android.annotation.SuppressLint("NotificationPermission")
    private void changed() {
        if (current != null && foreground) {
            session.setMetadata(new MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE,current.title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST,current.artist)
                .putLong(MediaMetadata.METADATA_KEY_DURATION,duration()).build());
            int state = !playing ? PlaybackState.STATE_PAUSED :
                (active != null && active.player.isPlaying() ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_BUFFERING);
            session.setPlaybackState(new PlaybackState.Builder().setActions(PlaybackState.ACTION_PLAY |
                PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE | PlaybackState.ACTION_SKIP_TO_NEXT |
                PlaybackState.ACTION_SKIP_TO_PREVIOUS | PlaybackState.ACTION_SEEK_TO | PlaybackState.ACTION_STOP)
                .setState(state, position(), state == PlaybackState.STATE_PLAYING ? 1f : 0f).build());
            getSystemService(NotificationManager.class).notify(7,notification());
        }
        if (listener != null) listener.run();
    }
    private boolean begin() {
        handler.removeCallbacks(expire);
        resumeFocus = false;
        if (!foreground) {
            startForegroundService(new Intent(this, Playback.class));
            startForeground(7, notification());
            foreground = true;
            session.setActive(true);
        }
        if (!focused) focused = sound.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED;
        if (!focused) {
            error = "Otra app está usando el audio. Pulsa reproducir para reintentar.";
            pause();
            return false;
        }
        playing = true;
        error = null;
        handler.removeCallbacks(tick);
        handler.post(tick);
        return true;
    }
    void saveForUpdate() {
        save();
        tone.save();
    }
    private void save() {
        if (prefs == null) return;
        JSONArray items = new JSONArray();
        try {
            for (Track t : queue) items.put(t.json());
        } catch (JSONException e) { return; }
        prefs.edit().putString("queue",items.toString()).putInt("index",queue.indexOf(current))
            .putLong("position",position()).putInt("seconds",seconds).putInt("fade",fade)
            .putBoolean("dj",dj).apply();
    }
    long position() { return active == null || active.loading ? savedPosition : active.player.getCurrentPosition(); }
    long duration() {
        if (active != null && active.player.getDuration() > 0) return active.player.getDuration();
        return current == null ? 0 : current.duration;
    }
    long buffered() { return active == null ? 0 : active.player.getBufferedPosition(); }
    Track upcoming() { return standby != null ? standby.track : Mix.next(queue,current,played,dj); }
    String state() {
        if (error != null) return error;
        if (mixing) return "Mezclando con " + standby.track.title;
        if (playing && (active == null || !active.player.isPlaying())) return "Cargando audio…";
        if (active == null || !playing) return current == null ? "Añade una canción para empezar" : "En pausa";
        if (dj && scanning != null) return "Analizando BPM…";
        if (standby == null) return dj ? "Modo DJ" : "En reproducción";
        if (standby.ready() && dj) {
            long end = anchor + seconds*1000L;
            if (duration() > 0) end = Math.min(end,duration());
            long left = Math.max(0, (end - fade*1000L - position() + 999)/1000);
            return "Mezcla en " + left + " s  ·  " + standby.track.title;
        }
        return (standby.ready() ? "Siguiente" : "Preparando") + " · " + standby.track.title;
    }
    private final class Deck implements Player.Listener {
        final Track track;
        final ExoPlayer player;
        boolean released, loading;
        int retries;
        Deck(Track track) {
            this.track = track;
            DefaultHttpDataSource.Factory http = new DefaultHttpDataSource.Factory()
                .setUserAgent(Sources.UA).setConnectTimeoutMs(8000).setReadTimeoutMs(12000);
            DefaultDataSource.Factory data = new DefaultDataSource.Factory(Playback.this,http);
            DefaultRenderersFactory renderers = new DefaultRenderersFactory(Playback.this) {
                @Override protected AudioSink buildAudioSink(Context context, boolean floats, boolean playbackParams) {
                    return new DefaultAudioSink.Builder(context)
                        .setAudioProcessors(new AudioProcessor[]{tone.new Processor()}).build();
                }
            };
            player = new ExoPlayer.Builder(Playback.this, renderers)
                .setMediaSourceFactory(new DefaultMediaSourceFactory(data))
                .setLoadControl(new DefaultLoadControl.Builder()
                    .setBufferDurationsMs(15000,30000,550,1250).build())
                .setWakeMode(C.WAKE_MODE_NETWORK).build();
            player.setTrackSelectionParameters(player.getTrackSelectionParameters().buildUpon()
                .setTrackTypeDisabled(C.TRACK_TYPE_VIDEO,true).build());
            player.addListener(this);
        }
        void load(long pos) {
            loading = true;
            if (this == active) savedPosition = pos;
            network.execute(() -> {
                try {
                    Sources.Audio src = sources.resolve(track, retries > 0);
                    handler.post(() -> {
                        if (released) return;
                        MediaItem.Builder item = new MediaItem.Builder().setUri(src.url);
                        if (src.mime != null) item.setMimeType(src.mime);
                        loading = false;
                        player.setMediaItem(item.build(),this == active ? savedPosition : 0L);
                        player.prepare();
                        if (this == active && playing) player.play();
                    });
                } catch (Exception | LinkageError e) {
                    handler.post(() -> failed(pos));
                }
            });
        }
        void failed(long pos) {
            if (released) return;
            if (mixing) cancelFade();
            if (released) return;
            if (retries++ < 2) {
                loading = true;
                if (this == active) savedPosition = pos;
                handler.postDelayed(() -> { if (!released) load(pos); },retries * 600L);
            } else if (this == active) {
                savedPosition = pos;
                release();
                active = null;
                error = "Audio no disponible. Pulsa reproducir para reintentar.";
                pause();
            } else {
                played.add(track);
                discard();
                changed();
            }
        }
        @Override public void onPlayerError(PlaybackException e) {
            if (BuildConfig.DEBUG) Log.w("Musica", "Error de reproducción " + e.errorCode);
            failed(this == active ? position() : 0L);
        }
        boolean ready() {
            if (loading || player.getPlaybackState() != Player.STATE_READY) return false;
            long need = dj ? fade * 1000L + 1000 : 800;
            long buffered = player.getBufferedPosition();
            return buffered >= need || (player.getDuration() > 0 && buffered >= player.getDuration() - 150);
        }
        @Override public void onPlaybackStateChanged(int state) {
            if (released) return;
            if (state == Player.STATE_READY) {
                if (player.getDuration() > 0) track.duration = player.getDuration();
                changed();
            } else if (state == Player.STATE_ENDED) {
                if (this == active && playing && !loading) {
                    if (track.duration - position() > 1100) failed(position());
                    else advance(true);
                } else if (this == standby) cancelFade();
            }
        }
        @Override public void onIsPlayingChanged(boolean value) {
            if (!released && this == active) changed();
        }
        void release() {
            released = true;
            player.removeListener(this);
            player.release();
        }
    }

    void add(List<Track> items, boolean play) {
        Track selected = null;
        for (Track item : items) {
            Track match = null;
            for (Track t : queue) if (item.url.equals(t.url)) { match = t; break; }
            if (match == null) { queue.add(item); match = item; }
            if (selected == null) selected = match;
        }
        if (selected == null) return;
        if (play) select(selected);
        else {
            if (current == null) current = selected;
            save();
            changed();
        }
    }
    void remove(Track item) {
        if (item == current) {
            int pos = queue.indexOf(item);
            stop();
            queue.remove(item);
            current = queue.isEmpty() ? null : queue.get(Math.min(pos,queue.size()-1));
            savedPosition = 0;
            error = null;
        } else {
            if (standby != null && standby.track == item) cancelFade();
            queue.remove(item);
        }
        history.removeIf(t -> t == item);
        played.remove(item);
        save();
        changed();
    }
    void setTempo(Track item, int bpm) {
        item.bpm = bpm;
        item.phase = -1;
        item.scanned = bpm > 0;
        if (scanning == item) cancelScan();
        save();
        changed();
    }
    void configure(boolean enabled, int excerpt, int overlap) {
        cancelFade();
        cancelScan();
        played.clear();
        scanned = 0;
        history.clear();
        seconds = Math.max(10, Math.min(300,excerpt));
        fade = Math.max(1,Math.min(Math.min(12,seconds/2),overlap));
        dj = enabled;
        anchor = position();
        if (current != null) played.add(current);
        save();
        changed();
    }
    private void cancelScan() { scanGeneration++; scanning = null; }
    private void scan() {
        if (scanning != null || scanned >= 5) return;
        for (int i = 0, start = queue.indexOf(current); i < queue.size(); i++) {
            Track t = queue.get((start+i)%queue.size());
            if (t.scanned || t.bpm > 0 || (t != current && played.contains(t))) continue;
            int generation = scanGeneration;
            scanning = t;
            scanned++;
            analyser.execute(() -> {
                float[] bpm = null;
                try {
                    if (generation != scanGeneration) return;
                    bpm = Mix.scan(this,sources.resolve(t,false),() -> generation != scanGeneration);
                } catch (Exception ignored) { /* An unknown tempo falls back to queue order. */ }
                final float[] result = bpm;
                handler.post(() -> {
                    if (generation != scanGeneration) return;
                    scanning = null;
                    t.scanned = true;
                    if (result != null && result[0] > 0) {
                        t.bpm = result[0];
                        t.phase = result[1];
                        if (BuildConfig.DEBUG) Log.i("Musica","BPM " + t.bpm + " index=" + queue.indexOf(t));
                        save();
                    }
                    changed();
                });
            });
            break;
        }
    }
    void select(Track t) {
        played.clear();
        history.clear();
        open(t,0);
    }
    private void open(Track t,long ms) {
        cancelFade();
        cancelScan();
        if (active != null) active.release();
        current = t;
        active = null;
        anchor = savedPosition = ms;
        played.add(t);
        scanned = 0;
        if (!begin()) return;
        active = new Deck(t);
        active.player.setVolume(duck);
        active.load(ms);
        changed();
        save();
    }
    void seek(long ms) {
        cancelFade();
        anchor = savedPosition = Math.max(0,ms);
        if (active != null && !active.loading) active.player.seekTo(savedPosition);
        save();
        changed();
    }
    void toggle() {
        if (current == null) return;
        if (playing) { pause(); abandonFocus(); return; }
        if (active == null) { open(current,savedPosition); return; }
        if (!begin()) return;
        active.player.play();
        if (mixing) standby.player.play();
        changed();
    }
    private void pause() {
        playing = false;
        resumeFocus = false;
        handler.removeCallbacks(tick);
        cancelScan();
        if (active != null) active.player.pause();
        if (mixing) standby.player.pause();
        save();
        changed();
        handler.removeCallbacks(expire);
        handler.postDelayed(expire, 180_000);
    }
    private final Runnable expire = () -> { if (!playing) stop(); };
    private void stop() {
        pause();
        handler.removeCallbacks(expire);
        savedPosition = position();
        cancelFade();
        if (active != null) active.release();
        active = null;
        abandonFocus();
        session.setActive(false);
        if (foreground) {
            foreground = false;
            stopForeground(STOP_FOREGROUND_REMOVE);
            stopSelf();
        }
    }
    void previous() {
        if (current == null) return;
        if (!history.isEmpty()) {
            played.remove(current);
            open(history.removeLast(),0);
        } else {
            int i = queue.indexOf(current);
            if (i > 0) select(queue.get(i-1));
            else seek(0);
        }
    }
    void next() { advance(false); }
    private void advance(boolean ended) {
        Track next = upcoming();
        if (next == null) {
            if (ended) { stop(); savedPosition = 0; save(); changed(); }
            return;
        }
        history.addLast(current);
        if (standby == null) { open(next,0); return; }
        cancelScan();
        Deck old = active;
        active = standby;
        standby = null;
        if (old != null) old.release();
        mixing = false;
        ratio = 0;
        anchor = 0;
        current = next;
        savedPosition = 0;
        played.add(next);
        scanned = 0;
        if (!playing && !begin()) return;
        active.player.setVolume(duck);
        active.player.play();
        save();
        changed();
        if (BuildConfig.DEBUG) Log.i("Musica","Cambio index=" + queue.indexOf(next) + " entrada=" + position());
    }
    private void discard() {
        if (standby != null) standby.release();
        standby = null;
    }
    private void cancelFade() {
        mixing = false;
        ratio = 0;
        discard();
        gains();
    }
    private void gains() {
        if (active != null) active.player.setVolume((float)Math.cos(ratio*Math.PI/2)*duck);
        if (standby != null) standby.player.setVolume((float)Math.sin(ratio*Math.PI/2)*duck);
    }
    private void plan() {
        if (active == null || !active.player.isPlaying()) return;
        if (dj && queue.size()>1) scan();
        long limit = anchor + seconds*1000L;
        long end = duration() > 0 ? Math.min(duration(),limit) : limit;
        long p = position();
        Track next = Mix.next(queue,current,played,dj);
        if (next == null) return;
        if (!dj && (duration() <= 0 || duration()-p > 30000)) return;
        if (!dj && played.contains(next)) return;
        if (standby == null || standby.track != next && end - p > (fade+2)*1000L) {
            discard();
            standby = new Deck(next);
            standby.player.setVolume(0);
            standby.load(0);
            changed();
        }
        if (!dj || !standby.ready()) return;
        Track selected = standby.track;
        long overlap = fade * 1000L;
        if (selected.duration > 0) overlap = Math.min(overlap,selected.duration/2);
        long start = Mix.start(end,overlap,current.bpm,current.phase,selected.bpm,selected.phase);
        if (p < start) return;
        // A late network response extends the excerpt. Never lower the first deck
        // until decoded audio from the next one is actually moving.
        fadeLength = p > start + 350 ? overlap : end-start;
        if (duration() > 0) fadeLength = Math.min(fadeLength,duration()-p);
        fadeLength = Math.max(150,fadeLength);
        mixing = true;
        standby.player.play();
        if (BuildConfig.DEBUG) Log.i("Musica","Mezcla index=" + queue.indexOf(selected) + " ms=" + p +
            " buffer=" + standby.player.getBufferedPosition() + " fade=" + fadeLength);
        changed();
    }
    private final Runnable tick = new Runnable() {
        @Override public void run() {
            if (destroyed || !playing || active == null) return;
            if (mixing) {
                if (standby.player.isPlaying()) {
                    ratio = Math.min(1f,standby.player.getCurrentPosition()/(float)fadeLength);
                    gains();
                    if (ratio >= 1) advance(true);
                } else if (standby.player.getPlaybackState() == Player.STATE_BUFFERING) {
                    active.player.setVolume(duck);
                }
            } else plan();
            long now = SystemClock.elapsedRealtime();
            if (now-lastSave > 5000) {
                lastSave = now;
                prefs.edit().putLong("position",position()).apply();
            }
            handler.postDelayed(this,mixing ? 32 : dj ? 110 : 500);
        }
    };
    @Override public void onDestroy() {
        destroyed = true;
        listener = null;
        stop();
        session.release();
        unregisterReceiver(unplug);
        handler.removeCallbacksAndMessages(null);
        analyser.shutdownNow();
        network.shutdownNow();
        super.onDestroy();
    }
}
