pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// Nine dots, over which a pattern is drawn as on the phone. The dots are counted from the upper left.
Item {
    id: pad

    property string pattern: ""

    signal drawn(string pattern)

    readonly property real cell: width / 3

    implicitWidth: Theme.sized(168)
    implicitHeight: width
    Accessible.role: Accessible.Graphic
    Accessible.name: "Draw the pattern here, or write its dots as numbers in the field"

    function dot(x: real, y: real): int {
        const column = Math.floor(x / cell);
        const row = Math.floor(y / cell);
        if (column < 0 || column > 2 || row < 0 || row > 2)
            return 0;
        const away = Math.hypot(x - (column + 0.5) * cell, y - (row + 0.5) * cell);
        return away < cell * 0.38 ? row * 3 + column + 1 : 0;
    }

    function add(dot: int) {
        if (dot > 0 && !pattern.includes(String(dot)))
            pattern += dot;
    }

    Rectangle {
        anchors.fill: parent
        radius: Theme.corner
        color: Theme.well
        border.width: Theme.line
        border.color: Theme.edge
    }

    Repeater {
        model: Math.max(0, pad.pattern.length - 1)

        Rectangle {
            id: stroke

            required property int index
            readonly property int from: Number(pad.pattern[index]) - 1
            readonly property int to: Number(pad.pattern[index + 1]) - 1
            readonly property real fromX: (from % 3 + 0.5) * pad.cell
            readonly property real fromY: (Math.floor(from / 3) + 0.5) * pad.cell
            readonly property real toX: (to % 3 + 0.5) * pad.cell
            readonly property real toY: (Math.floor(to / 3) + 0.5) * pad.cell

            x: fromX - radius
            y: fromY - radius
            width: Math.hypot(toX - fromX, toY - fromY) + 2 * radius
            height: Theme.sized(10)
            radius: height / 2
            color: Theme.trace
            transform: Rotation {
                origin.x: stroke.radius
                origin.y: stroke.radius
                angle: Math.atan2(stroke.toY - stroke.fromY, stroke.toX - stroke.fromX) * 180 / Math.PI
            }
        }
    }

    Repeater {
        model: 9

        Rectangle {
            required property int index
            readonly property bool hit: pad.pattern.includes(String(index + 1))

            x: (index % 3 + 0.5) * pad.cell - width / 2
            y: (Math.floor(index / 3) + 0.5) * pad.cell - height / 2
            width: Theme.sized(hit ? 22 : 12)
            height: width
            radius: width / 2
            color: hit ? Theme.tip : Theme.edge
            border.width: hit ? 3 : 0
            border.color: Theme.trace
        }
    }

    MouseArea {
        anchors.fill: parent
        preventStealing: true
        onPressed: mouse => {
            pad.pattern = "";
            pad.add(pad.dot(mouse.x, mouse.y));
        }
        onPositionChanged: mouse => pad.add(pad.dot(mouse.x, mouse.y))
        onReleased: pad.drawn(pad.pattern)
    }
}
