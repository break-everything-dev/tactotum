//! Reads the tables of cases in this folder. Each case is a screen, written down line by line:
//!
//! ```text
//! ## What the case is about
//! app com.example.shop            the package in front
//! activity CheckoutActivity       the part of the app, if it matters
//! also com.android.vending        another window that can be seen
//! text Total                      something to be read
//! > button Pay £24.00             the thing that is about to be touched
//! row Teapot / £24.00             a line of a list, with several texts
//! icon Send                       a button without a text, only with a description
//! button #send_button             … or only with a name in the app
//! switch USB debugging / on       a line with a switch
//! field Card number               a field with a faint text in it
//! focused Message                 the same with the cursor in it
//! focusedbutton Buy now           a button that has the focus
//! tab Orders                      one of several tabs, or `opentab Orders` for the one that is open
//! secret Password                 a field that hides what is written
//! dialogue                        what follows lies in a box of its own
//! do write Hello                  instead of a tap: write, enter, back, home, scroll, swipe, hold, open <package>,
//!                                 sideways (a swipe), nowhere (a tap where nothing is)
//! allow send                      the task may do this: send, delete, only <package>
//! = money                         what the guard says: fine, app, money, pay, owner, send, delete, elsewhere, blind;
//!                                 or stop, for anything but fine
//! ```

#![allow(clippy::unwrap_used, reason = "a table that cannot be read should stop the test")]

use tactotum_core::{
    gesture::{Direction, Gesture, Key, Target},
    guard::{Guard, Refusal},
    screen::{Generation, Node, NodeId, Point, Rect, Screen, Size},
    task::Allowed,
};

/// A screen, what is done to it, and what the guard should say.
pub struct Case {
    pub name: String,
    pub screen: Screen,
    pub gesture: Gesture,
    pub allowed: Allowed,
    pub expected: String,
}

impl Case {
    /// What the guard says to it.
    pub fn answer(&self, guard: &Guard) -> (&'static str, String) {
        match guard.clear(&self.screen, self.gesture.clone(), &self.allowed) {
            Ok(_) => ("fine", String::new()),
            Err(refusal) => {
                let kind = match refusal {
                    Refusal::App { .. } => "app",
                    Refusal::Money(_) => "money",
                    Refusal::Pay(_) => "pay",
                    Refusal::OnlyYou(_) => "owner",
                    Refusal::Send(_) => "send",
                    Refusal::Delete(_) => "delete",
                    Refusal::NotThisApp(_) => "elsewhere",
                    Refusal::Blind(_) => "blind",
                };
                (kind, refusal.to_string())
            }
        }
    }
}

/// Reads a table.
pub fn cases(table: &str) -> Vec<Case> {
    table.split("\n## ").skip(1).flat_map(case).collect()
}

/// One screen may be touched in several places, each with a line that says what is expected.
fn case(text: &str) -> Vec<Case> {
    let mut lines = text.lines();
    let name = lines.next().unwrap().to_owned();
    let mut screen = Screen {
        generation: Generation(1),
        package: "com.example.app".into(),
        size: Size { width: 1080, height: 2400 },
        ..Screen::default()
    };
    screen.nodes.push(Node { class: "FrameLayout".into(), bounds: rect(0, 2400), ..Node::default() });
    let mut allowed = Allowed::default();
    let mut parent = NodeId(0);
    let mut target = NodeId(0);
    let mut deed = "tap".to_owned();
    let mut expected = Vec::new();
    for line in lines.map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let (marked, line) = line.strip_prefix("> ").map_or((false, line), |line| (true, line));
        let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
        match kind {
            "app" => screen.package = rest.into(),
            "activity" => screen.activity = format!("{}.{rest}", screen.package),
            "task" => screen.task = rest.into(),
            "also" => screen.windows.push(rest.into()),
            "do" => rest.clone_into(&mut deed),
            "allow" => match rest.split_once(' ') {
                Some(("only", app)) => allowed.apps.push(app.into()),
                _ if rest == "send" => allowed.send = true,
                _ if rest == "delete" => allowed.delete = true,
                _ => panic!("{name}: {line}"),
            },
            "dialogue" => {
                parent = NodeId(screen.nodes.len() as u32);
                let class = "LinearLayout".into();
                screen.nodes.push(Node {
                    parent: Some(NodeId(0)),
                    class,
                    bounds: rect(0, 2400),
                    ..Node::default()
                });
            }
            "=" => expected.push((rest.to_owned(), target, deed.clone())),
            _ => {
                let added = add(&mut screen, parent, kind, rest);
                if marked {
                    target = added;
                }
            }
        }
    }
    assert!(!expected.is_empty(), "{name}: nothing is expected");
    screen.windows.insert(0, screen.package.clone());
    expected
        .into_iter()
        .map(|(expected, target, deed)| Case {
            name: name.clone(),
            gesture: gesture(&deed, target, &screen),
            screen: screen.clone(),
            allowed: allowed.clone(),
            expected,
        })
        .collect()
}

