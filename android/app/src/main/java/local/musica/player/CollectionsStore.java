package local.musica.player;

import android.content.SharedPreferences;
import org.json.*;
import java.text.Normalizer;
import java.util.*;

/** Playlist order and membership are independent of the playback queue. */
final class CollectionsStore {
    static final String HEART = "favorites";
    static final class Playlist {
        final String id;
        String name;
        final ArrayList<Track> tracks = new ArrayList<>();
        Playlist(String id, String name) { this.id = id; this.name = name; }
        Track find(Track t) {
            for (Track s : tracks) if (s.url.equals(t.url)) return s;
            return null;
        }
        boolean add(Track t) {
            if (tracks.size() >= 500 || find(t) != null) return false;
            return tracks.add(t);
        }
    }
    final Map<String,Playlist> lists = new LinkedHashMap<>();
    final Playlist favorites = new Playlist(HEART,"Tus me gusta");
    private final SharedPreferences prefs;
    CollectionsStore(SharedPreferences prefs) {
        this.prefs = prefs;
        lists.put(HEART,favorites);
        try {
            JSONArray data = new JSONArray(prefs.getString("lists","[]"));
            for (int i=0;i<data.length();i++) {
                JSONObject obj=data.getJSONObject(i);
                String id=obj.getString("id");
                Playlist list=HEART.equals(id)?favorites:new Playlist(id,obj.getString("name"));
                JSONArray rows=obj.getJSONArray("tracks");
                for(int n=0;n<rows.length();n++) list.add(Track.from(rows.getJSONObject(n)));
                lists.put(id,list);
            }
        } catch(JSONException ignored) {}
    }
    boolean valid(String name, Playlist except) {
        if(name.trim().isEmpty() || name.length()>80) return false;
        for(Playlist list:lists.values())
            if(list!=except && list.name.equalsIgnoreCase(name.trim())) return false;
        return true;
    }
    Playlist create(String name, List<Track> tracks) {
        if(!valid(name,null)) return null;
        Playlist p=new Playlist(UUID.randomUUID().toString(),name.trim());
        for(Track t:tracks) p.add(t);
        lists.put(p.id,p);
        save();
        return p;
    }
    void save() {
        JSONArray data=new JSONArray();
        try {
            for(Playlist list:lists.values()) {
                JSONArray tracks=new JSONArray();
                for(Track t:list.tracks) tracks.put(t.json());
                data.put(new JSONObject().put("id",list.id).put("name",list.name).put("tracks",tracks));
            }
        } catch(JSONException e) {return;}
        prefs.edit().putString("lists",data.toString()).apply();
    }

    static String key(String s) {
        return Normalizer.normalize(s.toLowerCase(Locale.ROOT),Normalizer.Form.NFD)
            .replaceAll("\\p{M}+","").replaceAll("[^\\p{L}\\d]+"," ").trim();
    }

    // Snapshot on the UI thread. No local file names or private playlist titles leave the device.
    static final class Picks {
        final List<Track> seeds, pool=new ArrayList<>();
        final Set<String> excluded=new HashSet<>(), artists=new HashSet<>();
        final Map<String,Integer> score=new HashMap<>();
        final Map<String,String> reasons=new HashMap<>();
        final Set<String> seen=new HashSet<>();
        final int round;
        Picks(Playlist list, Collection<Playlist> others, List<Track> queue, int round) {
            seeds=new ArrayList<>(list.tracks);
            this.round=round;
            for(Playlist p:others) {
                if(p!=list && neighbors.size()<24)neighbors.add(new ArrayList<>(p.tracks));
            }
            local=new ArrayList<>(queue);
        }
        final List<List<Track>> neighbors=new ArrayList<>();
        final List<Track> local;
        final ImplicitALS model=new ImplicitALS();
        private void localGroups(){
            model.add(seeds,500);
            for(Track t:seeds) {
                excluded.add(t.url);excluded.add(identity(t));
                if(!t.artist.isEmpty()&&!t.artist.equals(Track.provider(t.url)))artists.add(key(t.artist));
            }
            for(List<Track> group:neighbors){
                if(group.stream().anyMatch(t->excluded.contains(t.url)||artists.contains(key(t.artist))))
                    collect(group,25,"De tus otras listas");
            }
            List<Track> matches=new ArrayList<>();
            for(Track t:local)if(artists.contains(key(t.artist)))matches.add(t);
            collect(matches,30,"De tu cola");
        }
        String identity(Track t) { return key(t.artist)+"|"+key(t.title.replaceAll("(?i)\\s*\\((official|audio|video|lyrics).*","")); }
        void collect(List<Track> group,int weight,String reason) {
            int rank=0;
            model.add(group,60);
            for(Track t:group.subList(0,Math.min(60,group.size()))) {
                if(excluded.contains(t.url)||excluded.contains(identity(t))) continue;
                int value=weight+Math.max(0,12-rank++);
                if(artists.contains(key(t.artist))) value+=15;
                if(t.bpm>0 && seeds.stream().anyMatch(s->s.bpm>0 && Math.abs(s.bpm-t.bpm)<7)) value+=5;
                if(!score.containsKey(t.url) && seen.add(identity(t))) {
                    pool.add(t);
                    reasons.put(t.url,reason);
                }
                score.merge(t.url,value,Integer::sum);
            }
        }
        List<Track> load() {
            localGroups();
            Set<String> used=new HashSet<>();
            for(int n=0;n<seeds.size() && used.size()<3 && !Thread.currentThread().isInterrupted();n++) {
                Track t=seeds.get((n+round)%seeds.size());
                String service=Track.provider(t.url);
                if(!("YouTube Music".equals(service)||"SoundCloud".equals(service))) continue;
                String artist=t.artist.trim();
                if(artist.isEmpty()||artist.equals(service)||artist.contains("://")||!used.add(artist)) continue;
                boolean sc=service.equals("SoundCloud");
                if(used.size()==1){
                    try {
                        List<Track> radio=Sources.related(t,sc);
                        if(!radio.isEmpty()){
                            radio.add(0,t);
                            collect(radio,32,"Por "+t.title);
                        }
                    }catch(Exception|LinkageError ignored){}
                }
                if(Thread.currentThread().isInterrupted())break;
                try {
                    List<Track> songs=Sources.search(artist,sc);
                    songs.removeIf(track->!key(track.artist).equals(key(artist)));
                    collect(songs,22,"Más de "+artist);
                } catch(Exception | LinkageError ignored) {}
            }
            Map<String,Double> affinity=model.fit();
            for(Track t:pool)score.merge(t.url,(int)Math.round(38*affinity.getOrDefault(key(t.artist),0d)),Integer::sum);
            pool.sort((a,b)->Integer.compare(score.get(b.url),score.get(a.url)));
            List<Track> diverse=new ArrayList<>();
            Map<String,Integer> count=new HashMap<>();
            for(int limit:new int[]{2,20})for(Track t:pool){
                String artist=key(t.artist);
                if(!diverse.contains(t)&&count.getOrDefault(artist,0)<limit){
                    diverse.add(t);count.merge(artist,1,Integer::sum);
                    if(diverse.size()==24)return diverse;
                }
            }
            return diverse;
        }
    }
}
