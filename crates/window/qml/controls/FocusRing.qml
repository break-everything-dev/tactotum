import QtQuick
import Tactotum

// Around whatever has the keyboard. It stands a little away from the thing, so that it is seen on every
// colour.
Rectangle {
    property bool shown: false
    property int away: 2
    // The corners of the thing itself.
    property real corner: Math.min(parent.height / 2, Theme.round)

    anchors.fill: parent
    anchors.margins: -away - border.width
    visible: shown
    color: "transparent"
    border.width: 3
    border.color: Theme.focus
    radius: corner + away + border.width
    z: 1
}
