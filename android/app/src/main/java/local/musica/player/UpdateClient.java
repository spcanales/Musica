package local.musica.player;

import android.content.Context;
import android.content.pm.*;
import android.os.Build;
import android.os.storage.StorageManager;
import java.io.*;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Arrays;
import java.util.concurrent.TimeUnit;
import java.util.function.IntConsumer;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.zip.ZipFile;
import okhttp3.*;
import org.json.*;

/** Only public stable releases from this repository. Never follow URLs from release notes. */
final class UpdateClient {
    static final String REPO = "https://github.com/spcanales/Musica";
    static final String APK = "Musica-android-arm64.apk";
    private static final String LATEST = "https://api.github.com/repos/spcanales/Musica/releases/latest";
    private static final Pattern TAG = Pattern.compile("[vV]?(0|[1-9][0-9]{0,2})\\.(0|[1-9][0-9]?)\\.(0|[1-9][0-9]{0,2})");
    private static final long LIMIT = 128L * 1024 * 1024;
    private static final OkHttpClient http = new OkHttpClient.Builder()
        .connectTimeout(8,TimeUnit.SECONDS).readTimeout(25,TimeUnit.SECONDS)
        .followRedirects(false).followSslRedirects(false).build();

    static final class Release {
        final String version, url, sha;
        final int code;
        final long size;
        Release(String version, int code, String url, long size, String sha) {
            this.version=version; this.code=code; this.url=url; this.size=size; this.sha=sha;
        }
    }

    static final class Invalid extends IOException {
        Invalid(String message) { super(message); }
    }

    static Release parse(JSONObject json, int installed) throws JSONException, Invalid {
        if (json.getBoolean("draft") || json.getBoolean("prerelease")) return null;
        String tag=json.getString("tag_name");
        Matcher m=TAG.matcher(tag);
        if (!m.matches() || Integer.parseInt(m.group(1))>209)
            throw new Invalid("La versión publicada no es compatible.");
        // Mirrors androidCode in app/build.gradle. A stable release supersedes its previews.
        int code=Integer.parseInt(m.group(1))*10000000 + Integer.parseInt(m.group(2))*100000
            + Integer.parseInt(m.group(3))*100 + 99;
        if (code<=installed) return null;
        String version=m.group(1)+"."+m.group(2)+"."+m.group(3);
        String url=REPO+"/releases/download/"+tag+"/"+APK;
        JSONArray assets=json.getJSONArray("assets");
        JSONObject apk=null;
        boolean checksum=false;
        for (int i=0; i<assets.length(); i++) {
            JSONObject item=assets.getJSONObject(i);
            if (!"uploaded".equals(item.optString("state"))) continue;
            String name=item.optString("name"), link=item.optString("browser_download_url");
            if (APK.equals(name) && url.equals(link)) apk=item;
            if ((APK+".sha256").equals(name) && (url+".sha256").equals(link)) checksum=true;
        }
        if (apk==null) throw new Invalid("La versión "+version+" aún no tiene un APK para Android ARM64.");
        long size=apk.getLong("size");
        if (size<1 || size>LIMIT) throw new Invalid("El tamaño publicado del APK no es válido.");
        String sha=null;
        if (!apk.isNull("digest")) {
            String digest=apk.getString("digest");
            if (!digest.matches("sha256:[0-9A-Fa-f]{64}")) throw invalidHash();
            sha=digest.substring(7);
        } else if (!checksum) throw invalidHash();
        return new Release(version,code,url,size,sha);
    }

    private static Invalid invalidHash() {
        return new Invalid("No se pudo verificar la suma SHA-256 del APK.");
    }

    static boolean allowed(HttpUrl url) {
        if (!url.isHttps() || url.port()!=443 || !url.username().isEmpty() || !url.password().isEmpty()) return false;
        switch(url.host()) {
            case "github.com": case "api.github.com": case "release-assets.githubusercontent.com":
            case "objects.githubusercontent.com": case "github-releases.githubusercontent.com": return true;
            default: return false;
        }
    }

    private Response open(String path, boolean metadata) throws IOException {
        HttpUrl url=HttpUrl.get(path);
        for (int i=0; i<5 && url!=null && allowed(url); i++) {
            if (Thread.interrupted()) throw new InterruptedIOException();
            Request request=new Request.Builder().url(url)
                .header("User-Agent","Musica-Android/"+BuildConfig.VERSION_NAME)
                .header("Accept",metadata ? "application/vnd.github+json" : "application/octet-stream").build();
            Call call=http.newCall(request);
            call.timeout().timeout(metadata ? 15 : 180,TimeUnit.SECONDS);
            Response result=call.execute();
            if (result.code()==200 && result.body()!=null) return result;
            try (Response ignored=result) {
                if (result.isRedirect() && result.header("Location")!=null) {
                    url=url.resolve(result.header("Location"));
                    continue;
                }
                if (result.code()==403 || result.code()==429)
                    throw new Invalid("GitHub no permite más consultas por ahora. Inténtalo más tarde.");
                throw new Invalid("GitHub no pudo entregar la actualización ("+result.code()+").");
            }
        }
        throw new Invalid("GitHub devolvió una ubicación de descarga inesperada.");
    }

