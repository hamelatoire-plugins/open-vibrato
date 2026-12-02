---
status: accepted (built)
---

# Two LFO shapes: a smooth sine and a flipping triangle

The shape switch has two settings, with the same generic names as the rest of the family:

- **Sine:** the delay moves as a sine, so the pitch follows a cosine and glides up and down. The wobble of a singer's or a violinist's vibrato.
- **Triangle:** the delay ramps up and down at a steady speed, so the pitch sits sharp for half a cycle and flat for the other half, flipping at the turns. Quicker and choppier, the shake of a tremolo-arm.

The sweep is worked out from the shape (ADR 0004), so the depth in cents means the same peak in both.

## Considered Options

- **More shapes (square, random, sample and hold):** a square delay would click, and a random one is a different effect. Two covers a vibrato.
- **A shape knob morphing from sine to triangle:** one more knob to make something in between that's hard to tell apart from either.

## Consequences

- The shape's `#[id]`s (`sine`, `triangle`) are saved by hosts. Add new shapes beside them rather than renaming.
