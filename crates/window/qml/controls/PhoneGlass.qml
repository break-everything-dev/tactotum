import QtQuick
import Tactotum

// A phone, with whatever is on its glass: what happens there now, a moment of a film, or nothing.
Rectangle {
    id: body

    // The phone to be seen as it is now, or nothing.
    property alias phone: glass.phone
    property alias longest: glass.longest
    readonly property alias glass: glass
    // Height by width. A phone that lies on its side has less than 1.
    readonly property real shape: glass.shape
    default property alias parts: screen.data
    readonly property int frame: Math.max(3, Math.round(width / 28))

    implicitHeight: Math.round((width - 2 * frame) * shape) + 2 * frame
    radius: Math.round(width / 10)
    color: Theme.glass
    border.width: Theme.dark ? 1 : 0
    border.color: Theme.edge

    Rectangle {
        id: screen

        anchors.fill: parent
        anchors.margins: body.frame
        color: Theme.glassOff
        clip: true

        Glass {
            id: glass

            anchors.fill: parent
        }
    }
}
