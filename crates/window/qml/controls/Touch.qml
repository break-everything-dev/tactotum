import QtQuick
import Tactotum

// A place where a finger has been, is, or will be. On the line of the day, on the time line of a film.
Rectangle {
    id: touch

    // `done`, `failed`, `you` (somebody has to help), `money` (kept away from it), `out` (left out, stopped), `now` or
    // `ahead`
    required property string how
    property real size: Theme.touch

    readonly property var signs: ({
            "done": "check",
            "failed": "x",
            "you": "hand",
            "money": "ban",
            "out": "minus"
        })
    readonly property bool hollow: how === "ahead" || how === "out" || how === "money"
    // Whatever is here and now, or waits for the owner, has the colour of a fingertip.
    readonly property bool warm: how === "now" || how === "you"

    width: size
    height: size
    radius: size / 2
    color: warm ? Theme.tip : hollow ? Theme.ground : how === "failed" ? Theme.trouble : Theme.trace
    border.width: how === "now" ? Math.round(size / 9) : hollow || warm ? Theme.line : 0
    border.color: warm ? Theme.trace : Theme.edge
    Accessible.ignored: true

    Icon {
        anchors.centerIn: parent
        visible: name in places
        name: touch.signs[touch.how] ?? ""
        size: Math.round(touch.size * 0.62)
        color: touch.hollow ? Theme.edge : touch.how === "you" ? Theme.tipInk : touch.how === "failed" ? Theme.sheet : Theme.traceInk
    }
}