    private String read(String url, int limit) throws IOException {
        try (Response response=open(url,LATEST.equals(url))) {
            ResponseBody body=response.peekBody(limit+1L);
            if (body.contentLength()>limit) throw new Invalid("La respuesta de GitHub es demasiado grande.");
            return body.string();
        }
    }

    Release latest() throws IOException, JSONException {
        return parse(new JSONObject(read(LATEST,2*1024*1024)),BuildConfig.VERSION_CODE);
    }

    static String checksum(String content) throws Invalid {
        String[] parts=content.trim().split("[ \\t]+");
        if (parts.length!=2 || !APK.equals(parts[1]) || !parts[0].matches("[0-9a-fA-F]{64}")) throw invalidHash();
        return parts[0];
    }

    static void copyVerified(InputStream in, OutputStream out, long size, String sha, IntConsumer progress)
        throws IOException {
        MessageDigest digest;
        try { digest=MessageDigest.getInstance("SHA-256"); }
        catch (NoSuchAlgorithmException impossible) { throw new AssertionError(impossible); }
        byte[] buffer=new byte[65536];
        long count=0;
        int last=-1;
        for (int n; (n=in.read(buffer))!=-1;) {
            if (Thread.currentThread().isInterrupted()) throw new InterruptedIOException();
            count+=n;
            if (count>size) throw new Invalid("El APK supera el tamaño previsto.");
            digest.update(buffer,0,n);
            out.write(buffer,0,n);
            int percent=(int)(100*count/size);
            if (percent!=last) { progress.accept(percent); last=percent; }
        }
        if (count!=size) throw new Invalid("La descarga quedó incompleta. Vuelve a intentarlo.");
        if (sha.length()!=64 || !okio.ByteString.of(digest.digest()).hex().equalsIgnoreCase(sha))
            throw invalidHash();
    }

    @SuppressWarnings("deprecation")
    private static Signature[] signers(PackageInfo info) {
        if (Build.VERSION.SDK_INT<28) return info.signatures;
        return info.signingInfo==null ? null : info.signingInfo.getApkContentsSigners();
    }

    @SuppressWarnings("deprecation")
    static void verifyPackage(Context context, File file, Release expected) throws IOException {
        PackageManager pm=context.getPackageManager();
        int flags=Build.VERSION.SDK_INT>=28 ? PackageManager.GET_SIGNING_CERTIFICATES : PackageManager.GET_SIGNATURES;
        PackageInfo installed;
        try { installed=pm.getPackageInfo(context.getPackageName(), flags); }
        catch (PackageManager.NameNotFoundException e) { throw new Invalid("No se pudo verificar Musica."); }
        PackageInfo apk=pm.getPackageArchiveInfo(file.getAbsolutePath(),flags);
        if (apk==null || !installed.packageName.equals(apk.packageName) || !expected.version.equals(apk.versionName)
            || apk.applicationInfo==null || (apk.applicationInfo.flags & ApplicationInfo.FLAG_DEBUGGABLE)!=0
            || apk.applicationInfo.minSdkVersion>Build.VERSION.SDK_INT)
            throw new Invalid("El APK no corresponde a esta instalación de Musica.");
        long code=Build.VERSION.SDK_INT>=28 ? apk.getLongVersionCode() : apk.versionCode;
        if (code!=expected.code || code<=BuildConfig.VERSION_CODE)
            throw new Invalid("El APK no corresponde a una versión más reciente.");
        Signature[] current=signers(installed);
        if (current==null || current.length!=1 || !Arrays.equals(current,signers(apk)))
            throw new Invalid("La firma del APK no coincide con la de Musica.");
        try (ZipFile zip=new ZipFile(file)) {
            if (zip.getEntry("lib/arm64-v8a/libmusica.so")==null)
                throw new Invalid("El APK no incluye el motor de audio ARM64.");
        }
    }

    static File directory(Context context) { return new File(context.getCacheDir(),"updates"); }

    static void clean(Context context) {
        File[] files=directory(context).listFiles();
        if (files==null) return;
        for (File file : files) {
            if (file.getName().endsWith(".apk") || file.getName().endsWith(".part")) file.delete();
        }
    }

    File download(Context context, Release release, IntConsumer progress) throws IOException {
        File dir=directory(context);
        if (!dir.isDirectory() && !dir.mkdirs()) throw new Invalid("No se pudo preparar la carpeta de actualización.");
        StorageManager storage=context.getSystemService(StorageManager.class);
        if (storage.getAllocatableBytes(storage.getUuidForPath(dir))<release.size*3)
            throw new Invalid("Falta espacio libre para instalar Musica.");
        String sha=release.sha!=null ? release.sha : checksum(read(release.url+".sha256",512));
        File partial=File.createTempFile("musica-", ".part",dir);
        File apk=new File(dir,"Musica-"+release.code+".apk");
        try {
            try (Response response=open(release.url,false);
                 OutputStream out=new FileOutputStream(partial)) {
                copyVerified(response.body().byteStream(),out,release.size,sha,progress);
            }
            if (!partial.renameTo(apk)) throw new Invalid("No se pudo guardar el APK.");
            try { verifyPackage(context,apk,release); }
            catch (IOException | RuntimeException e) { apk.delete(); throw e; }
            return apk;
        } finally { partial.delete(); }
    }
}
