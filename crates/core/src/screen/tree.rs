//! How the things on a screen belong together: what lies in what, what can be touched, and what can be read on it.

use super::{Node, NodeId, Point, Screen};

/// The relations between the nodes of a screen, worked out once.
#[derive(Debug, Clone)]
pub struct Tree<'a> {
    screen: &'a Screen,
    children: Vec<Vec<NodeId>>,
}

impl Node {
    /// Does something when touched.
    pub const fn touchable(&self) -> bool {
        self.clickable || self.long_clickable || self.checkable || self.editable
    }

    /// What it says itself, without what lies in it. The text is what everybody sees, so it comes first.
    pub fn says(&self) -> &str {
        if self.text.trim().is_empty() { self.description.trim() } else { self.text.trim() }
    }

    /// Its name without the package: `play` for `com.example:id/play`.
    pub fn short_name(&self) -> &str {
        self.name.rsplit('/').next().unwrap_or_default()
    }
}

impl<'a> Tree<'a> {
    /// Looks at a screen.
    pub fn new(screen: &'a Screen) -> Self {
        let mut children = vec![Vec::new(); screen.nodes.len()];
        for (id, node) in screen.iter() {
            // A box comes before what lies in it. Whatever says otherwise is not believed, so there are no circles.
            if let Some(parent) = node.parent.filter(|parent| parent.0 < id.0) {
                children[parent.0 as usize].push(id);
            }
        }
        Self { screen, children }
    }

    /// The screen that it was made from.
    pub const fn screen(&self) -> &'a Screen {
        self.screen
    }

    /// The node with this number.
    pub fn node(&self, id: NodeId) -> Option<&'a Node> {
        self.screen.node(id)
    }

    /// What lies directly in a box.
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        self.children.get(id.0 as usize).map_or(&[], Vec::as_slice)
    }

    /// The box that a node lies in.
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.node(id)?.parent.filter(|parent| parent.0 < id.0)
    }

    /// The boxes around a node, the innermost first.
    pub fn around(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        std::iter::successors(self.parent(id), |at| self.parent(*at))
    }

    /// The node itself and everything in it, from top to bottom.
    pub fn within(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.walk(id, |_| true)
    }

    /// The node itself and what lies in it, but not what can be touched on its own.
    pub fn own(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.walk(id, |node| !node.touchable())
    }

    fn walk<'b>(
        &'b self,
        id: NodeId,
        enter: impl Fn(&Node) -> bool + 'b,
    ) -> impl Iterator<Item = NodeId> + 'b {
        let mut waiting = if self.node(id).is_some() { vec![id] } else { Vec::new() };
        std::iter::from_fn(move || {
            let next = waiting.pop()?;
            let inside = self.children(next).iter().rev().copied();
            waiting.extend(inside.filter(|child| self.node(*child).is_some_and(&enter)));
            Some(next)
        })
    }

    /// The node itself, or the innermost box around it, that does something when touched. A finger on the text of a
    /// button touches the button.
    pub fn touched(&self, id: NodeId) -> Option<NodeId> {
        let touchable = |id: &NodeId| self.node(*id).is_some_and(Node::touchable);
        [id].into_iter().chain(self.around(id)).find(touchable)
    }

    /// What a finger at this place touches: the innermost thing that does something. If several lie over each
    /// other, the one that was drawn last.
    pub fn at(&self, point: Point) -> Option<NodeId> {
        let hit = self.screen.iter().filter(|(_, node)| node.touchable() && node.bounds.contains(point));
        let mut top: Option<NodeId> = None;
        for (id, _) in hit {
            // What comes later lies in or over what came before.
            top = Some(id);
        }
        top
    }

    /// Everything that can be read on a thing, piece by piece, without repetitions. A field that holds a secret
    /// says nothing.
    pub fn texts(&self, id: NodeId) -> Vec<&'a str> {
        let mut texts: Vec<&str> = Vec::new();
        for id in self.own(id) {
            let Some(node) = self.node(id).filter(|node| !node.password) else { continue };
            for text in [node.text.trim(), node.description.trim()] {
                let known = texts.iter().any(|known| known.contains(text));
                if !text.is_empty() && !known {
                    texts.push(text);
                }
            }
        }
        texts
    }

    /// What people would call a thing: what can be read on it, or beside it if it says nothing itself, as with the
    /// switch at the end of a line.
    pub fn label(&self, id: NodeId) -> String {
        let own = self.texts(id);
        let texts = if own.is_empty() { self.beside(id) } else { own };
        texts.join(", ")
    }

    /// What can be read beside a thing that says nothing itself: in the smallest box around it that says something,
    /// if that is a line and not half a page.
    pub fn beside(&self, id: NodeId) -> Vec<&'a str> {
        for around in self.around(id).take(3) {
            let texts = self.texts(around);
            if !texts.is_empty() {
                return if texts.len() <= 4 { texts } else { Vec::new() };
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Rect;

    fn screen() -> Screen {
        let node = |parent: Option<u32>, class: &str, text: &str, bounds: [i32; 4]| Node {
            parent: parent.map(NodeId),
            class: class.into(),
            text: text.into(),
            bounds: Rect { left: bounds[0], top: bounds[1], right: bounds[2], bottom: bounds[3] },
            clickable: matches!(class, "Row" | "Switch" | "Button"),
            checkable: class == "Switch",
            ..Node::default()
        };
        let nodes = vec![
            node(None, "FrameLayout", "", [0, 0, 100, 100]),
            node(Some(0), "Row", "", [0, 0, 100, 20]),
            node(Some(1), "TextView", "Kitchen", [0, 0, 50, 10]),
            node(Some(1), "TextView", "2 lights on", [0, 10, 50, 20]),
            node(Some(1), "Switch", "", [80, 0, 100, 20]),
            node(Some(0), "Button", "Play", [0, 50, 100, 70]),
        ];
        Screen { nodes, ..Screen::default() }
    }

    #[test]
    fn a_text_belongs_to_the_line_that_it_stands_in() {
        let screen = screen();
        let tree = Tree::new(&screen);
        assert_eq!(tree.touched(NodeId(3)), Some(NodeId(1)));
        assert_eq!(tree.label(NodeId(1)), "Kitchen, 2 lights on");
        assert_eq!(tree.touched(NodeId(0)), None);
    }

    #[test]
    fn a_silent_switch_is_called_after_its_line() {
        let screen = screen();
        assert_eq!(Tree::new(&screen).label(NodeId(4)), "Kitchen, 2 lights on");
    }

    #[test]
    fn a_finger_touches_the_innermost_thing() {
        let screen = screen();
        let tree = Tree::new(&screen);
        assert_eq!(tree.at(Point { x: 90, y: 5 }), Some(NodeId(4)));
        assert_eq!(tree.at(Point { x: 10, y: 5 }), Some(NodeId(1)));
        assert_eq!(tree.at(Point { x: 10, y: 30 }), None);
    }

    #[test]
    fn a_node_that_lies_in_itself_is_no_trap() {
        let mut screen = screen();
        screen.nodes[1].parent = Some(NodeId(3));
        screen.nodes[3].parent = Some(NodeId(1));
        screen.nodes[5].parent = Some(NodeId(5));
        let tree = Tree::new(&screen);
        assert_eq!(tree.within(NodeId(0)).count(), 1);
        assert_eq!(tree.around(NodeId(5)).count(), 0);
        assert_eq!(tree.texts(NodeId(99)), Vec::<&str>::new());
    }
}
