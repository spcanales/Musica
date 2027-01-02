package local.musica.player;

import android.content.*;
import android.media.*;
import android.net.Uri;
import android.os.*;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;
import okhttp3.*;
import org.json.*;

/** The download input is supplied by the user, never by the streaming extractor. */
final class Offline {
    private static final long LIMIT=250L*1024*1024;
    private final File folder;
    private final SharedPreferences prefs;
    private final Handler main=new Handler(Looper.getMainLooper());
    private final Map<String,Call> pending=new HashMap<>();
    private final ExecutorService worker=Executors.newSingleThreadExecutor();
    final Map<String,Integer> progress=new HashMap<>();
    final Map<String,Track> tracks=new LinkedHashMap<>();
    private final Runnable changed;
    String error;

    Offline(Context context,Runnable changed) {
        this.changed=changed;
        folder=new File(context.getFilesDir(),"offline");
        prefs=context.getSharedPreferences("offline",Context.MODE_PRIVATE);
        for(String name:prefs.getAll().keySet()) {
            try {
                Track t=Track.from(new JSONObject(prefs.getString(name,"")));
                if(file(t)!=null) tracks.put(t.url,t);
            } catch(JSONException ignored) {}
        }
    }
    private String id(Track t) {
        return UUID.nameUUIDFromBytes(t.url.getBytes(java.nio.charset.StandardCharsets.UTF_8)).toString();
    }
    File file(Track t) {
        File f=new File(folder,id(t));
        return f.isFile()?f:null;
    }
    static boolean allowed(String url) {
        if(!Sources.accepts(url)) return false;
        HttpUrl u=HttpUrl.parse(url);
        if(u==null || !u.username().isEmpty() || !u.password().isEmpty()) return false;
        for(String domain:new String[]{"youtube.com","youtu.be","soundcloud.com","googlevideo.com","soundcloud.cloud","sndcdn.com"})
            if(u.host().equals(domain)||u.host().endsWith("."+domain))return false;
        return !u.encodedPath().toLowerCase(Locale.ROOT).matches(".*\\.(m3u8?|mpd)$");
    }
    void remove(Track t) {
        File f=file(t);
        if(f!=null && !f.delete()) {error="No se pudo quitar la descarga.";changed.run();return;}
        prefs.edit().remove(id(t)).apply();
        tracks.remove(t.url);
        changed.run();
    }
    void cancel(Track t) {
        Call call=pending.remove(t.url);
        if(call!=null)call.cancel();
        progress.remove(t.url);
        changed.run();
    }
    void start(Track t,String url) {
        if(!allowed(url)) { error="Usa un enlace HTTPS directo de audio autorizado.";changed.run();return; }
        if(pending.containsKey(t.url)||file(t)!=null)return;
        Call call=Sources.HTTP.newBuilder().callTimeout(10,TimeUnit.MINUTES)
            .addNetworkInterceptor(chain->{
                if(!allowed(chain.request().url().toString()))throw new IOException();
                return chain.proceed(chain.request());
            }).build().newCall(new Request.Builder().url(url).build());
        pending.put(t.url,call);
        progress.put(t.url,0);
        changed.run();
        worker.execute(()->{
            try {
                if(call.isCanceled())return;
                folder.mkdirs();
                File temp=File.createTempFile("partial-",".tmp",folder);
                try {
                    copy(t,call,temp);
                    MediaExtractor media=new MediaExtractor();
                    boolean audio=false;
                    try {
                        media.setDataSource(temp.getPath());
                        for(int i=0;i<media.getTrackCount();i++) {
                            MediaFormat fmt=media.getTrackFormat(i);
                            String type=fmt.getString(MediaFormat.KEY_MIME);
                            if(type!=null && type.startsWith("video/")) throw new IOException();
                            if(type!=null && type.startsWith("audio/"))audio=true;
                        }
                        if(!audio||media.getDrmInitData()!=null)throw new IOException();
                    } finally {media.release();}
                    main.post(()->finish(t,call,temp));
                } catch(Exception ex) {temp.delete();throw ex;}
            } catch(Exception ex) { main.post(()->finish(t,call,null)); }
        });
    }
    private void copy(Track track,Call call,File tmp) throws IOException {
        try(Response r=call.execute(); FileOutputStream out=new FileOutputStream(tmp)) {
            if(r.code()!=200||r.body()==null||r.body().contentLength()>LIMIT)throw new IOException();
            InputStream in=r.body().byteStream();
            long size=r.body().contentLength(), total=0;
            byte[] buffer=new byte[65536];
            int last=0;
            for(int n;(n=in.read(buffer))!=-1;) {
                total+=n;
                if(total>LIMIT||call.isCanceled())throw new IOException();
                out.write(buffer,0,n);
                int pct=size>0?(int)(total*100/size):-1;
                if(pct!=last) {
                    last=pct;
                    main.post(()->{
                        if(pending.get(track.url)==call){progress.put(track.url,pct);changed.run();}
                    });
                }
            }
            if(total==0||size>0 && size!=total)throw new IOException();
        }
    }
    private void finish(Track t,Call call,File temp) {
        if(pending.get(t.url)!=call){if(temp!=null)temp.delete();return;}
        pending.remove(t.url);progress.remove(t.url);
        try {
            String json=t.json().toString();
            if(temp==null||!temp.renameTo(new File(folder,id(t))))throw new IOException();
            prefs.edit().putString(id(t),json).apply();
            tracks.put(t.url,t);
        } catch(IOException|JSONException e) {
            if(temp!=null)temp.delete();
            error="No se pudo descargar el audio. Comprueba el enlace y el espacio libre. Máximo 250 MB.";
        }
        changed.run();
    }
    void close() {
        for(Call c:pending.values())c.cancel();
        pending.clear();
        worker.shutdownNow();
    }
}
