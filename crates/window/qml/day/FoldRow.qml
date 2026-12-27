import QtQuick
import Tactotum

// Several things that were done, in one line: those of this morning that went well, or a day that is over.
DayRow {
    id: folded

    required property var row

    signal pressed

    time: row.time
    gap: Theme.sized(row.gap)
    above: row.above
    below: row.below
    touched: row.touched

    Words {
        id: many

        y: folded.start
        width: Math.min(Math.ceil(implicitWidth), parent.width - unfold.width - Theme.gap2)
        text: folded.row.title
    }

    Button {
        id: unfold

        anchors.left: many.right
        anchors.leftMargin: Theme.gap2
        anchors.verticalCenter: many.verticalCenter
        implicitHeight: Theme.sized(32)
        look: "quiet"
        text: folded.row.open ? "Fold them up" : "Show them"
        Accessible.name: text + ", " + folded.row.title
        onClicked: folded.pressed()
    }
}
