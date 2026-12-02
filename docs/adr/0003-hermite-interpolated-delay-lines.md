---
status: accepted (built)
---

# Modulated delays are read with 4-point Hermite interpolation

A vibrato moves its delay continuously, so every read lands between two samples. Rounding to the nearest sample makes the pitch step and crackle (zipper noise), and linear interpolation dulls the highs by an amount that changes as the delay moves, which comes out as a faint warble of brightness. `src/delay.rs` reads the signal with 4-point, 3rd-order Hermite (Catmull-Rom) interpolation: smooth, flat enough across the audio band for delays that move a few milliseconds, cheap (a handful of multiplies per channel) and stateless. It returns the stored sample exactly at a whole delay, which is what makes a zero-depth vibrato an exact delayed copy.

## Considered Options

- **Linear interpolation:** cheapest, but the moving high-frequency loss is audible on bright material.
- **First-order allpass interpolation:** flat magnitude, but it's recursive, so it needs state, and a delay that jumps (a depth change) leaves a transient in it.
- **Windowed-sinc or oversampling:** cleanest, but much more expensive for something the ear can't tell apart at vibrato depths.

## Consequences

- The delay is clamped to at least 1 sample, because Hermite needs one sample newer than the one it starts from. Delays are 1 ms or longer anyway.
- The buffer is a power of two, sized in `Vibrato::new` from the longest delay the sweep can reach (`BASE_DELAY_MS + MAX_SWEEP_MS`), so nothing allocates while processing.
