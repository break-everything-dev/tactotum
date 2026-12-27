import QtQuick
import Tactotum

// A piece of the line that a finger draws through the day. Every row has its own, and together they look like
// one: dark as far as the day has come, pale from there on.
Item {
    id: line

    // `done`, `ahead` or `none`
    property string above: "none"
    property string below: "none"
    // What has happened there; empty for a piece without a touch.
    property string touched: ""
    // Where the touch is, from the top.
    property real at: Theme.gap4

    width: Theme.sized(56)
    Accessible.ignored: true

    function paint(how: string): color {
        return how === "done" ? Theme.trace : Theme.ahead;
    }

    // A round end where the line begins or ends.
    Rectangle {
        visible: line.above !== "none" || line.below !== "none"
        x: (parent.width - width) / 2
        y: line.at - height / 2
        width: Theme.stroke
        height: Theme.stroke
        radius: width / 2
        color: line.paint(line.above === "none" ? line.below : line.above)
    }

    Rectangle {
        visible: line.above !== "none"
        x: (parent.width - width) / 2
        width: Theme.stroke
        height: line.at
        color: line.paint(line.above)
    }

    Rectangle {
        visible: line.below !== "none"
        x: (parent.width - width) / 2
        y: line.at
        width: Theme.stroke
        height: line.height - line.at
        color: line.paint(line.below)
    }

    Touch {
        visible: line.touched !== ""
        x: (parent.width - width) / 2
        y: line.at - height / 2
        how: line.touched
        size: line.touched === "now" ? Theme.sized(34) : Theme.touch
    }
}
