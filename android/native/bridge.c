#include <jni.h>
#include <stdint.h>
#include <stddef.h>

extern void analyse_pcm(const float *, size_t, size_t, float *);
extern int64_t mix_at(int64_t, int64_t, float, float, float, float);

JNIEXPORT jfloatArray JNICALL Java_local_musica_player_Mix_analyse(
    JNIEnv *env, jclass cls, jfloatArray input, jint count, jint rate) {
    if (!input || count < 1 || count > (*env)->GetArrayLength(env, input)) return NULL;
    jfloat *samples = (*env)->GetFloatArrayElements(env, input, NULL);
    if (!samples) return NULL;
    jfloat values[2] = {0, -1};
    analyse_pcm(samples, count, rate, values);
    (*env)->ReleaseFloatArrayElements(env, input, samples, JNI_ABORT);
    jfloatArray result = (*env)->NewFloatArray(env, 2);
    if (result) (*env)->SetFloatArrayRegion(env, result, 0, 2, values);
    return result;
}

JNIEXPORT jlong JNICALL Java_local_musica_player_Mix_start(
    JNIEnv *env, jclass cls, jlong end, jlong fade, jfloat a, jfloat pa, jfloat b, jfloat pb) {
    return mix_at(end, fade, a, pa, b, pb);
}

#include <stdbool.h>
extern size_t eq_size(void);
extern bool eq_preset(int32_t, int32_t *, uint8_t *);
extern void eq_configure(void *, uint32_t, const int32_t *, bool);
extern bool eq_render(void *, int16_t *, size_t, size_t);

JNIEXPORT jstring JNICALL Java_local_musica_player_Tone_preset(
    JNIEnv *env, jclass cls, jint index, jintArray output) {
    jint values[7];
    uint8_t label[64];
    if (!output || (*env)->GetArrayLength(env, output) != 7 || !eq_preset(index, values, label)) return NULL;
    (*env)->SetIntArrayRegion(env, output, 0, 7, values);
    return (*env)->NewStringUTF(env, (char *)label);
}

JNIEXPORT jint JNICALL Java_local_musica_player_Tone_size(JNIEnv *env, jclass cls) {
    return (jint)eq_size();
}

static void *filter_state(JNIEnv *env, jobject buffer) {
    if (!buffer || (*env)->GetDirectBufferCapacity(env, buffer) != (jlong)eq_size()) return NULL;
    void *state = (*env)->GetDirectBufferAddress(env, buffer);
    return (uintptr_t)state % 8 == 0 ? state : NULL;
}

JNIEXPORT jboolean JNICALL Java_local_musica_player_Tone_configureFilter(
    JNIEnv *env, jclass cls, jobject buffer, jint rate, jintArray gains, jboolean fresh) {
    void *state = filter_state(env, buffer);
    if (!state || rate <= 0 || rate > 384000 || !gains || (*env)->GetArrayLength(env, gains) != 7) return JNI_FALSE;
    jint db[7];
    (*env)->GetIntArrayRegion(env, gains, 0, 7, db);
    eq_configure(state, rate, db, fresh);
    return JNI_TRUE;
}

JNIEXPORT jboolean JNICALL Java_local_musica_player_Tone_render(
    JNIEnv *env, jclass cls, jobject buffer, jobject output, jint bytes, jint channels) {
    void *state = filter_state(env, buffer);
    if (!state || !output || (channels != 1 && channels != 2) || bytes < 0 ||
        bytes % (2 * channels) != 0 || (*env)->GetDirectBufferCapacity(env, output) < bytes) return JNI_FALSE;
    int16_t *pcm = (*env)->GetDirectBufferAddress(env, output);
    if (!pcm || (uintptr_t)pcm % 2) return JNI_FALSE;
    return eq_render(state, pcm, bytes/2, channels);
}
