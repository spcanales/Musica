package local.musica.player;

import android.app.*;
import android.content.*;
import android.database.Cursor;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.net.Uri;
import android.os.*;
import android.provider.OpenableColumns;
import android.text.*;
import android.view.*;
import android.view.inputmethod.*;
import android.widget.*;
import java.util.*;
import java.util.concurrent.*;
import static local.musica.player.Art.*;

public final class MainActivity extends Activity {
    private static final int F=-1, W=-2;
    private final Handler ui = new Handler(Looper.getMainLooper());
    private final ExecutorService requests = Executors.newFixedThreadPool(2);
    private final List<Track> found = new ArrayList<>();
    private Playback player;
    private LinearLayout root, tabs, empty, bottom, djButton;
    private TextView heading, resultsAction, message, hint, title, artist, elapsed, total, status, djText;
    private final TextView[] tab = new TextView[3];
    private ImageView sleeve;
    private EditText query;
    private SeekBar seek;
    private Icon play, djIcon, eqIcon;
    private ListView list;
    private final Rows rows = new Rows();
    private boolean dragging, searching, visible, didSearch, bound, compact;
    private int page=2, provider, requestId;
    private String shared;
    private final ServiceConnection connection = new ServiceConnection() {
        public void onServiceConnected(ComponentName name,IBinder token) {
            player = ((Playback.Connection)token).owner();
            player.listener=MainActivity.this::refresh;
            refresh();
            onShare();
        }
        public void onServiceDisconnected(ComponentName name) { player=null; }
    };

