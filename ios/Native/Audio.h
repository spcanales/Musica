#include <MediaToolbox/MediaToolbox.h>
#include <stdbool.h>
#include <stdint.h>
void analyse_pcm(const float *samples, size_t count, size_t rate, float *output);
int64_t mix_at(int64_t end, int64_t fade, float a, float phaseA, float b, float phaseB);
bool eq_preset(int32_t index, int32_t *bands, uint8_t *name);
void musica_gains(const int8_t *bands);
MTAudioProcessingTapRef musica_tap(void) CF_RETURNS_RETAINED;
#if DEBUG
uint64_t musica_rendered(void);
#endif
