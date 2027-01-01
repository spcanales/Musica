package local.musica.player;

import android.content.Context;
import android.net.Uri;
import androidx.core.content.FileProvider;
import androidx.test.platform.app.InstrumentationRegistry;
import java.io.*;
import java.nio.charset.StandardCharsets;
import okhttp3.HttpUrl;
import org.json.*;
import org.junit.Test;
import static org.junit.Assert.*;

public class UpdateTest {
    private static final String HASH="ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    private static final int STABLE=10500499;

    private JSONObject json(String tag) throws JSONException {
        String url=UpdateClient.REPO+"/releases/download/"+tag+"/"+UpdateClient.APK;
        JSONObject pkg=new JSONObject().put("name",UpdateClient.APK).put("state","uploaded")
            .put("size",3).put("digest","sha256:"+HASH).put("browser_download_url",url);
        JSONObject hash=new JSONObject().put("name",UpdateClient.APK+".sha256")
            .put("state","uploaded").put("browser_download_url",url+".sha256");
        return new JSONObject().put("draft",false).put("prerelease",false).put("tag_name",tag)
            .put("assets",new JSONArray().put(pkg).put(hash));
    }

    @Test public void stableVersionsAndPreviews() throws Exception {
        assertNull(UpdateClient.parse(json("v1.5.4"),STABLE));
        assertNull(UpdateClient.parse(json("1.5.3"),STABLE));
        assertNull(UpdateClient.parse(json("v1.5.5").put("draft",true),STABLE));
        assertNull(UpdateClient.parse(json("v1.6.0-rc.1").put("prerelease",true),STABLE));
        assertEquals(STABLE,UpdateClient.parse(json("1.5.4"),STABLE-1).code);
        assertEquals(11000099,UpdateClient.parse(json("v1.10.0"),STABLE).code);
        assertEquals("1.5.10",UpdateClient.parse(json("v1.5.10"),STABLE).version);
        assertThrows(UpdateClient.Invalid.class,()->UpdateClient.parse(json("v1.5.5/other"),STABLE));
    }

    @Test public void onlyExactGitHubAssets() throws Exception {
        for (String key : new String[]{"state","name","browser_download_url","digest","size"}) {
            JSONObject data=json("v1.5.5");
            data.getJSONArray("assets").getJSONObject(0).put(key,key.equals("size") ? -1 : "other");
            assertThrows(UpdateClient.Invalid.class,()->UpdateClient.parse(data,STABLE));
        }
        assertTrue(UpdateClient.allowed(HttpUrl.get("https://release-assets.githubusercontent.com/download")));
        assertFalse(UpdateClient.allowed(HttpUrl.get("https://github.com.example.org/")));
        assertFalse(UpdateClient.allowed(HttpUrl.get("http://github.com/")));
        assertFalse(UpdateClient.allowed(HttpUrl.get("https://github.com:444/")));
    }

    @Test public void missingDigestNeedsTheMatchingChecksum() throws Exception {
        JSONObject data=json("v1.5.5");
        JSONArray assets=data.getJSONArray("assets");
        assets.getJSONObject(0).remove("digest");
        assertNull(UpdateClient.parse(data,STABLE).sha);
        assertEquals(HASH,UpdateClient.checksum(HASH+"  "+UpdateClient.APK+"\n"));
        assertThrows(UpdateClient.Invalid.class,()->UpdateClient.checksum(HASH+"  wrong.apk"));
        assets.remove(1);
        assertThrows(UpdateClient.Invalid.class,()->UpdateClient.parse(data,STABLE));
    }

    private void verify(String data) throws IOException {
        ByteArrayOutputStream out=new ByteArrayOutputStream();
        int[] percent={0};
        UpdateClient.copyVerified(new ByteArrayInputStream(data.getBytes(StandardCharsets.UTF_8)),out,3,HASH,
            p->percent[0]=p);
        assertEquals(100,percent[0]);
        assertEquals(data,out.toString("UTF-8"));
    }

    @Test public void corruptOrTruncatedDownloadsAreRejected() throws Exception {
        verify("abc");
        for (String data : new String[]{"","ab","abc!","abd"})
            assertThrows(UpdateClient.Invalid.class,()->verify(data));
    }

    @Test public void licenseIsBundledAndApkSharingIsScoped() throws Exception {
        Context ctx=InstrumentationRegistry.getInstrumentation().getTargetContext();
        try (BufferedReader in=new BufferedReader(new InputStreamReader(ctx.getAssets().open("LICENSE"),StandardCharsets.UTF_8))) {
            assertTrue(in.readLine().contains("GNU GENERAL PUBLIC LICENSE"));
            assertTrue(in.readLine().contains("Version 3"));
        }
        String authority=ctx.getPackageName()+".updates";
        Uri uri=FileProvider.getUriForFile(ctx,authority,new File(UpdateClient.directory(ctx),"Musica.apk"));
        assertEquals("content",uri.getScheme());
        assertThrows(IllegalArgumentException.class,()->
            FileProvider.getUriForFile(ctx,authority,new File(ctx.getCacheDir(),"outside.apk")));
    }
}