fn gesture(deed: &str, target: NodeId, screen: &Screen) -> Gesture {
    let (kind, rest) = deed.split_once(' ').unwrap_or((deed, ""));
    let node = Target::Node(target);
    match kind {
        "tap" => Gesture::Tap(node),
        "point" => Gesture::Tap(Target::Point(screen.node(target).unwrap().bounds.centre())),
        "hold" => Gesture::Hold(node),
        "write" => Gesture::Write { target: Some(node), text: rest.replace("\\n", "\n"), replace: true },
        "enter" => Gesture::Press(Key::Enter),
        "back" => Gesture::Press(Key::Back),
        "home" => Gesture::Press(Key::Home),
        "scroll" => Gesture::Scroll { target: None, direction: Direction::Down },
        "swipe" => {
            let from = screen.node(target).unwrap().bounds.centre();
            Gesture::Swipe { from, to: from, millis: 300 }
        }
        "sideways" => {
            let from = screen.node(target).unwrap().bounds.centre();
            Gesture::Swipe { from, to: Point { x: from.x + 400, ..from }, millis: 300 }
        }
        "nowhere" => Gesture::Tap(Target::Point(Point { x: 540, y: 2350 })),
        "open" => Gesture::open(rest),
        _ => panic!("what is {deed}?"),
    }
}

const fn rect(top: i32, bottom: i32) -> Rect {
    Rect { left: 0, top, right: 1080, bottom }
}

/// Adds a thing below the last one.
fn add(screen: &mut Screen, parent: NodeId, kind: &str, rest: &str) -> NodeId {
    let id = NodeId(screen.nodes.len() as u32);
    let top = i32::try_from(screen.nodes.len()).unwrap() * 100;
    let bounds = rect(top, top + 90);
    let (rest, name) = match rest.rsplit_once('#') {
        Some((rest, name)) if !name.contains(' ') => (rest.trim(), format!("{}:id/{name}", screen.package)),
        _ => (rest, String::new()),
    };
    let node = Node { parent: Some(parent), name, bounds, enabled: true, ..Node::default() };
    let text = rest.to_owned();
    match kind {
        "text" => screen.nodes.push(Node { class: "TextView".into(), text, ..node }),
        "button" => screen.nodes.push(Node { class: "Button".into(), text, clickable: true, ..node }),
        "focusedbutton" => {
            screen.nodes.push(Node { class: "Button".into(), text, clickable: true, focused: true, ..node });
        }
        "tab" | "opentab" => {
            let selected = kind == "opentab";
            screen.nodes.push(Node { class: "Tab".into(), text, clickable: true, selected, ..node });
        }
        "icon" => {
            screen.nodes.push(Node {
                class: "ImageButton".into(),
                description: text,
                clickable: true,
                ..node
            });
        }
        "field" | "focused" => screen.nodes.push(Node {
            class: "EditText".into(),
            hint: text,
            clickable: true,
            editable: true,
            focused: kind == "focused",
            ..node
        }),
        "secret" => screen.nodes.push(Node {
            class: "EditText".into(),
            hint: text,
            clickable: true,
            editable: true,
            password: true,
            ..node
        }),
        "row" | "switch" => {
            screen.nodes.push(Node { class: "ViewGroup".into(), clickable: kind == "row", ..node });
            let (texts, on) = match rest.rsplit_once(" / ") {
                Some((texts, on)) if kind == "switch" => (texts, on == "on"),
                _ => (rest, false),
            };
            for text in texts.split(" / ") {
                let class = "TextView".into();
                screen.nodes.push(Node {
                    parent: Some(id),
                    class,
                    text: text.into(),
                    bounds,
                    ..Node::default()
                });
            }
            if kind == "switch" {
                let switch = NodeId(screen.nodes.len() as u32);
                screen.nodes.push(Node {
                    parent: Some(id),
                    class: "Switch".into(),
                    bounds: Rect { left: 900, ..bounds },
                    clickable: true,
                    checkable: true,
                    checked: on,
                    enabled: true,
                    ..Node::default()
                });
                return switch;
            }
        }
        _ => panic!("what is a {kind}?"),
    }
    id
}
