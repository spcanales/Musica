package local.musica.player;

import android.content.Context;
import android.graphics.*;
import android.view.View;
import android.widget.ImageView;
import android.util.LruCache;
import java.util.concurrent.*;
import java.util.Objects;

final class Art {
    static final int white=0xfffff7fb, coral=0xffff896e, muted=0xffbcaec5, surface=0xff251a2e, ink=0xff180e19;
    static final int[] palette={0xfffe855a,0xffef4576,0xffc33efb,0xff7b45ff};
    static final ExecutorService workers = Executors.newFixedThreadPool(2);
    static final LruCache<String,Bitmap> covers = new LruCache<>(5*1024*1024) {
        @Override protected int sizeOf(String key,Bitmap b) { return b.getByteCount(); }
    };
    static void cover(ImageView view,Track track) {
        String url=track.cover;
        if (Objects.equals(view.getTag(),url)) return;
        view.setTag(url);
        view.setImageResource(R.drawable.musica);
        if (url==null || !url.startsWith("https://")) return;
        Bitmap found=covers.get(url);
        if(found!=null) {view.setImageBitmap(found);return;}
        workers.execute(() -> {
            try (okhttp3.Response r=Sources.HTTP.newCall(new okhttp3.Request.Builder().url(url).build()).execute()) {
                if(!r.isSuccessful()) return;
                byte[] data=r.peekBody(1536*1024).bytes();
                BitmapFactory.Options opt=new BitmapFactory.Options();
                opt.inJustDecodeBounds=true;
                BitmapFactory.decodeByteArray(data,0,data.length,opt);
                opt.inJustDecodeBounds=false;
                opt.inSampleSize=1;
                while(Math.max(opt.outHeight,opt.outWidth)/opt.inSampleSize>384) opt.inSampleSize*=2;
                Bitmap b=BitmapFactory.decodeByteArray(data,0,data.length,opt);
                if(b==null) return;
                covers.put(url,b);
                view.post(() -> { if(url.equals(view.getTag())) view.setImageBitmap(b); });
            } catch(Exception ignored) {}
        });
    }

