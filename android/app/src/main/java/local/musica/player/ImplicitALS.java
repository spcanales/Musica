package local.musica.player;

import java.util.*;

/** Bounded artist model shared conceptually with ios/Musica/Discovery.swift.
 * Each row is a listening context. Membership and frequency imply positive feedback. */
final class ImplicitALS {
    private static final int K=6;
    private final Map<String,Integer> ids=new LinkedHashMap<>();
    private final List<Map<Integer,Double>> rows=new ArrayList<>();

    void add(List<Track> context,int max) {
        Map<Integer,Double> row=new LinkedHashMap<>();
        for(Track t:context.subList(0,Math.min(context.size(),max))){
            String name=CollectionsStore.key(t.artist);
            if(name.isEmpty())continue;
            int j=ids.computeIfAbsent(name,s->ids.size());
            row.merge(j,1d,Double::sum);
        }
        row.replaceAll((j,n)->1+12*Math.log1p(n));
        rows.add(row);
    }

    Map<String,Double> fit() {
        if(rows.isEmpty()||ids.isEmpty())return Collections.emptyMap();
        List<Map<Integer,Double>> columns=new ArrayList<>();
        double[][] vectors=new double[ids.size()][K];
        for(int j=0;j<ids.size();j++){
            columns.add(new LinkedHashMap<>());
            for(int k=0;k<K;k++)vectors[j][k]=.1*Math.sin((k+1)*(j+11));
        }
        for(int i=0;i<rows.size();i++){
            for(Map.Entry<Integer,Double> e:rows.get(i).entrySet())columns.get(e.getKey()).put(i,e.getValue());
        }
        for(int step=0;step<6;step++)vectors=solve(columns,solve(rows,vectors));
        double[] listener=solve(Collections.singletonList(rows.get(0)),vectors)[0];
        Map<String,Double> result=new HashMap<>();
        for(Map.Entry<String,Integer> entry:ids.entrySet()){
            double dot=0;
            for(int k=0;k<K;k++)dot+=listener[k]*vectors[entry.getValue()][k];
            result.put(entry.getKey(),Math.min(1,Math.max(0,dot)));
        }
        return result;
    }

    private static void outer(double[][] a,double[] v,double c) {
        for(int i=0;i<K;i++)for(int j=0;j<=i;j++)a[i][j]+=c*v[i]*v[j];
    }

    private static double[][] solve(List<Map<Integer,Double>> rows,double[][] v) {
        double[][] gram=new double[K][K],a=new double[K][K],out=new double[rows.size()][K];
        for(int i=0;i<K;i++)gram[i][i]=.45;
        for(double[] vector:v)outer(gram,vector,1);
        for(int row=0;row<rows.size();row++){
            double[] b=out[row];
            for(int i=0;i<K;i++)System.arraycopy(gram[i],0,a[i],0,K);
            for(Map.Entry<Integer,Double> e:rows.get(row).entrySet()){
                double[] vector=v[e.getKey()];
                outer(a,vector,e.getValue()-1);
                for(int i=0;i<K;i++)b[i]+=e.getValue()*vector[i];
            }
            // Cholesky factorization of the regularized normal equations.
            for(int i=0;i<K;i++){
                for(int j=0;j<=i;j++){
                    double x=a[i][j];
                    for(int r=0;r<j;r++)x-=a[i][r]*a[j][r];
                    a[i][j]=i==j?Math.sqrt(x):x/a[j][j];
                }
                for(int j=0;j<i;j++)b[i]-=a[i][j]*b[j];
                b[i]/=a[i][i];
            }
            for(int i=K-1;i>=0;i--){
                for(int j=i+1;j<K;j++)b[i]-=a[j][i]*b[j];
                b[i]/=a[i][i];
            }
        }
        return out;
    }
}
