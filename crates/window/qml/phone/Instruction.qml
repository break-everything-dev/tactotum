import QtQuick
import Tactotum

// One step of something that has to be done by hand, with its number on the line.
Item {
    id: step

    required property int number
    required property string words
    property string note: ""
    property bool last: false
    default property alias parts: more.data

    width: parent?.width ?? 0
    implicitHeight: Math.max(sign.height, inside.height) + Theme.gap4

    Rectangle {
        visible: !step.last
        x: (sign.width - width) / 2
        y: sign.height / 2
        width: Theme.sized(6)
        height: step.height
        color: Theme.ahead
    }

    Rectangle {
        id: sign

        width: Theme.sized(30)
        height: width
        radius: width / 2
        color: Theme.sheet
        border.width: Theme.line
        border.color: Theme.edge

        Text {
            anchors.centerIn: parent
            text: step.number
            font: Theme.strong
            color: Theme.ink
            Accessible.ignored: true
        }
    }

    Column {
        id: inside

        x: sign.width + Theme.gap4
        y: Math.max(0, Math.round((sign.height - Theme.body.pixelSize * 1.35) / 2))
        width: parent.width - x
        spacing: Theme.gap1

        Words {
            width: parent.width
            text: step.words
        }

        Words {
            width: parent.width
            visible: text !== ""
            text: step.note
            font: Theme.small
            color: Theme.soft
        }

        Column {
            id: more

            width: parent.width
            visible: children.length > 0
            topPadding: Theme.gap2
            spacing: Theme.gap2
        }
    }
}
