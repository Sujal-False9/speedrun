//! Widget positions and sizes (Dock.tsx:9-43, 132-144). Remembered like Game Bar; which widgets
//! are open and pinned is not.

use app_core::tokens::dock::{bar as bt, widget as wt};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The two widgets (Dock.tsx:9, `IDS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetId {
    Focus,
    Clipboard,
}

impl WidgetId {
    pub const ALL: [WidgetId; 2] = [WidgetId::Focus, WidgetId::Clipboard];

    pub const fn index(self) -> usize {
        match self {
            WidgetId::Focus => 0,
            WidgetId::Clipboard => 1,
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            WidgetId::Focus => "Focus",
            WidgetId::Clipboard => "Clipboard",
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            WidgetId::Focus => "focus",
            WidgetId::Clipboard => "clipboard",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pos {
    pub x: f32,
    pub y: f32,
}

/// `h: None` is auto height (`null` in the JSON).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Size {
    pub w: f32,
    pub h: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PerWidget<T> {
    pub focus: T,
    pub clipboard: T,
}

impl<T> PerWidget<T> {
    pub fn get(&self, id: WidgetId) -> &T {
        match id {
            WidgetId::Focus => &self.focus,
            WidgetId::Clipboard => &self.clipboard,
        }
    }
    pub fn get_mut(&mut self, id: WidgetId) -> &mut T {
        match id {
            WidgetId::Focus => &mut self.focus,
            WidgetId::Clipboard => &mut self.clipboard,
        }
    }
}

/// `localStorage['raycast-clone:dock-geometry-v2']`: `{pos:{focus:{x,y},clipboard:{x,y}},
/// size:{focus:{w,h},clipboard:{w,h}}}`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DockGeometry {
    pub pos: PerWidget<Pos>,
    pub size: PerWidget<Size>,
}

/// The Electron storage key, for the host that persists [`DockGeometry`].
pub const STORAGE_KEY: &str = "raycast-clone:dock-geometry-v2";

impl DockGeometry {
    /// `defaultGeometry()` (Dock.tsx:20-31) for a `vw` x `vh` window.
    pub fn defaults(vw: f32) -> Self {
        let focus_x = wt::DEFAULT_X_MARGIN.max(js_round(vw / 2.0 - bt::CENTER_HALF_WIDTH));
        let focus_y = bt::TOP + bt::HEIGHT + 8.0;
        let clipboard_x = wt::DEFAULT_X_MARGIN.max(vw - wt::DEFAULT_WIDTH_CLIPBOARD - wt::CLIPBOARD_RIGHT_GAP);
        let clipboard_y = focus_y + if clipboard_x >= focus_x + wt::DEFAULT_WIDTH_FOCUS + 20.0 { 8.0 } else { 208.0 };
        DockGeometry {
            pos: PerWidget { focus: Pos { x: focus_x, y: focus_y }, clipboard: Pos { x: clipboard_x, y: clipboard_y } },
            size: PerWidget {
                focus: Size { w: wt::DEFAULT_WIDTH_FOCUS, h: None },
                clipboard: Size { w: wt::DEFAULT_WIDTH_CLIPBOARD, h: None },
            },
        }
    }

    /// `loadGeometry()` (Dock.tsx:34-43): saved values merged over the defaults per widget, only
    /// when both `pos` and `size` are present. Bad JSON or a missing half gives the defaults.
    /// A widget entry that doesn't parse keeps its default (JS would spread it in as is).
    pub fn load(json: Option<&str>, vw: f32) -> Self {
        let mut g = Self::defaults(vw);
        let Some(Ok(Value::Object(v))) = json.map(serde_json::from_str::<Value>) else { return g };
        let (Some(Value::Object(pos)), Some(Value::Object(size))) = (v.get("pos"), v.get("size")) else { return g };
        for id in WidgetId::ALL {
            if let Some(p) = pos.get(id.key()).and_then(|p| serde_json::from_value::<Pos>(p.clone()).ok()) {
                *g.pos.get_mut(id) = p;
            }
            if let Some(s) = size.get(id.key()).and_then(|s| serde_json::from_value::<Size>(s.clone()).ok()) {
                *g.size.get_mut(id) = s;
            }
        }
        g
    }

    /// `JSON.stringify(geometry)`.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "null".into())
    }

    /// `move` (Dock.tsx:132-137): `x` in `[0, vw - w]`, `y` in `[0, vh - 40]`.
    pub fn move_to(&mut self, id: WidgetId, p: Pos, vw: f32, vh: f32) {
        let w = self.size.get(id).w;
        let x = 0f32.max((vw - w).min(p.x));
        let y = 0f32.max((vh - 40.0).min(p.y));
        *self.pos.get_mut(id) = Pos { x, y };
    }

    /// `resize` (Dock.tsx:139-144): at least 240 x 120, at most to the window edge from the origin.
    pub fn resize(&mut self, id: WidgetId, s: Size, vw: f32, vh: f32) {
        let p = *self.pos.get(id);
        let w = wt::MIN_WIDTH.max((vw - p.x).min(s.w));
        let h = s.h.map(|h| wt::MIN_HEIGHT.max((vh - p.y).min(h)));
        *self.size.get_mut(id) = Size { w, h };
    }
}

/// JS `Math.round`.
fn js_round(x: f32) -> f32 {
    (x + 0.5).floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_at_1440() {
        let g = DockGeometry::defaults(1440.0);
        assert_eq!(g.pos.focus, Pos { x: 364.0, y: 88.0 });
        assert_eq!(g.pos.clipboard, Pos { x: 1072.0, y: 96.0 });
        assert_eq!(g.size.focus, Size { w: 300.0, h: None });
    }

    #[test]
    fn narrow_screen_stacks_clipboard() {
        let g = DockGeometry::defaults(650.0);
        assert_eq!(g.pos.focus.x, 8.0);
        assert_eq!(g.pos.clipboard, Pos { x: 282.0, y: 296.0 });
        assert_eq!(DockGeometry::defaults(800.0).pos.clipboard.y, 96.0);
    }

    #[test]
    fn load_merges_and_round_trips() {
        let g = DockGeometry::load(Some(r#"{"pos":{"focus":{"x":10,"y":20}},"size":{"clipboard":{"w":400,"h":300}}}"#), 1440.0);
        assert_eq!(g.pos.focus, Pos { x: 10.0, y: 20.0 });
        assert_eq!(g.pos.clipboard.x, 1072.0);
        assert_eq!(g.size.clipboard, Size { w: 400.0, h: Some(300.0) });
        assert_eq!(DockGeometry::load(Some(&g.to_json()), 1440.0), g);
        assert_eq!(DockGeometry::load(Some("{\"pos\":{}}"), 1440.0), DockGeometry::defaults(1440.0));
        assert_eq!(DockGeometry::load(Some("nope"), 1440.0), DockGeometry::defaults(1440.0));
        assert!(g.to_json().contains("\"h\":null"));
    }

    #[test]
    fn clamps() {
        let mut g = DockGeometry::defaults(1440.0);
        g.move_to(WidgetId::Focus, Pos { x: -50.0, y: 2000.0 }, 1440.0, 900.0);
        assert_eq!(g.pos.focus, Pos { x: 0.0, y: 860.0 });
        g.move_to(WidgetId::Focus, Pos { x: 5000.0, y: 10.0 }, 1440.0, 900.0);
        assert_eq!(g.pos.focus.x, 1140.0);
        g.resize(WidgetId::Focus, Size { w: 10.0, h: Some(10.0) }, 1440.0, 900.0);
        assert_eq!(g.size.focus, Size { w: 240.0, h: Some(120.0) });
    }
}
