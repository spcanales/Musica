package local.musica.player;

import android.content.Context;
import android.content.SharedPreferences;
import android.os.Handler;
import android.os.Looper;
import java.io.File;
import java.io.IOException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;

/** Retained across rotations. Only the foreground activity may open the installer. */
final class Updates {
    private final Context context;
    private final SharedPreferences prefs;
    private final Handler ui=new Handler(Looper.getMainLooper());
    private final ExecutorService work=new ThreadPoolExecutor(0,1,15,TimeUnit.SECONDS,new LinkedBlockingQueue<>());
    Runnable listener;
    UpdateClient.Release release;
    File verified;
    String message;
    int progress;
    boolean checking, downloading, showNotice, openInstaller, showing;

    Updates(Context context) {
        this.context=context.getApplicationContext();
        prefs=context.getSharedPreferences("updates",Context.MODE_PRIVATE);
        work.execute(()->UpdateClient.clean(this.context));
        if (automatic()) check(true);
    }

    boolean automatic() { return prefs.getBoolean("startup",!BuildConfig.DEBUG); }
    void automatic(boolean enabled) {
        prefs.edit().putBoolean("startup",enabled).apply();
        if (!enabled) showNotice=false;
    }
    private void changed() { if (listener!=null) listener.run(); }

    void check(boolean startup) {
        if (checking || downloading) return;
        checking=true;
        showNotice=false;
        message=null;
        changed();
        work.execute(()->{
            try {
                UpdateClient.Release result=new UpdateClient().latest();
                ui.post(()->{
                    checking=false;
                    release=result;
                    verified=null;
                    if (result==null) message="No hay una versión estable más reciente.";
                    showNotice=result!=null && startup && automatic() && !showing;
                    changed();
                });
            } catch(Exception error) { failed(error); }
        });
    }

    void download() {
        if (checking || downloading || release==null) return;
        UpdateClient.Release target=release;
        downloading=true;
        openInstaller=false;
        progress=0;
        message=null;
        changed();
        work.execute(()->{
            try {
                File file=new UpdateClient().download(context,target,p->ui.post(()->{progress=p;changed();}));
                ui.post(()->{
                    verified=file;
                    downloading=false;
                    openInstaller=showing;
                    changed();
                });
            } catch(Exception error) { failed(error); }
        });
    }

    private void failed(Exception error) {
        ui.post(()->{
            message=error instanceof UpdateClient.Invalid ? error.getMessage() :
                error instanceof IOException ? "No se pudo completar la conexión con GitHub. Vuelve a intentarlo." :
                "No se pudo comprobar la actualización de Musica.";
            checking=downloading=openInstaller=false;
            changed();
        });
    }

    void close() {
        listener=null;
        work.shutdownNow();
        ui.removeCallbacksAndMessages(null);
    }
}
