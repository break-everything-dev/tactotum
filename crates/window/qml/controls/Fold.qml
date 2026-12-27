import QtQuick
import Tactotum

// What is needed seldom, folded away under its title.
Column {
    id: fold

    required property string title
    // What is in there, in one line.
    property string note: ""
    property bool open: false
    default property alias parts: inside.data

    spacing: open ? Theme.gap4 : 0

    Pressable {
        id: head

        width: parent.width
        implicitHeight: words.height + 2 * Theme.gap2
        hoverEnabled: true
        onClicked: fold.open = !fold.open
        Accessible.role: Accessible.Button
        Accessible.name: fold.title
        Accessible.description: (fold.open ? "Open. " : "Folded. ") + fold.note

        contentItem: Item {
            Icon {
                id: arrow

                y: Theme.gap2 + Math.round((title.height - height) / 2)
                name: "chevron-right"
                rotation: fold.open ? 90 : 0

                Behavior on rotation {
                    NumberAnimation {
                        duration: Theme.quick
                    }
                }
            }

            Column {
                id: words

                x: arrow.width + Theme.gap2
                y: Theme.gap2
                width: parent.width - x

                Heading {
                    id: title

                    width: parent.width
                    text: fold.title
                    Accessible.ignored: true
                }

                Words {
                    width: parent.width
                    visible: text !== "" && !fold.open
                    text: fold.note
                    color: Theme.soft
                    Accessible.ignored: true
                }
            }
        }

        HoverHandler {
            cursorShape: Qt.PointingHandCursor
        }

        FocusRing {
            shown: head.visualFocus
            corner: Theme.corner
        }
    }

    Column {
        id: inside

        width: parent.width
        visible: fold.open
        spacing: Theme.gap5
    }
}
