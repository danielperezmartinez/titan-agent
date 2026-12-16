//! The soft blink of a session that works: its marker fades and comes back,
//! every one at the same time.

/// One blink, in milliseconds.
const PERIOD_MS: i64 = 2_000;
/// How faint the marker gets.
const FAINTEST: f32 = 0.35;

/// Opacity of the marker at `now_ms`: a cosine, so that it has no jumps.
pub fn pulse(now_ms: i64) -> f32 {
    let turn = now_ms.rem_euclid(PERIOD_MS) as f32 / PERIOD_MS as f32;
    let wave = (turn * std::f32::consts::TAU).cos() * 0.5 + 0.5;
    FAINTEST + (1. - FAINTEST) * wave
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_fades_and_comes_back_without_jumps() {
        assert!((pulse(0) - 1.).abs() < 1e-4);
        assert!((pulse(1_000) - FAINTEST).abs() < 1e-4);
        assert!((pulse(4_000) - 1.).abs() < 1e-4);
        for at in (0..4_000).step_by(100) {
            assert!((pulse(at) - pulse(at + 100)).abs() < 0.11, "{at}");
        }
    }
}
