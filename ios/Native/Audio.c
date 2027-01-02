#include "Audio.h"
#include <stdlib.h>
#include <stdatomic.h>

void *musica_filter_create(uint32_t rate);
void musica_filter_free(void *filter);
void musica_process(void *filter, float *left, float *right, size_t frames,
                    size_t stride, uint64_t gains, bool reset);

typedef struct { void *filter; unsigned channels; bool planar; } Deck;
static _Atomic uint64_t curve;
#if DEBUG
static _Atomic uint64_t rendered;
uint64_t musica_rendered(void) { return atomic_load(&rendered); }
#endif

// One snapshot for both players. Never wait on the UI from the render callback.
void musica_gains(const int8_t *bands) {
    uint64_t value = 0;
    for (unsigned i = 0; i < 7; ++i) value |= (uint64_t)(uint8_t)bands[i] << (8*i);
    atomic_store_explicit(&curve, value, memory_order_relaxed);
}
static void setup(MTAudioProcessingTapRef tap, void *info, void **storage) {
    *storage = info;
}
static void release_state(MTAudioProcessingTapRef tap) {
    Deck *deck = MTAudioProcessingTapGetStorage(tap);
    musica_filter_free(deck->filter);
    deck->filter = NULL;
}
static void finalize(MTAudioProcessingTapRef tap) {
    release_state(tap);
    free(MTAudioProcessingTapGetStorage(tap));
}
static void prepare(MTAudioProcessingTapRef tap, CMItemCount max, const AudioStreamBasicDescription *f) {
    Deck *deck = MTAudioProcessingTapGetStorage(tap);
    release_state(tap);
    if (f->mFormatID != kAudioFormatLinearPCM || !(f->mFormatFlags & kAudioFormatFlagIsFloat)
        || f->mBitsPerChannel != 32 || f->mSampleRate < 8000 || f->mSampleRate > 192000
        || f->mChannelsPerFrame < 1 || f->mChannelsPerFrame > 2) return;
    deck->planar = (f->mFormatFlags & kAudioFormatFlagIsNonInterleaved) != 0;
    deck->channels = f->mChannelsPerFrame;
    if (f->mBytesPerFrame != 4 * (deck->planar ? 1 : deck->channels)) return;
    deck->filter = musica_filter_create((uint32_t)f->mSampleRate);
}
static void process(MTAudioProcessingTapRef tap, CMItemCount frames, MTAudioProcessingTapFlags flags,
                    AudioBufferList *list, CMItemCount *actual, MTAudioProcessingTapFlags *out) {
    if (MTAudioProcessingTapGetSourceAudio(tap, frames, list, out, NULL, actual) != noErr) {
        *actual = 0;
        return;
    }
    Deck *d = MTAudioProcessingTapGetStorage(tap);
    if (!d->filter || *actual <= 0 || list->mNumberBuffers != (d->planar ? d->channels : 1)) return;
    size_t stride = d->planar ? 1 : d->channels;
    for (unsigned i = 0; i < list->mNumberBuffers; ++i) {
        if (!list->mBuffers[i].mData || *actual > list->mBuffers[i].mDataByteSize / (4*stride)) return;
    }
    float *l = list->mBuffers[0].mData;
    float *r = d->channels == 1 ? NULL : (d->planar ? list->mBuffers[1].mData : l+1);
    musica_process(d->filter, l, r, (size_t)*actual, stride,
                   atomic_load_explicit(&curve, memory_order_relaxed),
                   (*out & kMTAudioProcessingTapFlag_StartOfStream) != 0);
#if DEBUG
    atomic_fetch_add_explicit(&rendered, (uint64_t)*actual, memory_order_relaxed);
#endif
}
MTAudioProcessingTapRef musica_tap(void) {
    Deck *d = calloc(1, sizeof(Deck));
    if (!d) return NULL;
    MTAudioProcessingTapCallbacks cb = {kMTAudioProcessingTapCallbacksVersion_0, d, setup,
                                       finalize, prepare, release_state, process};
    MTAudioProcessingTapRef tap = NULL;
    if (MTAudioProcessingTapCreate(NULL, &cb, kMTAudioProcessingTapCreationFlag_PostEffects, &tap)) {
        free(d);
        return NULL;
    }
    return tap;
}
