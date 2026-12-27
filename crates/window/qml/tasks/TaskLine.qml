import QtQuick
import Tactotum

// One task in the directory.
Item {
    id: line

    required property var row
    readonly property bool wide: width > Theme.sized(700)

    signal opened
    signal started
    signal switched(bool on)

    implicitHeight: press.height

    Pressable {
        id: press

        width: parent.width - acts.width - Theme.gap2
        height: words.height + 2 * Theme.gap3
        hoverEnabled: true
        onClicked: line.opened()
        Accessible.role: Accessible.Button
        Accessible.name: line.row.title
        Accessible.description: [line.row.when, line.row.next, line.row.last].filter(words => words !== "").join(". ")

        background: Rectangle {
            radius: Theme.round
            color: press.hovered ? Theme.hover : "transparent"
        }

        Touch {
            id: sign

            x: Theme.gap2
            y: Theme.gap3 + Math.round((title.font.pixelSize * 1.35 - height) / 2)
            how: line.row.touched
        }

        Item {
            id: words

            x: sign.x + sign.width + Theme.gap4
            y: Theme.gap3
            width: parent.width - x - Theme.gap2
            height: Math.max(left.height, line.wide ? right.height : left.height + right.height)

            Column {
                id: left

                width: line.wide ? parent.width * 0.62 : parent.width

                Words {
                    id: title

                    width: parent.width
                    text: line.row.title
                    font: Theme.strong
                    color: line.row.on ? Theme.ink : Theme.soft
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    Accessible.ignored: true
                }

                Words {
                    width: parent.width
                    text: line.row.when
                    color: Theme.soft
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    Accessible.ignored: true
                }
            }

            Column {
                id: right

                x: line.wide ? parent.width * 0.62 + Theme.gap4 : 0
                y: line.wide ? 0 : left.height
                width: parent.width - x

                Words {
                    width: parent.width
                    visible: text !== "" && line.wide
                    text: line.row.next
                    color: line.row.on ? Theme.ink : Theme.soft
                    elide: Text.ElideRight
                    wrapMode: Text.NoWrap
                    Accessible.ignored: true
                }

                Words {
                    width: parent.width
                    text: line.row.last
                    color: line.row.trouble ? Theme.trouble : Theme.soft
                    font: line.row.trouble ? Theme.strong : Theme.body
                    elide: Text.ElideRight
                    wrapMode: Text.NoWrap
                    Accessible.ignored: true
                }
            }
        }

        FocusRing {
            shown: press.visualFocus
        }
    }

    Row {
        id: acts

        anchors.right: parent.right
        anchors.verticalCenter: press.verticalCenter
        spacing: Theme.gap3

        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            symbol: "play"
            tip: "Start now"
            enabled: !line.row.running
            Accessible.name: "Start now, " + line.row.title
            onClicked: line.started()
        }

        // What has no time never starts by itself, so there is nothing to switch.
        Item {
            visible: !line.row.timed
            width: flip.implicitWidth
            height: 1
        }

        Switch {
            id: flip

            visible: line.row.timed
            anchors.verticalCenter: parent.verticalCenter
            label: line.row.title + ": on its own time"
            on: line.row.on
            onAsked: on => line.switched(on)
        }
    }
}