    static class Icon extends View {
        String kind;
        int tone;
        final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
        Icon(Context context,String symbol,int color) {
            super(context);kind=symbol;tone=color;
        }
        void set(String symbol,int color) {
            if(!kind.equals(symbol)||tone!=color) {kind=symbol;tone=color;invalidate();}
        }
        @Override protected void onDraw(Canvas c) {
            float k=Math.min(getWidth(),getHeight())/32f;
            c.translate(getWidth()/2f,getHeight()/2f);
            c.scale(k,k);
            p.setColor(isPressed() ? muted : tone);
            p.setStrokeWidth(1.8f);p.setStyle(Paint.Style.STROKE);
            p.setStrokeCap(Paint.Cap.ROUND);p.setStrokeJoin(Paint.Join.ROUND);
            switch(kind) {
                case "eq":
                    for(int i=-1;i<=1;i++){
                        int x=7*i, y=i==0?-4:i==1?2:5;
                        c.drawLine(x,-9,x,y-2.5f,p);c.drawLine(x,y+2.5f,x,9,p);
                        c.drawCircle(x,y,2.5f,p);
                    }
                    break;
                case "dj":
                    c.drawCircle(0,0,10,p);c.drawCircle(0,0,3,p);
                    c.drawArc(-7,-7,7,7,190,64,false,p);c.drawArc(-7,-7,7,7,10,64,false,p);break;
                case "down":
                    c.drawCircle(0,0,9,p);c.drawLine(0,-5,0,4,p);
                    c.drawLine(-4,0,0,4,p);c.drawLine(4,0,0,4,p);break;
                case "saved":
                    c.drawCircle(0,0,9,p);c.drawLine(-4,0,-1,3,p);c.drawLine(-1,3,5,-4,p);break;
                case "cancel":
                    c.drawCircle(0,0,9,p);c.drawLine(-3,-3,3,3,p);c.drawLine(-3,3,3,-3,p);break;
                case "link":
                    c.rotate(-45);c.drawRoundRect(-10,-4,0,4,4,4,p);c.drawRoundRect(0,-4,10,4,4,4,p);c.drawLine(-4,0,4,0,p);break;
                case "files":
                    Path folder=new Path();folder.moveTo(-10,-7);folder.lineTo(-2,-7);folder.lineTo(1,-4);
                    folder.lineTo(10,-4);folder.lineTo(10,8);folder.lineTo(-10,8);folder.close();c.drawPath(folder,p);
                    c.drawLine(-3,2,3,2,p);c.drawLine(0,-1,0,5,p);break;
                case "search":
                    c.drawCircle(-1.5f,-1.5f,7,p);c.drawLine(4,4,9,9,p);break;
                case "go":
                    c.drawLine(-8,0,8,0,p);c.drawLine(2,-6,8,0,p);c.drawLine(2,6,8,0,p);break;
                case "add":
                    c.drawCircle(0,0,9,p);c.drawLine(-4,0,4,0,p);c.drawLine(0,-4,0,4,p);break;
                case "more":
                    p.setStyle(Paint.Style.FILL);for(int i=-1;i<=1;i++) c.drawCircle(0,i*6,1.65f,p);break;
                case "pause":
                    p.setStyle(Paint.Style.FILL);
                    c.drawRoundRect(-5.5f,-6.5f,-1.6f,6.5f,1,1,p);c.drawRoundRect(1.6f,-6.5f,5.5f,6.5f,1,1,p);break;
                case "prev":case "next":case "play":
                    if(kind.equals("prev")) c.scale(-1,1);
                    boolean skip=!kind.equals("play");
                    if(skip) { c.drawLine(6,-6,6,6,p);c.translate(-2,0); }
                    Path arrow=new Path();arrow.moveTo(-4,-7);arrow.lineTo(7,0);arrow.lineTo(-4,7);arrow.close();
                    p.setStyle(Paint.Style.FILL);c.drawPath(arrow,p);break;
                case "queue":
                    c.drawLine(-8,-6,8,-6,p);c.drawLine(-8,0,8,0,p);c.drawLine(-8,6,1,6,p);
                    c.drawLine(5,4,8,6,p);c.drawLine(5,8,8,6,p);break;
                case "wave":
                    for(int i=-2;i<=2;i++){float h=new float[]{4,8,5,9,3}[i+2];c.drawLine(4*i,-h,4*i,h,p);}break;
            }
        }
    }

    // Vinyl and the same warm-to-violet spectrum as the desktop edition.
    static class Vinyl extends View {
        Vinyl(Context c) { super(c); }
        @Override protected void onDraw(Canvas c) {
            float k=Math.min(getWidth()/330f,getHeight()/194f);
            c.translate(getWidth()/2f,getHeight()/2f);
            c.scale(k,k);
            Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
            p.setShader(new RadialGradient(0,0,148,0x80583389,0x00120b1b,Shader.TileMode.CLAMP));
            c.drawCircle(0,0,148,p);
            p.setShader(new LinearGradient(-155,0,155,0,palette,null,Shader.TileMode.CLAMP));
            p.setStrokeCap(Paint.Cap.ROUND);p.setStrokeWidth(2.8f);
            for(int i=-37;i<=37;i++){
                float h=(float)(3+(11+11*Math.cos(i*.47))*(1.3+Math.sin(i*3.9))*(1-Math.abs(i)/46.));
                c.drawLine(i*4.2f,-h,i*4.2f,h,p);
            }
            c.drawCircle(0,0,88,p);
            p.setShader(new SweepGradient(0,0,new int[]{0xff150f20,0xff472c5e,0xff160c26,0xff231331,0xff150f20,0xff512739,0xff140e24,0xff291336,0xff150f20},null));
            c.drawCircle(0,0,86.8f,p);
            p.setShader(null);p.setColor(0x27dab1ed);p.setStyle(Paint.Style.STROKE);p.setStrokeWidth(.62f);
            for(int i=36;i<86;i+=3)c.drawCircle(0,0,i,p);
            p.setStyle(Paint.Style.FILL);p.setShader(new LinearGradient(-27,-24,30,25,palette,null,Shader.TileMode.CLAMP));
            c.drawCircle(0,0,32,p);p.setShader(null);p.setColor(0xff180d20);c.drawCircle(0,0,6,p);
            p.setColor(white);c.drawCircle(0,0,2,p);
        }
    }
}
