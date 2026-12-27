import QtQuick
import QtQuick.Window
import Tactotum

// The phone as it is now, to be touched with the mouse and written on with the keyboard.
Item {
    id: glass

    required property Handset handset
    property string phone: ""
    property bool usable: true
    readonly property bool lying: body.shape < 1

    implicitWidth: Theme.sized(lying ? 520 : 290)
    implicitHeight: body.height

    PhoneGlass {
        id: body

        width: parent.width
        phone: glass.visible && glass.Window.window?.visible ? glass.phone : ""
        longest: 1280

        Words {
            anchors.centerIn: parent
            width: parent.width - 2 * Theme.gap4
            horizontalAlignment: Text.AlignHCenter
            visible: !body.glass.seen && !dark.visible
            color: "#ffffff"
            text: body.glass.trouble !== "" ? body.glass.trouble : "One moment…"
        }

        // Whatever was to be seen last is not there any more.
        Rectangle {
            id: dark

            anchors.fill: parent
            visible: glass.handset.view.asleep !== ""
            color: "#120b07"

            Column {
                anchors.centerIn: parent
                width: parent.width - 2 * Theme.gap4
                spacing: Theme.gap3

                Icon {
                    anchors.horizontalCenter: parent.horizontalCenter
                    name: "moon"
                    size: Theme.sized(28)
                    color: "#e6eff5"
                }

                Words {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    color: "#e6eff5"
                    text: glass.handset.view.asleep
                }

                Button {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: glass.handset.view.busy === "waking" ? "Waking it…" : "Wake it"
                    enabled: glass.handset.view.busy === ""
                    onClicked: glass.handset.wake(true)
                }
            }
        }

        // If something moves on it, it has been woken, by whomever.
        Connections {
            target: body.glass
            enabled: dark.visible

            function onDrawn() {
                glass.handset.lookAgain();
            }
        }

        MouseArea {
            id: finger

            property real downX: 0
            property real downY: 0
            property real since: 0

            anchors.fill: parent
            enabled: glass.usable && !dark.visible
            preventStealing: true
            Accessible.ignored: true
            onPressed: mouse => {
                downX = mouse.x;
                downY = mouse.y;
                since = Date.now();
                trace.begin(mouse.x, mouse.y);
            }
            onPositionChanged: mouse => trace.go(mouse.x, mouse.y)
            onReleased: mouse => {
                trace.end();
                glass.handset.touch(downX / width, downY / height, mouse.x / width, mouse.y / height, Date.now() - since, glass.lying);
                // Not before: the page scrolls to whatever has the keyboard, and the phone would slide away under the finger.
                keys.forceActiveFocus(Qt.MouseFocusReason);
            }
            onCanceled: trace.end()

            WheelHandler {
                property real turned: 0

                // One gesture for every notch, however finely the wheel counts.
                onWheel: event => {
                    turned += event.angleDelta.y;
                    if (Math.abs(turned) >= 120) {
                        glass.handset.press(turned > 0 ? "up" : "down");
                        turned = 0;
                    }
                }
            }
        }

        // The fingertip, where the mouse is held down.
        Touch {
            id: trace

            function begin(x: real, y: real) {
                go(x, y);
                visible = true;
            }
            function go(x: real, y: real) {
                trace.x = x - width / 2;
                trace.y = y - height / 2;
            }
            function end() {
                visible = false;
            }

            visible: false
            how: "now"
            opacity: 0.9
        }
    }

    // Who has the keyboard here writes on the phone.
    Item {
        id: keys

        anchors.fill: parent
        activeFocusOnTab: glass.usable
        Accessible.role: Accessible.EditableText
        Accessible.name: "The phone's screen. What you type goes to the phone."

        readonly property var names: ({
                [Qt.Key_Return]: "enter",
                [Qt.Key_Enter]: "enter",
                [Qt.Key_Backspace]: "backspace",
                [Qt.Key_Escape]: "back",
                [Qt.Key_Home]: "home",
                [Qt.Key_Up]: "up",
                [Qt.Key_Down]: "down",
                [Qt.Key_PageUp]: "up",
                [Qt.Key_PageDown]: "down"
            })

        Keys.onPressed: event => {
            // Tab leads on, and what is pressed together with Ctrl or Alt is meant for the window.
            if (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab || event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))
                return;
            if (event.key in names)
                glass.handset.press(names[event.key]);
            else if (event.text !== "" && event.text >= " ")
                glass.handset.type(event.text);
            else
                return;
            event.accepted = true;
        }

        FocusRing {
            shown: keys.activeFocus
            corner: body.radius
        }
    }
}
