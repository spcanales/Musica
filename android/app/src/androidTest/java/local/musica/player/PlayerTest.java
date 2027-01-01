package local.musica.player;

import android.app.Instrumentation;
import android.content.*;
import android.os.*;
import android.util.Log;
import androidx.media3.common.C;
import androidx.media3.common.audio.AudioProcessor.AudioFormat;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import androidx.test.platform.app.InstrumentationRegistry;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.BooleanSupplier;
import org.junit.*;
import static org.junit.Assert.*;

public class PlayerTest {
    final Instrumentation test = InstrumentationRegistry.getInstrumentation();
    final Context context = test.getTargetContext();
    final CountDownLatch ready = new CountDownLatch(1);
    Playback player;
    MainActivity activity;
    ServiceConnection link = new ServiceConnection() {
        public void onServiceConnected(ComponentName name, IBinder b) {
            player = ((Playback.Connection)b).owner();
            ready.countDown();
        }
        public void onServiceDisconnected(ComponentName name) {}
    };
    @Before public void start() throws Exception {
        Assume.assumeTrue("Solo en un emulador de pruebas", Build.FINGERPRINT.contains("generic")
            || Build.MODEL.contains("sdk_gphone") || Build.HARDWARE.contains("ranchu"));
        activity = (MainActivity)test.startActivitySync(new Intent(context,MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        context.bindService(new Intent(context,Playback.class),link,Context.BIND_AUTO_CREATE);
        assertTrue(ready.await(10,TimeUnit.SECONDS));
        test.runOnMainSync(()->{
            if(player.playing)player.toggle();
            for (Track t : new ArrayList<>(player.queue)) player.remove(t);
        });
    }
    @After public void finish() {
        if (player == null) return;
        test.runOnMainSync(()->{
            if (player.playing) player.toggle();
            player.configure(false,60,6);
            player.tone.set(false, Tone.FLAT);
            player.tone.save();
            activity.finish();
        });
        context.unbindService(link);
    }
    void await(String title, long seconds, BooleanSupplier state) throws Exception {
        long start=SystemClock.elapsedRealtime();
        AtomicBoolean ok=new AtomicBoolean();
        String[] msg={""};
        while(SystemClock.elapsedRealtime()-start<seconds*1000){
            test.runOnMainSync(()->{ok.set(state.getAsBoolean());msg[0]=player.state();});
            if(ok.get()){
                Log.i("MusicaTest",title+" after "+(SystemClock.elapsedRealtime()-start)+"ms");
                return;
            }
            Thread.sleep(85);
        }
        fail(title+" timeout, "+msg[0]);
    }

    @Test public void profilesAndPreferences() {
        assertArrayEquals(new int[]{90,180,400,1000,2500,5500,10000}, Tone.HZ);
        assertEquals(Arrays.asList("Rock","Hip hop","House","Pop","Jazz","Clásica","Acústica","Voz"), Tone.names);
        SharedPreferences prefs = context.getSharedPreferences("eq_test",Context.MODE_PRIVATE);
        Tone tone = new Tone(prefs);
        tone.set(true, Tone.curves.get(2));
        tone.save();
        Tone restored = new Tone(prefs);
        assertTrue(restored.current.enabled);
        assertEquals(2,restored.current.presetIndex());
        restored.set(false,restored.current.db);
        restored.save();
        Tone bypass = new Tone(prefs);
        assertFalse(bypass.current.enabled);
        assertArrayEquals(new int[]{5,3,-2,-2,1,3,5},bypass.current.db);
        bypass.set(false, Tone.FLAT);
        bypass.save();
        assertArrayEquals(Tone.FLAT, new Tone(prefs).current.db);
    }

    @androidx.annotation.OptIn(markerClass = androidx.media3.common.util.UnstableApi.class)
    @Test public void equalizerOnBothDecks() throws Exception {
        Tone tone = player.tone;
        tone.set(false, Tone.FLAT);
        Tone.Processor[] processors = {tone.new Processor(),tone.new Processor()};
        for (Tone.Processor p : processors) {
            p.configure(new AudioFormat(48000,2,C.ENCODING_PCM_16BIT));
            p.flush();
        }
        ByteBuffer pcm = ByteBuffer.allocateDirect(4800*4).order(ByteOrder.nativeOrder());
        for (int i=0; i<4800; i++)
            pcm.putShort((short)(4000*Math.sin(i*2*Math.PI/48))).putShort((short)0);
        pcm.flip();
        for (int gain : new int[]{0,6,-6,0}) {
            tone.set(gain!=0, new int[]{0,0,0,gain==0?6:gain,0,0,0});
            for (Tone.Processor p : processors) {
                p.queueInput(pcm.duplicate());
                ByteBuffer out = p.getOutput().order(ByteOrder.nativeOrder());
                assertEquals(pcm.remaining(),out.remaining());
                long dry=0,wet=0;
                for (int pos=pcm.limit()/2; pos<pcm.limit(); pos+=4) {
                    int a=pcm.getShort(pos), b=out.getShort(pos);
                    dry+=a*a;
                    wet+=b*b;
                    assertEquals(0,out.getShort(pos+2));
                    if (gain==0) assertEquals(a,b);
                }
                assertEquals(gain,10*Math.log10((double)wet/dry),.1);
                out.position(out.limit());
            }
        }
        for (Tone.Processor p : processors) p.reset();
    }

    @Test public void streamDj() throws Exception {
        List<Track> tracks=Sources.search("http://127.0.0.1:18654/mix.m3u",false);
        assertEquals(3,tracks.size());
        test.runOnMainSync(()->{
            player.configure(true,10,2);
            player.tone.set(true,Tone.curves.get(0));
            player.add(tracks,true);
        });
        await("PCM",8,()->player.position()>100);
        await("BPM",9,()->player.queue.stream().filter(t->t.bpm>0).count()>=3);
        await("crossfade",12,()->player.mixing);
        test.runOnMainSync(()->player.tone.set(true,Tone.curves.get(2)));
        await("nearest tempo",7,()->player.current.title.equals("Órbita") && player.position()>=1800);
        test.runOnMainSync(()->{
            assertEquals(2,player.tone.current.presetIndex());
            assertEquals(122,player.current.bpm,.8);
            player.configure(false,10,2);
            player.select(player.queue.get(0));
        });
        await("DJ off",16,()->player.current.title.equals("Ámbar") && player.position()>11000 && !player.mixing);
        test.runOnMainSync(()->{
            assertEquals("Prisma",player.upcoming().title);
            player.seek(19000);
        });
        await("sequential",8,()->player.current.title.equals("Prisma") && player.position()>300);
    }

    @Test public void latePreloadAndCancel() throws Exception {
        Track a=Track.direct("http://127.0.0.1:18654/pulse0.wav");
        Track b=Track.direct("http://127.0.0.1:18654/slow.wav");
        a.bpm=120;
        b.bpm=122;
        test.runOnMainSync(()->{
            player.configure(true,10,2);
            player.add(Arrays.asList(a,b),true);
        });
        await("started",5,()->player.position()>100);
        test.runOnMainSync(()->activity.moveTaskToBack(true));
        await("late: still on A",12,()->player.current==a && !player.mixing && player.position()>10000);
        await("late: mixing",9,()->player.mixing && player.position()>11000);
        test.runOnMainSync(()->player.configure(false,10,2));
        await("late: back to A",6,()->player.current==a && !player.mixing && player.position()>13800);
    }

    @Test public void hls() throws Exception {
        Track t=Track.direct("http://127.0.0.1:18654/test.m3u8");
        float[] detected=Mix.scan(context,player.sources.resolve(t,false),()->false);
        assertNotNull(detected);
        assertEquals(120,detected[0],.9);
        test.runOnMainSync(()->player.add(Collections.singletonList(t),true));
        await("HLS",10,()->player.position()>1800);
    }

    private void voice(String link, boolean sc) throws Exception {
        Track t=Sources.search(link,sc).get(0);
        assertTrue(t.title.toLowerCase(Locale.ROOT).contains("apollo") || t.title.toLowerCase(Locale.ROOT).contains("small step"));
        test.runOnMainSync(()->{
            player.configure(false,60,6);
            player.add(Collections.singletonList(t),true);
        });
        await("voice "+(sc?"SoundCloud":"YouTube"),65,()->player.position()>3000);
    }
    @Test public void nasaYoutube() throws Exception { voice("https://music.youtube.com/watch?v=MRxSKFYdJQQ",false); }
    @Test public void nasaSoundCloud() throws Exception { voice("https://soundcloud.com/nasa/apollo-11-thats-one-small-step-for-a-man",true); }
    @Test public void searchYouTube() throws Exception { assertFalse(Sources.search("NASA Apollo 11",false).isEmpty()); }
    @Test public void searchSoundCloud() throws Exception { assertFalse(Sources.search("NASA Apollo 11",true).isEmpty()); }
}
