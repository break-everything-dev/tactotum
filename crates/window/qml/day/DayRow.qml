import QtQuick
import Tactotum

// What all rows of the day have in common: the time, the line, and what stands beside it.
Item {
    id: place

    required property string time
    // How long nothing happens before it, as room.
    property real gap: 0
    property alias above: line.above
    property alias below: line.below
    property alias touched: line.touched
    property bool strong: false
    default property alias parts: beside.data
    // The middle of the first line of words, and of the touch beside it.
    readonly property real first: Theme.touch / 2 + Theme.gap1
    // Where a line of words has to begin for that.
    readonly property real start: first - Math.round(Theme.body.pixelSize * 0.62)
    readonly property real beyond: beside.x

    implicitHeight: gap + Math.max(Theme.touch + 2 * Theme.gap1, beside.height) + Theme.gap3

    Words {
        id: hour

        y: place.gap + place.start
        width: Theme.sized(58)
        horizontalAlignment: Text.AlignRight
        text: place.time
        font: place.strong ? Theme.strong : Theme.body
        color: place.strong ? Theme.ink : Theme.soft
        wrapMode: Text.NoWrap
        Accessible.ignored: true
    }

    DayLine {
        id: line

        x: hour.width
        height: place.height
        at: place.gap + place.first
    }

    Item {
        id: beside

        x: line.x + line.width
        y: place.gap
        width: place.width - x
        height: childrenRect.height
    }
}
