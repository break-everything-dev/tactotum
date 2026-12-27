import QtQuick
import Tactotum

// One step: what was done, why, whether it was known already, and how long it took. A press shows the moment.
Pressable {
    id: card

    required property var row
    property bool chosen: false

    implicitHeight: words.height + 2 * Theme.gap2
    hoverEnabled: true
    Accessible.role: Accessible.ListItem
    Accessible.name: (row.number > 0 ? row.number + ". " : "") + row.what
    Accessible.description: [row.why, row.source, row.took].filter(words => words !== "").join(". ")
    Accessible.selected: chosen

    background: Item {
        Rectangle {
            x: Theme.sized(28)
            width: parent.width - x
            height: parent.height
            radius: Theme.corner
            color: card.chosen ? Theme.sheet : card.hovered ? Theme.hover : "transparent"
        }

        Rectangle {
            visible: card.row.above
            x: (Theme.sized(20) - width) / 2
            width: Theme.sized(5)
            height: dot.y + dot.height / 2
            color: Theme.trace
        }

        Rectangle {
            visible: card.row.below
            x: (Theme.sized(20) - width) / 2
            y: dot.y + dot.height / 2
            width: Theme.sized(5)
            height: parent.height - y
            color: Theme.trace
        }

        // Full if it was known, hollow if it had to be thought about, and the fingertip where one looks.
        Rectangle {
            id: dot

            x: (Theme.sized(20) - width) / 2
            y: Theme.gap2 + Math.round((Theme.body.pixelSize * 1.35 - height) / 2)
            width: Theme.sized(card.chosen ? 20 : 16)
            height: width
            radius: width / 2
            color: card.chosen ? Theme.tip : card.row.known ? Theme.trace : Theme.ground
            border.width: 3
            border.color: Theme.trace
        }
    }

    contentItem: Item {
        Column {
            id: words

            x: Theme.sized(28) + Theme.gap3
            y: Theme.gap2
            width: parent.width - x - Theme.gap3
            spacing: 2

            Item {
                width: parent.width
                height: what.height

                Words {
                    id: what

                    width: parent.width - clock.width - Theme.gap3
                    text: card.row.what
                    font: Theme.strong
                    Accessible.ignored: true
                }

                Words {
                    id: clock

                    anchors.right: parent.right
                    text: card.row.clock
                    color: Theme.soft
                    wrapMode: Text.NoWrap
                    Accessible.ignored: true
                }
            }

            Said {
                width: parent.width
                visible: text !== ""
                text: card.row.why
                Accessible.ignored: true
            }

            Words {
                width: parent.width
                visible: card.row.source !== ""
                text: card.row.source + ", " + card.row.took
                font: Theme.small
                color: Theme.soft
                Accessible.ignored: true
            }
        }
    }

    HoverHandler {
        cursorShape: Qt.PointingHandCursor
    }

    FocusRing {
        shown: card.visualFocus
        corner: Theme.corner
    }
}
