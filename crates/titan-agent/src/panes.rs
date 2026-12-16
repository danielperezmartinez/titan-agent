//! Sizes of the panes the user resizes by dragging their edge, without a
//! window: limits, the drag and the file that keeps them.

use std::collections::BTreeMap;

/// A pane that can be resized.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pane {
    /// Its name in the settings file.
    pub name: &'static str,
    pub default: f32,
    pub min: f32,
    pub max: f32,
    /// What the rest of the window keeps at least.
    pub rest: f32,
}

/// The edge of the pane that is dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    /// Whether it is dragged sideways.
    pub fn sideways(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }

    fn grows(self) -> f32 {
        match self {
            Edge::Right | Edge::Bottom => 1.,
            Edge::Left | Edge::Top => -1.,
        }
    }

    /// What to remember when a pane of `size` is caught at `at`…
    pub fn grab(self, size: f32, at: f32) -> f32 {
        size - self.grows() * at
    }

    /// … and its size once the pointer is at `at`.
    pub fn size(self, grab: f32, at: f32) -> f32 {
        grab + self.grows() * at
    }
}

/// The sizes the user chose, by pane name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PaneSizes(BTreeMap<String, f32>);

impl PaneSizes {
    /// An unreadable file leaves every pane as it comes.
    pub fn parse(text: &str) -> PaneSizes {
        PaneSizes(serde_json::from_str(text).unwrap_or_default())
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&self.0).unwrap_or_default()
    }

    pub fn set(&mut self, pane: &Pane, size: f32) {
        let size = size.clamp(pane.min, pane.max).round();
        self.0.insert(pane.name.into(), size);
    }

    pub fn reset(&mut self, pane: &Pane) {
        self.0.remove(pane.name);
    }

    /// Whether the user closed it.
    pub fn closed(&self, pane: &Pane) -> bool {
        self.0.contains_key(&closed_key(pane))
    }

    pub fn toggle(&mut self, pane: &Pane) {
        let key = closed_key(pane);
        if self.0.remove(&key).is_none() {
            self.0.insert(key, 1.);
        }
    }

    /// Whether it fits in a window of `window` pixels.
    pub fn fits(pane: &Pane, window: f32) -> bool {
        window - pane.rest >= pane.min
    }

    /// The size to paint in a window of `window` pixels: the chosen one
    /// comes back when a window that was too small grows again.
    pub fn size(&self, pane: &Pane, window: f32) -> f32 {
        let max = (window - pane.rest).clamp(pane.min, pane.max);
        let chosen = self.0.get(pane.name).copied().unwrap_or(pane.default);
        chosen.clamp(pane.min, max)
    }
}

/// The file only has numbers: a closed pane is one more key in it.
fn closed_key(pane: &Pane) -> String {
    format!("{}-closed", pane.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANE: Pane = Pane {
        name: "tree",
        default: 340.,
        min: 240.,
        max: 640.,
        rest: 480.,
    };

    #[test]
    fn sizes_have_limits_and_survive_the_file() {
        let mut sizes = PaneSizes::default();
        assert_eq!(sizes.size(&PANE, 1440.), 340.);
        sizes.set(&PANE, 900.);
        assert_eq!(sizes.size(&PANE, 1440.), 640.);
        assert_eq!(sizes.size(&PANE, 1000.), 520.);
        assert_eq!(sizes.size(&PANE, 300.), 240.);
        assert_eq!(PaneSizes::parse(&sizes.to_json()), sizes);
        assert_eq!(PaneSizes::parse("{rota"), PaneSizes::default());
        sizes.reset(&PANE);
        assert_eq!(sizes.size(&PANE, 1440.), 340.);
    }

    #[test]
    fn a_closed_pane_keeps_its_size() {
        let mut sizes = PaneSizes::default();
        sizes.set(&PANE, 400.);
        sizes.toggle(&PANE);
        assert!(PaneSizes::parse(&sizes.to_json()).closed(&PANE));
        sizes.toggle(&PANE);
        assert!(!sizes.closed(&PANE));
        assert_eq!(sizes.size(&PANE, 1440.), 400.);
        assert!(PaneSizes::fits(&PANE, 720.));
        assert!(!PaneSizes::fits(&PANE, 719.));
    }

    #[test]
    fn each_edge_grows_its_way() {
        for (edge, size) in [(Edge::Right, 390.), (Edge::Left, 290.)] {
            let grab = edge.grab(340., 342.);
            assert_eq!(edge.size(grab, 342.), 340.);
            assert_eq!(edge.size(grab, 392.), size);
        }
        assert!(!Edge::Top.sideways());
    }
}
