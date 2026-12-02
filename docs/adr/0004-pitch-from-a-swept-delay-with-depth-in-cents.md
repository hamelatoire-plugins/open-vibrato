---
status: accepted (built)
---

# Pitch comes from a swept delay, with Depth in cents, and there is no dry signal

A vibrato is a pitch that wobbles, and the cheapest honest way to get one is the way a Doppler shift does: read a delay line at a delay that moves. A delay shrinking by a fraction *r* of a sample per sample plays the signal *r* faster, so the pitch rises by that ratio, and a delay growing lowers it. The delay is `0.5 ms + Sweep × (LFO + 1) / 2`, and the output is only that delayed signal: no dry path and no Mix knob, because mixing the dry signal back in is what turns a vibrato into a chorus (Open Chorus does that).

**Depth is in cents, not in milliseconds.** The pitch change is the speed the delay moves at, which is the sweep times the LFO's rate, so a depth in ms would give a deeper vibrato at a faster rate and a very different one at 0.5 Hz and 12 Hz. The engine works out the sweep from the rate instead: for a peak pitch change of *c* cents upwards, `ratio = 2^(c/1200) - 1`, and the sweep is `ratio / (π × rate)` for the sine (its steepest slope is π × sweep × rate) and `ratio / (2 × rate)` for the triangle (a steady slope of 2 × sweep × rate). Depth 30 cents then sounds equally deep at 3 Hz and at 7 Hz, and at a synced rate, where the engine takes the Hz from the host's tempo. The sweep follows changes in depth and rate through a 30 ms one-pole, so turning a knob doesn't click.

**The sweep is capped at 40 ms.** A slow LFO at a deep setting asks for a long sweep (100 cents at 0.5 Hz needs 37 ms; at 0.2 Hz synced, over 90 ms). The delay line is sized for 40.5 ms, and a request beyond the cap gets a shallower vibrato instead of an echo. The free rate starts at 0.5 Hz so the cap only bites at synced rates of a bar or longer.

**There is no latency to report, and none to hide.** The signal is on average `0.5 ms + Sweep / 2` late, up to about 20 ms at the deepest, slowest settings, and that changes with the knobs, so `activate` reports 0 samples. For a vibrato on a part that plays alone or on a bus it doesn't matter; on a track layered with a dry copy of itself, use the phase or delay controls of the host.

## Considered Options

- **Depth in milliseconds:** the textbook form and the one chorus and flanger use, but it makes the loudest knob mean something different at every rate.
- **A Mix knob:** it makes a doubler or a chorus, which Open Chorus already is. A vibrato is wet only.
- **A pitch shifter (Open Pitch Shifter's engine):** it wouldn't wobble the same way, and costs far more than a read at a moving delay.

## Consequences

- `the_peak_pitch_change_is_the_depth_whatever_the_rate` checks the peak against the depth at 2, 5 and 12 Hz in both shapes, and `a_sine_comes_out_at_the_shifted_pitch` measures a 5 kHz tone's frequency from its zero crossings at the steepest point of the sweep.
- Down, the cents scale is logarithmic, so the way down is a little wider than the way up (about 41 cents at a depth of 40).
- Depth 0 is a plain 0.5 ms delayed copy, exact to the bit (`depth_zero_is_a_pure_delayed_copy`).
