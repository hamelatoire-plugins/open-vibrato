//! A delay line read at a fractional delay with 4-point, 3rd-order Hermite interpolation
//! (ADR 0003), and the small filters around it.

/// Anything quieter than this is flushed to zero, so feedback tails and filter states never
/// decay into denormals.
pub const FLUSH: f32 = 1e-20;

#[inline]
pub fn flush(x: f32) -> f32 {
    if x.abs() < FLUSH {
        0.0
    } else {
        x
    }
}

/// A circular buffer whose length is a power of two, written one sample at a time.
#[derive(Clone, Debug)]
pub struct DelayLine {
    buffer: Vec<f32>,
    mask: usize,
    /// Where the newest sample is.
    write: usize,
}

impl DelayLine {
    /// A line that can be read up to `max_delay` samples back.
    pub fn new(max_delay: usize) -> Self {
        // Hermite reads one sample further back than the delay, and one sample nearer.
        let len = (max_delay + 4).next_power_of_two();
        Self { buffer: vec![0.0; len], mask: len - 1, write: 0 }
    }

    /// The longest delay `read` accepts, in samples.
    pub fn max_delay(&self) -> f32 {
        (self.buffer.len() - 4) as f32
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write = 0;
    }

    #[inline]
    pub fn push(&mut self, x: f32) {
        self.write = (self.write + 1) & self.mask;
        self.buffer[self.write] = x;
    }

    #[inline]
    fn at(&self, back: usize) -> f32 {
        self.buffer[self.write.wrapping_sub(back) & self.mask]
    }

    /// The signal `delay` samples ago, where the newest sample is 0 samples ago. The delay is
    /// clamped to 1 sample or more, so the interpolator never needs a sample from the future.
    /// At a whole number of samples it returns that sample exactly.
    #[inline]
    pub fn read(&self, delay: f32) -> f32 {
        // Written so a NaN delay lands on 1 sample too.
        let delay = if delay >= 1.0 { delay.min(self.max_delay()) } else { 1.0 };
        let whole = delay.floor();
        let t = delay - whole;
        let i = whole as usize;
        // x0 is the sample `i` back; xm1 is one newer, x1 and x2 older.
        let xm1 = self.at(i - 1);
        let x0 = self.at(i);
        let x1 = self.at(i + 1);
        let x2 = self.at(i + 2);
        hermite(xm1, x0, x1, x2, t)
    }
}

/// The 4-point, 3rd-order Hermite (Catmull-Rom) interpolation between `x0` (t = 0) and `x1`
/// (t = 1).
#[inline]
pub fn hermite(xm1: f32, x0: f32, x1: f32, x2: f32, t: f32) -> f32 {
    let c1 = 0.5 * (x1 - xm1);
    let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
    let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
    ((c3 * t + c2) * t + c1) * t + x0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_delays_are_exact() {
        let mut line = DelayLine::new(100);
        for i in 0..200 {
            line.push(i as f32);
            for d in 1..50 {
                let expected = (i as f32 - d as f32).max(0.0);
                if i >= d {
                    assert_eq!(line.read(d as f32), expected);
                }
            }
        }
    }

    #[test]
    fn fractional_delays_interpolate_a_ramp_exactly() {
        // Hermite reproduces straight lines (and quadratics) exactly.
        let mut line = DelayLine::new(64);
        for i in 0..100 {
            line.push(i as f32 * 0.5);
        }
        for k in 0..40 {
            let d = 1.0 + k as f32 * 0.37;
            assert!((line.read(d) - (99.0 - d) * 0.5).abs() < 1e-4, "{d}");
        }
    }

    #[test]
    fn delay_is_clamped_to_the_buffer() {
        let mut line = DelayLine::new(16);
        line.push(1.0);
        assert!(line.read(0.0).is_finite());
        assert!(line.read(1e9).is_finite());
        assert!(line.read(f32::NAN).is_finite());
    }
}