    private int dp(int size) { return Math.round(getResources().getDisplayMetrics().density*size); }
    private void pad(View v,int x,int y) { v.setPadding(dp(x),dp(y),dp(x),dp(y)); }
    private LinearLayout column() {
        LinearLayout v=new LinearLayout(this);
        v.setOrientation(LinearLayout.VERTICAL);
        return v;
    }
    private LinearLayout row() {
        LinearLayout v=new LinearLayout(this);
        v.setGravity(Gravity.CENTER_VERTICAL);
        return v;
    }
    private <T extends View> T add(LinearLayout parent,T child,int width,int height,float weight) {
        parent.addView(child,new LinearLayout.LayoutParams(width<0?width:dp(width),height<0?height:dp(height),weight));
        return child;
    }
    private <T extends View> T add(LinearLayout p,T v,int width,int height) { return add(p,v,width,height,0); }
    private void gap(LinearLayout p,int size) { add(p,new View(this),size,size); }
    private GradientDrawable pill(int c,int radius) {
        GradientDrawable bg=new GradientDrawable();bg.setCornerRadius(dp(radius));bg.setColor(c);return bg;
    }
    private void touch(View v, int color, int radius) {
        v.setBackground(new RippleDrawable(android.content.res.ColorStateList.valueOf(0x35ffd5bf),pill(color,radius),null));
    }
    private TextView text(String s,int size,int color,boolean strong) {
        TextView t=new TextView(this);
        t.setText(s);t.setTextColor(color);t.setTextSize(size);t.setGravity(Gravity.CENTER_VERTICAL);
        t.setTypeface(Typeface.create(strong?"sans-serif-medium":"sans-serif",Typeface.NORMAL));
        t.setSingleLine(true);t.setEllipsize(TextUtils.TruncateAt.END);return t;
    }
    private TextView button(String label,int bg,int fg) {
        TextView t=text(label,14,fg,true);
        pad(t,16,0);t.setGravity(Gravity.CENTER);touch(t,bg,30);return t;
    }
    private Icon icon(String name,String description,int color,View.OnClickListener onClick) {
        Icon v=new Icon(this,name,color);v.setContentDescription(description);
        touch(v,0,36);v.setOnClickListener(onClick);return v;
    }
    private ImageView image() {
        ImageView v=new ImageView(this);v.setScaleType(ImageView.ScaleType.CENTER_CROP);
        v.setBackground(pill(surface,11));v.setClipToOutline(true);return v;
    }
    private void toast(String s) { Toast.makeText(this,s,Toast.LENGTH_SHORT).show(); }
    private void hideKeys() {
        query.clearFocus();
        getSystemService(InputMethodManager.class).hideSoftInputFromWindow(query.getWindowToken(),0);
    }
    private void focusSearch() {
        query.requestFocus();
        getSystemService(InputMethodManager.class).showSoftInput(query,InputMethodManager.SHOW_IMPLICIT);
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        updates=(Updates)getLastNonConfigurationInstance();
        if (updates==null) updates=new Updates(this);
        updates.listener=this::updateChanged;
        root=column();
        root.setBackground(new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
            new int[]{0xff28162e,0xff160e1b,0xff100b15,0xff100b15}));
        if (Build.VERSION.SDK_INT>=30) {
            getWindow().setDecorFitsSystemWindows(false);
            root.setOnApplyWindowInsetsListener((v,w) -> {
                Insets inset=w.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.ime()|WindowInsets.Type.displayCutout());
                v.setPadding(inset.left,inset.top,inset.right,inset.bottom);
                compact = w.isVisible(WindowInsets.Type.ime());
                if (bottom!=null) bottom.setVisibility(!compact && player!=null && player.current!=null ? View.VISIBLE : View.GONE);
                return w;
            });
        }
        LinearLayout header=add(root,row(),F,68);pad(header,18,0);
        LinearLayout about=add(header,row(),0,F,1);
        about.setContentDescription("Acerca de Musica, by sp001. Actualizaciones y créditos");
        about.setOnClickListener(v->about());
        ImageView app=add(about,new ImageView(this),38,38);
        app.setImageResource(R.drawable.musica);gap(about,10);
        LinearLayout identity=add(about,column(),0,W,1);
        TextView brand=add(identity,text("Musica",24,white,true),F,W);
        brand.setTypeface(Typeface.DEFAULT_BOLD);brand.setLetterSpacing(-.04f);
        brand.setAutoSizeTextTypeUniformWithConfiguration(15,24,1,android.util.TypedValue.COMPLEX_UNIT_SP);
        add(identity,text("by sp001",12,muted,false),F,W);
        add(header,icon("files","Añadir archivos de audio",white,v->files()),42,42);gap(header,4);
        eqIcon=add(header,icon("eq","Ecualizador",white,v->eqDialog()),42,42);gap(header,8);
        djButton=add(header,row(),W,40);pad(djButton,10,0);touch(djButton,0xff3e2a49,24);
        djButton.setContentDescription("Modo DJ");
        djIcon=add(djButton,new Icon(this,"dj",coral),32,32);
        djText=add(djButton,text("DJ",15,white,true),W,F);gap(djButton,4);
        djButton.setOnClickListener(v->djDialog());
        LinearLayout controls=add(root,column(),F,W);pad(controls,18,0);
        LinearLayout field=add(controls,row(),F,52);
        field.setBackground(pill(0xff37273f,18));pad(field,8,0);
        add(field,icon("search","Buscar música",muted,v->focusSearch()),36,36);
        query=add(field,new EditText(this),0,F,1);
        query.setSingleLine(true);query.setImeOptions(EditorInfo.IME_ACTION_SEARCH);
        query.setHint("Artista, canción o enlace");query.setTextSize(15);query.setHintTextColor(muted);
        query.setTextColor(white);query.setBackground(null);pad(query,5,0);
        query.setOnEditorActionListener((v,id,event)->{search();return true;});
        Icon go=add(field,icon("go","Buscar o abrir enlace",ink,v->search()),36,36);touch(go,coral,22);
        gap(controls,12);
        tabs=add(controls,row(),F,42);tabs.setBackground(pill(0x80110b16,23));pad(tabs,3,3);
        for(int i=0;i<3;i++){
            int pos=i;
            tab[i]=add(tabs,text(new String[]{"YouTube Music","SoundCloud","Cola"}[i],13,white,true),0,F,
                new float[]{1.23f,1.12f,.84f}[i]);
            tab[i].setGravity(Gravity.CENTER);
            tab[i].setOnClickListener(v->{
                if(pos==2) {page=2;hideKeys();refresh();}
                else {
                    if (provider!=pos) {requestId++;found.clear();searching=false;didSearch=false;}
                    page=provider=pos;
                    if(query.getText().toString().trim().isEmpty()) {refresh();focusSearch();}
                    else search();
                }
            });
        }
        LinearLayout sub=add(controls,row(),F,52);
        heading=add(sub,text("Tu cola",18,white,true),0,F,1);
        resultsAction=add(sub,text("",14,coral,true),W,F);
        resultsAction.setOnClickListener(v -> {
            if(player==null) return;
            if(page!=2 && !found.isEmpty()){
                player.add(found,false);page=2;refresh();
            } else if (page==2) files();
        });
        FrameLayout space=add(root,new FrameLayout(this),F,0,1);
        list=new ListView(this);
        list.setDivider(null);list.setAdapter(rows);list.setVerticalScrollBarEnabled(false);
        list.setOnItemClickListener((p,v,i,id)->{
            if (player!=null) {
                Track item=rows.getItem(i);
                if (item==player.current) player.toggle();
                else player.add(Collections.singletonList(item),true);
                hideKeys();
                refresh();
            }
        });
        list.setOnItemLongClickListener((p,v,i,id)->{options(rows.getItem(i));return true;});
        space.addView(list);
        empty=column();empty.setGravity(Gravity.CENTER);pad(empty,22,0);
        space.addView(empty);
        add(empty,new Vinyl(this),F,0,1);
        message=add(empty,text("",23,white,true),F,W);
        message.setGravity(Gravity.CENTER);message.setLetterSpacing(-.025f);
        hint=add(empty,text("",15,muted,false),F,W);
        hint.setSingleLine(false);hint.setMaxLines(3);hint.setGravity(Gravity.CENTER);pad(hint,6,9);
        gap(empty,16);
        TextView start=add(empty,button("Buscar canciones",coral,ink),W,46);
        start.setOnClickListener(v->focusSearch());gap(empty,32);
        bottom=add(root,column(),F,W);bottom.setBackground(pill(0xff271a30,26));pad(bottom,18,12);
        LinearLayout track=add(bottom,row(),F,58);
        sleeve=add(track,image(),52,52);gap(track,12);
        LinearLayout details=add(track,column(),0,W,1);
        title=add(details,text("",17,white,true),F,25);
        artist=add(details,text("",13,muted,false),F,22);
        add(track,icon("queue","Mostrar cola",white,v->{page=2;hideKeys();refresh();}),40,40);
        status=add(bottom,text("",12,coral,true),F,26);
        seek=add(bottom,new SeekBar(this),F,25);
        seek.setPadding(dp(8),0,dp(8),0);seek.setMax(10000);
        seek.setContentDescription("Posición");
        seek.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            public void onStartTrackingTouch(SeekBar v) {dragging=true;}
            public void onStopTrackingTouch(SeekBar v) {
                dragging=false;
                if(player!=null && player.duration()>0) player.seek(player.duration()*v.getProgress()/10000);
            }
            public void onProgressChanged(SeekBar v,int p,boolean user) {
                if(user && player!=null) elapsed.setText(time(player.duration()*p/10000));
            }
        });
        LinearLayout actions=add(bottom,row(),F,58);
        elapsed=add(actions,text("0:00",12,muted,false),0,F,1);
        add(actions,icon("prev","Anterior",white,v->player.previous()),48,48);gap(actions,12);
        play=add(actions,icon("play","Reproducir",ink,v->player.toggle()),56,56);touch(play,coral,30);
        gap(actions,12);add(actions,icon("next","Siguiente",white,v->player.next()),48,48);
        total=add(actions,text("0:00",12,muted,false),0,F,1);total.setGravity(Gravity.END|Gravity.CENTER_VERTICAL);
        bottom.setVisibility(View.GONE);
        setContentView(root);
        shared=sharedText(getIntent());
        bound=bindService(new Intent(this,Playback.class),connection,BIND_AUTO_CREATE);
    }
    @Override protected void onNewIntent(Intent i) {super.onNewIntent(i);shared=sharedText(i);onShare();}
    private String sharedText(Intent i) {return Intent.ACTION_SEND.equals(i.getAction()) ? i.getStringExtra(Intent.EXTRA_TEXT) : null;}
    private void onShare() {
        if(shared==null || player==null) return;
        for(String part:shared.split("\\s+")) if(Sources.accepts(part)) {
            query.setText(part);search();break;
        }
        shared=null;
    }
    @Override protected void onStart() {super.onStart();visible=true;refresh();ui.post(clock);}
    @Override protected void onStop() {visible=false;ui.removeCallbacks(clock);super.onStop();}
    @Override protected void onDestroy() {
        updates.listener=null;
        if (aboutDialog!=null) {
            aboutDialog.dialog.setOnDismissListener(null);
            aboutDialog.dialog.dismiss();
        }
        if (!isChangingConfigurations()) updates.close();
        if(player!=null) player.listener=null;
        if(bound) unbindService(connection);
        requests.shutdownNow();requestId++;ui.removeCallbacksAndMessages(null);
        super.onDestroy();
    }
    private void search() {
        String q=query.getText().toString().trim();
        if(q.isEmpty()) {focusSearch();return;}
        hideKeys();
        if(q.contains("soundcloud.com/"))provider=1;
        if(q.contains("youtube.com/")||q.contains("youtu.be/"))provider=0;
        int id=++requestId;
        boolean sc=provider==1;
        page=provider;
        found.clear();searching=true;didSearch=true;refresh();
        requests.execute(()->{
            try {
                List<Track> result=Sources.search(q,sc);
                ui.post(()->{
                    if(id!=requestId) return;
                    searching=false;found.addAll(result);refresh();
                });
            }catch(Exception | LinkageError e){
                if(BuildConfig.DEBUG) android.util.Log.w("Musica","Búsqueda: "+e.getClass().getSimpleName());
                ui.post(()->{
                    if(id!=requestId) return;
                    searching=false;refresh();
                    message.setText("No se pudo conectar");
                    hint.setText("Comprueba la conexión o prueba un enlace HTTPS de audio.");
                });
            }
        });
    }

    private void refresh() {
        if (player==null || !visible) return;
        boolean own=page==2;
        tab[2].setText("Cola" + (player.queue.isEmpty() ? "" : " · "+player.queue.size()));
        for(int i=0;i<3;i++) {
            touch(tab[i],i==page ? 0xff513453 : 0,22);
            tab[i].setTextColor(i==page ? white : muted);
        }
        touch(djButton,player.dj?coral:0xff412c4c,24);
        djIcon.set("dj",player.dj?ink:coral);
        djText.setTextColor(player.dj?ink:white);
        djButton.setSelected(player.dj);
        updateEqIcon();
        heading.setText(own ? "Tu cola" : searching ? "Buscando…" : "Resultados");
        resultsAction.setText(own? "Añadir archivos": found.isEmpty()? "" : "Añadir todo");
        boolean blank=rows.getCount()==0;
        list.setVisibility(blank?View.GONE:View.VISIBLE);
        empty.setVisibility(blank?View.VISIBLE:View.GONE);
        if(blank){
            message.setText(own?"Tu próxima mezcla":searching?"Buscando música…":didSearch?"Sin resultados":"Explora el catálogo");
            hint.setText(own?"Busca en YouTube Music o SoundCloud y añade canciones a la cola.":searching?
                "Consultando "+tab[page].getText(): "Prueba con un artista, una canción o un enlace de audio.");
            empty.getChildAt(4).setVisibility(searching&&!own?View.INVISIBLE:View.VISIBLE);
        }
        Track current=player.current;
        bottom.setVisibility(!compact && current!=null?View.VISIBLE:View.GONE);
        if (current!=null) {
            cover(sleeve,current);
            title.setText(current.title);
            artist.setText(current.artist+(current.bpm>0 ? "  ·  "+current.tempo() : ""));
            play.set(player.playing?"pause":"play",ink);
            play.setContentDescription(player.playing?"Pausa":"Reproducir");
            updateClock();
        }
        rows.notifyDataSetChanged();
    }
    private final Runnable clock=new Runnable(){
        public void run(){
            updateClock();
            if(visible) ui.postDelayed(this,player!=null&&player.playing?320:900);
        }
    };
    private void updateClock(){
        if(player==null || player.current==null) return;
        String label=player.state();
        if(!TextUtils.equals(status.getText(),label)) status.setText(label);
        long dur=player.duration(),pos=player.position();
        seek.setEnabled(dur>0);
        if(!dragging) {
            seek.setProgress(dur>0?(int)(10000*pos/dur):0);
            seek.setSecondaryProgress(dur>0?(int)(10000*player.buffered()/dur):0);
            elapsed.setText(time(pos));
        }
        total.setText(dur>0?time(dur):"–:––");
    }
    static String time(long ms) {
        long secs=Math.max(0,ms/1000);
        return (secs/60)+":"+(secs%60<10?"0":"")+(secs%60);
    }
    private void files(){
        Intent i=new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("audio/*")
            .addCategory(Intent.CATEGORY_OPENABLE).putExtra(Intent.EXTRA_ALLOW_MULTIPLE,true);
        startActivityForResult(i,19);
    }
    @Override protected void onActivityResult(int code,int result,Intent i){
        super.onActivityResult(code,result,i);
        if (code==UPDATE_SETTINGS) {
            if (updates.verified!=null && updates.showing) {
                updates.openInstaller=getPackageManager().canRequestPackageInstalls();
                if (!updates.openInstaller) updates.message="Instalación sin autorizar. Puedes conceder el permiso más tarde.";
                updateChanged();
            }
            return;
        }
        if(code!=19||result!=RESULT_OK||i==null) return;
        List<Uri> picked=new ArrayList<>();
        if(i.getClipData()!=null){
            for(int n=0;n<i.getClipData().getItemCount();n++)picked.add(i.getClipData().getItemAt(n).getUri());
        }else if(i.getData()!=null)picked.add(i.getData());
        requests.execute(()->{
            List<Track> loaded=new ArrayList<>();
            for(Uri uri:picked){
                if(!"content".equals(uri.getScheme())) continue;
                Track t=Track.direct(uri.toString());
                try {
                    getContentResolver().takePersistableUriPermission(uri,Intent.FLAG_GRANT_READ_URI_PERMISSION);
                    try(Cursor c=getContentResolver().query(uri,new String[]{OpenableColumns.DISPLAY_NAME},null,null,null)){
                        if(c!=null && c.moveToFirst())t.title=c.getString(0);
                    }
                }catch(RuntimeException ignored){}
                loaded.add(t);
            }
            ui.post(()->{if(!isDestroyed() && player!=null){page=2;player.add(loaded,false);refresh();}});
        });
    }
    private static final int UPDATE_SETTINGS=41;
    private Updates updates;
    private AboutDialog aboutDialog;
    private boolean resumed;

    @Override public Object onRetainNonConfigurationInstance() { return updates; }
    @Override protected void onResume() {
        super.onResume();
        resumed=true;
        updateChanged();
    }
    @Override protected void onPause() { resumed=false;super.onPause(); }
    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused && updates!=null && updates.showNotice) updateChanged();
    }
    private void updateChanged() {
        if (!resumed || isFinishing() || isDestroyed()) return;
        if (aboutDialog==null && (updates.showing || (updates.showNotice && hasWindowFocus()))) about();
        if (aboutDialog==null) return;
        aboutDialog.render();
        if (updates.openInstaller) {
            updates.openInstaller=false;
            if (getPackageManager().canRequestPackageInstalls()) launchInstaller();
        }
    }
    private void about() {
        if (aboutDialog!=null) return;
        hideKeys();
        updates.showNotice=false;
        updates.showing=true;
        aboutDialog=new AboutDialog();
        aboutDialog.open();
    }
    private void launchInstaller() {
        java.io.File apk=updates.verified;
        if (apk==null || !apk.isFile()) {
            updates.verified=null;
            updates.message="El APK ya no está en la caché. Descárgalo de nuevo.";
            updateChanged();
            return;
        }
        try {
            Uri uri=androidx.core.content.FileProvider.getUriForFile(this,getPackageName()+".updates",apk);
            Intent install=new Intent(Intent.ACTION_VIEW)
                .setDataAndType(uri,"application/vnd.android.package-archive")
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            if (player!=null) player.saveForUpdate();
            startActivity(install);
        } catch (ActivityNotFoundException | SecurityException | IllegalArgumentException e) {
            updates.message="Android no pudo abrir el instalador. Revisa el permiso de instalación de Musica.";
            updateChanged();
        }
    }

    private final class AboutDialog {
        final Dialog dialog=new Dialog(MainActivity.this);
        final TextView status=text("",15,white,true);
        final TextView detail=text("",14,muted,false);
        final TextView action=button("",coral,ink);
        final TextView later=button("Cerrar",0xff422943,white);
        final ProgressBar progress=new ProgressBar(MainActivity.this,null,android.R.attr.progressBarStyleHorizontal);

        void open() {
            dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
            ScrollView scroll=new ScrollView(MainActivity.this);
            LinearLayout sheet=column();pad(sheet,20,20);scroll.addView(sheet);
            LinearLayout header=add(sheet,row(),F,60);
            add(header,new ImageView(MainActivity.this),52,52).setImageResource(R.drawable.musica);
            gap(header,12);
            LinearLayout identity=add(header,column(),0,W,1);
            add(identity,text("Acerca de Musica",20,white,true),F,W);
            add(identity,text("by sp001",14,coral,true),F,W);
            TextView version=add(sheet,text("Versión "+BuildConfig.VERSION_NAME+"  ·  Android ARM64",14,muted,false),F,W);
            version.setSingleLine(false);pad(version,0,10);
            gap(sheet,6);
            LinearLayout card=add(sheet,column(),F,W);
            card.setBackground(pill(0xff37253f,18));pad(card,14,14);
            add(card,status,F,W).setSingleLine(false);
            add(card,detail,F,W).setSingleLine(false);pad(detail,0,8);
            add(card,progress,F,14);progress.setMax(100);
            gap(card,6);
            add(card,action,F,46).setOnClickListener(v->perform());
            Switch automatic=add(sheet,new Switch(MainActivity.this),F,W);
            automatic.setMinHeight(dp(58));
            automatic.setText(R.string.update_startup);automatic.setTextColor(white);automatic.setTextSize(15);
            automatic.setChecked(updates.automatic());
            automatic.setOnCheckedChangeListener((v,on)->updates.automatic(on));
            add(sheet,new View(MainActivity.this),F,1).setBackgroundColor(0xff493350);
            gap(sheet,14);
            add(sheet,text("Créditos y licencia",16,white,true),F,W);
            TextView credits=add(sheet,text("Basado en Senthym de fabox-os.\nAudio en Rust con Media3, NewPipeExtractor y OkHttp.",14,muted,false),F,W);
            credits.setSingleLine(false);pad(credits,0,6);
            LinearLayout links=add(sheet,row(),F,44);
            add(links,text("Licencia GPL-3.0",14,coral,true),0,F,1).setOnClickListener(v->license());
            TextView source=add(links,text("Código fuente ↗",14,coral,true),0,F,1);
            source.setGravity(Gravity.CENTER_VERTICAL|Gravity.END);
            source.setOnClickListener(v->{
                try { startActivity(new Intent(Intent.ACTION_VIEW,Uri.parse(UpdateClient.REPO))); }
                catch (ActivityNotFoundException e) { toast("No se encontró un navegador."); }
            });
            gap(sheet,8);
            add(sheet,later,F,46).setOnClickListener(v->dialog.dismiss());
            dialog.setOnDismissListener(d->{
                updates.showing=false;
                updates.openInstaller=false;
                aboutDialog=null;
            });
            dialog.setContentView(scroll);
            dialog.getWindow().setBackgroundDrawable(pill(0xff281b31,26));
            render();
            dialog.show();
            dialog.getWindow().setLayout(Math.min(dp(420),getResources().getDisplayMetrics().widthPixels-dp(28)),W);
        }

        void render() {
            UpdateClient.Release next=updates.release;
            boolean busy=updates.checking||updates.downloading;
            progress.setVisibility(busy?View.VISIBLE:View.GONE);
            progress.setIndeterminate(updates.checking);
            progress.setProgress(updates.progress);
            action.setEnabled(!busy);
            action.setAlpha(busy?.7f:1f);
            later.setText(next!=null ? "Luego" : "Cerrar");
            String info;
            if (updates.checking) {
                status.setText(R.string.update_checking);
                info="Consultando spcanales/Musica en GitHub.";
                action.setText(R.string.update_wait);
            } else if (next==null) {
                status.setText(R.string.update_title);
                info="Musica comprueba las versiones estables publicadas en GitHub.";
                action.setText(R.string.update_check);
            } else if (updates.downloading) {
                status.setText(getString(R.string.update_progress,next.version,updates.progress));
                info=updates.progress==100 ? "Comprobando el APK y su firma…" : "La reproducción puede continuar durante la descarga.";
                action.setText(updates.progress==100 ? "Verificando…" : "Descargando…");
            } else if (updates.verified!=null) {
                status.setText(getString(R.string.update_verified,next.version));
                boolean canInstall=getPackageManager().canRequestPackageInstalls();
                info=canInstall ? "Confirma la actualización en Android. Después, abre Musica para retomar tu cola."
                    : "En Ajustes, permite que Musica instale aplicaciones y vuelve aquí. Android te pedirá confirmar la actualización.";
                action.setText(canInstall ? "Instalar actualización" : "Abrir ajustes de instalación");
            } else {
                status.setText(getString(R.string.update_available,next.version));
                info=getString(R.string.update_details,next.size/1000000.0);
                action.setText(updates.message==null ? "Actualizar" : "Reintentar descarga");
            }
            detail.setText(updates.message==null ? info : updates.message);
        }

        void perform() {
            updates.message=null;
            if (updates.release==null) { updates.check(false); return; }
            if (updates.verified==null) { updates.download(); return; }
            if (getPackageManager().canRequestPackageInstalls()) { launchInstaller(); return; }
            try {
                startActivityForResult(new Intent(android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:"+getPackageName())),UPDATE_SETTINGS);
            } catch (ActivityNotFoundException | SecurityException e) {
                updates.message="Busca «Instalar aplicaciones desconocidas» en Ajustes y elige Musica.";
                render();
            }
        }
    }

    private void license() {
        try (java.io.BufferedReader in=new java.io.BufferedReader(
                new java.io.InputStreamReader(getAssets().open("LICENSE"),java.nio.charset.StandardCharsets.UTF_8))) {
            StringBuilder license=new StringBuilder();
            String line;
            while ((line=in.readLine())!=null) license.append(line).append('\n');
            new AlertDialog.Builder(this).setTitle("Licencia GNU GPL-3.0")
                .setMessage(license.toString()).setPositiveButton("Cerrar",null).show();
        } catch (java.io.IOException e) { toast("No se pudo abrir la licencia."); }
    }

    private void options(Track item) {
        if(player==null||!player.queue.contains(item)) return;
        new AlertDialog.Builder(this).setTitle(item.title).setItems(new String[]{"Ajustar BPM","Quitar de la cola"},(d,i)->{
            if(i==1) {player.remove(item);return;}
            EditText bpm=new EditText(this);
            bpm.setInputType(InputType.TYPE_CLASS_NUMBER);bpm.setHint("Entre 35 y 260");
            if(item.bpm>0)bpm.setText(Integer.toString(Math.round(item.bpm)));
            new AlertDialog.Builder(this).setTitle("Tempo de la canción").setView(bpm)
                .setNeutralButton("Automático",(a,b)->player.setTempo(item,0))
                .setPositiveButton("Guardar",(a,b)->{
                    int n=0;try{n=Integer.parseInt(bpm.getText().toString());}catch(NumberFormatException ignored){}
                    if(n>=35&&n<=260)player.setTempo(item,n);else toast("Elige un tempo entre 35 y 260 BPM");
                }).setNegativeButton("Cancelar",null).show();
        }).show();
    }

    private void updateEqIcon() {
        boolean on = player != null && player.tone.current.enabled;
        eqIcon.set("eq", on ? coral : white);
        eqIcon.setSelected(on);
        touch(eqIcon, on ? 0xff512c43 : 0, 22);
    }

    private void eqDialog() {
        if (player == null) return;
        hideKeys();
        Tone tone = player.tone;
        Dialog dialog = new Dialog(this);
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
        ScrollView scroll = new ScrollView(this);
        LinearLayout sheet = column();
        pad(sheet, 18, 20);
        scroll.addView(sheet);
        LinearLayout header = add(sheet, row(), F, 44);
        add(header, new Icon(this, "eq", coral), 38, 38);
        gap(header, 8);
        add(header, text("Ecualizador", 22, white, true), 0, F, 1);
        Switch enabled = add(header, new Switch(this), W, F);
        enabled.setContentDescription("Activar ecualizador");
        TextView label = add(sheet, text("", 14, muted, false), F, 34);
        TextView[] choices = new TextView[Tone.names.size()];
        LinearLayout line = null;
        for (int i=0; i<choices.length; i++) {
            if (i%4 == 0) {
                gap(sheet, 6);
                line = add(sheet, row(), F, 40);
            } else gap(line, 5);
            TextView chip = choices[i] = add(line, text(Tone.names.get(i), 13, white, true), 0, F, 1);
            chip.setGravity(Gravity.CENTER);
            chip.setAutoSizeTextTypeUniformWithConfiguration(10, 13, 1, android.util.TypedValue.COMPLEX_UNIT_SP);
        }
        gap(sheet, 14);
        LinearLayout scale = add(sheet, row(), F, 22);
        add(scale, text("Hz", 12, muted, true), 46, F);
        for (int i=0; i<3; i++) {
            TextView mark = add(scale, text(new String[]{"−12","0","+12"}[i], 12, muted, false), 0, F, 1);
            mark.setGravity(Gravity.CENTER_VERTICAL | new int[]{Gravity.START,Gravity.CENTER,Gravity.END}[i]);
        }
        TextView dbLabel = add(scale, text("dB", 12, muted, true), 42, F);
        dbLabel.setGravity(Gravity.CENTER_VERTICAL | Gravity.END);
        SeekBar[] bars = new SeekBar[Tone.HZ.length];
        TextView[] levels = new TextView[bars.length];
        for (int i=0; i<bars.length; i++) {
            int hz = Tone.HZ[i];
            String freq = hz<1000 ? ""+hz : (hz%1000==0 ? hz/1000+"k" : (hz/1000+","+(hz%1000)/100+"k"));
            LinearLayout band = add(sheet, row(), F, 46);
            add(band, text(freq, 14, white, true), 46, F);
            SeekBar slider = bars[i] = add(band, new SeekBar(this), 0, F, 1);
            slider.setMax(24);
            slider.setPadding(dp(10), 0, dp(10), 0);
            slider.setContentDescription(hz+" Hz");
            TextView level = levels[i] = add(band, text("", 14, coral, true), 42, F);
            level.setGravity(Gravity.CENTER_VERTICAL | Gravity.END);
        }
        Runnable redraw = () -> {
            Tone.Setting value = tone.current;
            enabled.setChecked(value.enabled);
            int selected = value.presetIndex();
            String profile = selected>=0 ? Tone.names.get(selected) :
                Arrays.equals(value.db, Tone.FLAT) ? "Plano" : "Personalizado";
            label.setText(profile + (value.enabled ? "  ·  Activo" : "  ·  Desactivado"));
            for (int i=0; i<choices.length; i++) {
                boolean chosen = selected == i;
                touch(choices[i], chosen ? coral : 0xff412d4c, 20);
                choices[i].setTextColor(chosen ? ink : white);
                choices[i].setSelected(chosen);
            }
            for (int i=0; i<bars.length; i++) {
                int gain = value.db[i];
                bars[i].setProgress(gain+12);
                String signed = (gain>0 ? "+" : "")+gain;
                levels[i].setText(signed);
                levels[i].setTextColor(gain==0 ? muted : coral);
                if (Build.VERSION.SDK_INT >= 30) bars[i].setStateDescription(signed+" dB");
            }
            updateEqIcon();
        };
        enabled.setOnCheckedChangeListener((v,on)->{
            if (on == tone.current.enabled) return;
            tone.set(on, tone.current.db);
            tone.save();
            redraw.run();
        });
        for (int i=0; i<choices.length; i++) {
            int index = i;
            choices[i].setOnClickListener(v->{
                tone.set(true, Tone.curves.get(index));
                tone.save();
                redraw.run();
            });
        }
        for (int i=0; i<bars.length; i++) {
            int band = i;
            bars[i].setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
                public void onStartTrackingTouch(SeekBar v) {}
                public void onStopTrackingTouch(SeekBar v) { tone.save(); }
                public void onProgressChanged(SeekBar v, int p, boolean user) {
                    if (!user) return;
                    int[] db = tone.current.db.clone();
                    db[band] = p-12;
                    tone.set(true, db);
                    redraw.run();
                }
            });
        }
        gap(sheet, 12);
        LinearLayout actions = add(sheet, row(), F, 48);
        TextView reset = add(actions, button("Restablecer", 0xff432d4c, white), 0, F, 1.2f);
        reset.setOnClickListener(v->{tone.set(false, Tone.FLAT);tone.save();redraw.run();});
        gap(actions, 10);
        add(actions, button("Listo", coral, ink), 0, F, 1).setOnClickListener(v->dialog.dismiss());
        redraw.run();
        dialog.setOnDismissListener(d->tone.save());
        dialog.setContentView(scroll);
        dialog.getWindow().setBackgroundDrawable(pill(0xff281b31,26));
        dialog.show();
        dialog.getWindow().setLayout(Math.min(dp(420),getResources().getDisplayMetrics().widthPixels-dp(24)),W);
    }

    private void djDialog(){
        if(player==null)return;
        Dialog dialog=new Dialog(this);
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
        ScrollView scroll=new ScrollView(this);
        LinearLayout sheet=column();pad(sheet,22,22);scroll.addView(sheet);
        LinearLayout h=add(sheet,row(),F,44);
        add(h,new Icon(this,"dj",coral),40,40);gap(h,8);
        add(h,text("Modo DJ",23,white,true),0,F,1);
        TextView note=add(sheet,text("Mezcla por BPM sin cambiar el tono. Si no hay tempo disponible, sigue la cola.",14,muted,false),F,W);
        note.setSingleLine(false);pad(note,0,10);
        TextView len=add(sheet,text("",16,white,true),F,32);
        SeekBar duration=add(sheet,new SeekBar(this),F,44);
        duration.setContentDescription("Tiempo por canción");duration.setMax(58);duration.setProgress((player.seconds-10)/5);
        TextView cross=add(sheet,text("",16,white,true),F,32);
        SeekBar fade=add(sheet,new SeekBar(this),F,44);
        fade.setContentDescription("Duración del fundido");fade.setMax(11);fade.setProgress(player.fade-1);
        Runnable update=()->{
            int seconds=10+duration.getProgress()*5;
            fade.setMax(Math.min(12,seconds/2)-1);
            len.setText("Tiempo por canción     "+time(seconds*1000L));
            cross.setText("Fundido     "+(1+fade.getProgress())+" s");
        };
        SeekBar.OnSeekBarChangeListener change=new SeekBar.OnSeekBarChangeListener(){
            public void onProgressChanged(SeekBar v,int n,boolean user){update.run();}
            public void onStartTrackingTouch(SeekBar v){}
            public void onStopTrackingTouch(SeekBar v){}
        };
        duration.setOnSeekBarChangeListener(change);fade.setOnSeekBarChangeListener(change);update.run();
        TextView data=add(sheet,text("El análisis y la precarga de las próximas pistas usan datos móviles.",13,muted,false),F,W);
        data.setSingleLine(false);pad(data,0,10);
        if(player.dj){
            TextView off=add(sheet,button("Desactivar DJ",0xff422943,white),F,46);
            off.setOnClickListener(v->{player.configure(false,player.seconds,player.fade);dialog.dismiss();});
            gap(sheet,12);
        }
        TextView apply=add(sheet,button(player.dj?"Guardar cambios":"Activar DJ",coral,ink),F,48);
        apply.setOnClickListener(v->{player.configure(true,10+duration.getProgress()*5,1+fade.getProgress());dialog.dismiss();});
        dialog.setContentView(scroll);
        dialog.getWindow().setBackgroundDrawable(pill(0xff281b31,26));
        dialog.show();
        dialog.getWindow().setLayout(Math.min(dp(412),getResources().getDisplayMetrics().widthPixels-dp(32)),W);
    }

    private final class Line extends LinearLayout {
        ImageView art;
        TextView name,info;
        Icon action;
        Line(){
            super(MainActivity.this);setGravity(Gravity.CENTER_VERTICAL);pad(this,16,5);
            art=add(this,image(),48,48);gap(this,12);
            LinearLayout d=add(this,column(),0,58,1);
            name=add(d,text("",16,white,true),F,29);
            info=add(d,text("",13,muted,false),F,22);
            action=add(this,icon("more","Opciones",muted,null),44,44);
            action.setFocusable(false);
        }
    }
    private final class Rows extends BaseAdapter {
        public int getCount(){return page==2?(player==null?0:player.queue.size()):found.size();}
        public Track getItem(int n){return (page==2?player.queue:found).get(n);}
        public long getItemId(int n){return n;}
        public View getView(int n,View old,ViewGroup view) {
            Line line=old==null?new Line():(Line)old;
            Track item=getItem(n);
            boolean chosen=player.current!=null&&item.url.equals(player.current.url);
            cover(line.art,item);
            line.name.setText(item.title);line.name.setTextColor(chosen?coral:white);
            line.setBackgroundColor(chosen?0x1aff8a77:0);
            line.info.setText(item.artist+(item.bpm>0?"  ·  "+item.tempo():"")+(item.duration>0?"  ·  "+time(item.duration):""));
            line.action.set(page==2?"more":"add",page==2?muted:coral);
            line.action.setContentDescription(page==2?"Opciones de "+item.title:"Añadir "+item.title);
            line.action.setOnClickListener(v->{
                if(page==2)options(item);
                else {
                    int count=player.queue.size();
                    player.add(Collections.singletonList(item),false);
                    toast(player.queue.size()>count?"Añadida a la cola":"Ya está en la cola");
                }
            });
            return line;
        }
    }
}
