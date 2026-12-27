pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// Something that has been done, or was tried. The whole of it leads to the film.
DayRow {
    id: ran

    required property var row

    signal opened

    time: row.time
    gap: Theme.sized(row.gap)
    above: row.above
    below: row.below
    touched: row.touched

    Pressable {
        id: press

        x: -Theme.gap3
        width: Math.min(parent.width + Theme.gap3, Theme.sized(720))
        height: inside.y + inside.height + Theme.gap2
        hoverEnabled: true
        onClicked: ran.opened()
        Accessible.role: Accessible.Button
        Accessible.name: ran.row.title + ". " + ran.row.how + ". " + ran.row.report
        Accessible.description: "Shows what was done"

        background: Rectangle {
            radius: Theme.round
            color: press.hovered ? Theme.hover : "transparent"
        }

        Column {
            id: inside

            x: Theme.gap3
            y: ran.start
            width: parent.width - 2 * Theme.gap3

            Item {
                width: parent.width
                height: Math.max(title.height, took.height)

                Words {
                    id: title

                    width: Math.min(Math.ceil(implicitWidth), parent.width - took.width - Theme.gap3)
                    text: ran.row.title
                    font: Theme.strong
                    Accessible.ignored: true
                }

                Words {
                    id: took

                    anchors.left: title.right
                    anchors.leftMargin: Theme.gap3
                    anchors.baseline: title.baseline
                    text: ran.row.how
                    font: ran.row.trouble ? Theme.smallStrong : Theme.small
                    color: ran.row.trouble ? Theme.trouble : Theme.soft
                    wrapMode: Text.NoWrap
                    Accessible.ignored: true
                }
            }

            Said {
                width: parent.width
                visible: text !== ""
                text: ran.row.report
                Accessible.ignored: true
            }
        }

        FocusRing {
            shown: press.visualFocus
        }
    }
}
