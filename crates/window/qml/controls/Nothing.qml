import QtQuick
import Tactotum

// What a page says when there is nothing on it yet: what could be there, and how to begin.
Item {
    id: nothing

    required property string title
    required property string words
    property string button: ""

    signal pressed

    implicitHeight: inside.height + 2 * Theme.gap6

    Mark {
        id: sign

        y: Theme.gap6
        height: Theme.sized(64)
    }

    Column {
        id: inside

        x: sign.width + Theme.gap5
        y: Theme.gap6
        width: Math.min(parent.width - x, Theme.sized(560))
        spacing: Theme.gap3

        Heading {
            width: parent.width
            text: nothing.title
        }

        Words {
            width: parent.width
            text: nothing.words
        }

        Button {
            visible: nothing.button !== ""
            look: "solid"
            text: nothing.button
            onClicked: nothing.pressed()
        }
    }
}
