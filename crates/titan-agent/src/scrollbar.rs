//! Geometry of a vertical scroll bar, without a window. Lengths in logical
//! pixels; `scrolled` is how far the content is from its start.

/// The shortest thumb, so it can always be caught.
const MIN_THUMB: f32 = 28.;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thumb {
    pub top: f32,
    pub len: f32,
    track: f32,
    hidden: f32,
}

/// The thumb on a `track` as tall as the view, with `hidden` pixels of
/// content out of it; `None` when everything fits.
pub fn thumb(track: f32, hidden: f32, scrolled: f32) -> Option<Thumb> {
    if hidden < 1. || track <= MIN_THUMB {
        return None;
    }
    let len = (track * track / (track + hidden)).max(MIN_THUMB);
    let top = (scrolled / hidden).clamp(0., 1.) * (track - len);
    Some(Thumb {
        top,
        len,
        track,
        hidden,
    })
}

impl Thumb {
    pub fn contains(&self, y: f32) -> bool {
        (self.top..self.top + self.len).contains(&y)
    }

    /// How far the content is scrolled with the thumb's top at `top`.
    pub fn scrolled_at(&self, top: f32) -> f32 {
        (top / (self.track - self.len)).clamp(0., 1.) * self.hidden
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumb_follows_the_content_and_back() {
        assert_eq!(thumb(400., 0., 0.), None);
        let start = thumb(400., 400., 0.).unwrap();
        assert_eq!((start.top, start.len), (0., 200.));
        let end = thumb(400., 400., 400.).unwrap();
        assert_eq!(end.top, 200.);
        assert!(end.contains(200.) && !end.contains(199.));
        assert_eq!(start.scrolled_at(100.), 200.);
        assert_eq!(start.scrolled_at(-50.), 0.);
        assert_eq!(start.scrolled_at(900.), 400.);
        // A very long content keeps a thumb that can be caught.
        assert_eq!(thumb(400., 100_000., 0.).unwrap().len, MIN_THUMB);
    }
}
