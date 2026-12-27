import QtQuick
import Tactotum

// One step of a run, on a small line of its own.
Item {
    id: line

    // With `what`, `touched`, `above` and `below`.
    required property var step

    implicitHeight: words.height + Theme.gap2

    Rectangle {
        visible: line.step.above
        x: (Theme.sized(12) - width) / 2
        width: Theme.sized(4)
        height: dot.y + dot.height / 2
        color: Theme.trace
    }

    Rectangle {
        visible: line.step.below
        x: (Theme.sized(12) - width) / 2
        y: dot.y + dot.height / 2
        width: Theme.sized(4)
        height: parent.height - y
        color: Theme.trace
    }

    Rectangle {
        id: dot

        y: Math.round((words.font.pixelSize * 1.3 - height) / 2)
        width: Theme.sized(12)
        height: width
        radius: width / 2
        color: line.step.busy ? Theme.tip : Theme.trace
        border.width: line.step.busy ? 2 : 0
        border.color: Theme.trace
    }

    Words {
        id: words

        x: Theme.sized(26)
        width: parent.width - x
        text: line.step.what
        font: line.step.busy ? Theme.strong : Theme.body
        maximumLineCount: 2
        elide: Text.ElideRight
    }
}
