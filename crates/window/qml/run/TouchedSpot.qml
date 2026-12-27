import QtQuick
import Tactotum

// Where the finger went on the glass, and what it touched. Its parent is the glass.
Item {
    id: mark

    // With shares of the glass, or nothing.
    property var spot: null

    anchors.fill: parent
    visible: spot !== null && spot !== undefined

    Rectangle {
        visible: (mark.spot?.wide ?? 0) > 0
        x: Math.round((mark.spot?.left ?? 0) * mark.width) - 3
        y: Math.round((mark.spot?.top ?? 0) * mark.height) - 3
        width: Math.round((mark.spot?.wide ?? 0) * mark.width) + 6
        height: Math.round((mark.spot?.high ?? 0) * mark.height) + 6
        radius: 6
        color: "transparent"
        border.width: 3
        border.color: "#2b1a11"

        Rectangle {
            anchors.fill: parent
            anchors.margins: 1
            radius: 5
            color: "transparent"
            border.width: 1
            border.color: "#f59fa2"
        }
    }

    Touch {
        x: (mark.spot?.x ?? 0) * mark.width - width / 2
        y: (mark.spot?.y ?? 0) * mark.height - height / 2
        size: Theme.sized(24)
        how: "now"
        opacity: 0.92
    }
}
