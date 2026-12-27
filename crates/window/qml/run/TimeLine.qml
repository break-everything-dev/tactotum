pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// The time of a run from left to right, on the same line as the day. Every step is a touch on it; the fingertip
// is where one looks.
Item {
    id: line

    required property var steps
    // From 0 to 1.
    property real share: 0
    property int chosen: -1
    // Whether every place on it can be looked at, or only the steps.
    property bool free: false
    // How long all of it is, in milliseconds, if that is not what the shares of the steps were counted with.
    property real length: 0

    signal stepAsked(int index)
    signal asked(real share)

    readonly property real room: width - tip.width

    implicitHeight: Theme.sized(44)
    Accessible.role: Accessible.Slider
    Accessible.name: "Time"

    Rectangle {
        x: tip.width / 2 - radius
        anchors.verticalCenter: parent.verticalCenter
        width: line.room + 2 * radius
        height: Theme.stroke
        radius: height / 2
        color: Theme.ahead
    }

    Rectangle {
        x: tip.width / 2 - radius
        anchors.verticalCenter: parent.verticalCenter
        width: line.room * line.share + 2 * radius
        height: Theme.stroke
        radius: height / 2
        color: Theme.trace
    }

    MouseArea {
        anchors.fill: parent
        enabled: line.free
        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
        onPressed: mouse => line.asked(Math.max(0, Math.min(1, (mouse.x - tip.width / 2) / line.room)))
        onPositionChanged: mouse => line.asked(Math.max(0, Math.min(1, (mouse.x - tip.width / 2) / line.room)))
    }

    Repeater {
        model: Rows {
            rows: line.steps
        }

        Pressable {
            id: mark

            required property int index
            required property var row
            readonly property real place: line.length > 0 ? Math.min(1, row.at / line.length) : row.share

            x: tip.width / 2 + line.room * place - width / 2
            anchors.verticalCenter: parent.verticalCenter
            width: Theme.sized(26)
            height: width
            focusPolicy: Qt.NoFocus
            onClicked: line.stepAsked(index)
            Accessible.ignored: true

            background: Item {
                Rectangle {
                    anchors.centerIn: parent
                    width: Theme.sized(mark.hovered ? 22 : 18)
                    height: width
                    radius: width / 2
                    color: mark.row.known ? (mark.place <= line.share + 0.0001 ? Theme.trace : Theme.ahead) : Theme.ground
                    border.width: 3
                    border.color: mark.place <= line.share + 0.0001 ? Theme.trace : Theme.edge
                }
            }

            HoverHandler {
                cursorShape: Qt.PointingHandCursor
            }
        }
    }

    Touch {
        id: tip

        x: line.room * line.share
        anchors.verticalCenter: parent.verticalCenter
        size: Theme.sized(32)
        how: "now"
    }
}
