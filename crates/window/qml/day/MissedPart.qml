pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// What did not go as planned while nobody was looking, last night or today. It stays until somebody has seen it.
Rectangle {
    id: sheet

    // The view of the day.
    required property var view

    signal opened(string run)
    // Without a run: all of them.
    signal seen(string run)
    signal unfolded

    implicitHeight: inside.height + Theme.gap4 + Theme.gap3
    radius: Theme.corner
    color: Theme.sheet
    Accessible.role: Accessible.Grouping
    Accessible.name: view.missed_title

    Column {
        id: inside

        x: Theme.gap4
        y: Theme.gap4
        width: parent.width - 2 * x
        spacing: Theme.gap1

        Heading {
            width: parent.width
            text: sheet.view.missed_title
        }

        Repeater {
            model: Rows {
                rows: sheet.view.missed
            }

            Item {
                id: one

                required property var row

                width: inside.width
                height: press.height

                Pressable {
                    id: press

                    x: -Theme.gap2
                    width: parent.width - x - done.width - Theme.gap1
                    height: words.height + 2 * Theme.gap2
                    hoverEnabled: true
                    onClicked: sheet.opened(one.row.run)
                    Accessible.role: Accessible.Button
                    Accessible.name: [one.row.title, one.row.how, one.row.time, one.row.report].join(". ")
                    Accessible.description: "Shows what was done"

                    background: Rectangle {
                        radius: Theme.round
                        color: press.hovered ? Theme.hover : "transparent"
                    }

                    Touch {
                        id: sign

                        x: Theme.gap2
                        y: Theme.gap2 + Math.round((Theme.body.pixelSize * 1.35 - height) / 2)
                        size: Theme.sized(24)
                        how: one.row.touched
                    }

                    Column {
                        id: words

                        x: sign.x + sign.width + Theme.gap3
                        y: Theme.gap2
                        width: parent.width - x - Theme.gap2

                        Words {
                            width: parent.width
                            text: one.row.title
                            font: Theme.strong
                            Accessible.ignored: true
                        }

                        Words {
                            width: parent.width
                            text: one.row.how + ", " + one.row.time.charAt(0).toLowerCase() + one.row.time.slice(1)
                            color: one.row.trouble ? Theme.trouble : Theme.soft
                            font: one.row.trouble ? Theme.smallStrong : Theme.small
                            Accessible.ignored: true
                        }

                        Said {
                            width: parent.width
                            visible: text !== ""
                            text: one.row.report
                            Accessible.ignored: true
                        }
                    }

                    FocusRing {
                        shown: press.visualFocus
                    }
                }

                Button {
                    id: done

                    anchors.right: parent.right
                    look: "quiet"
                    text: "Got it"
                    Accessible.name: "I have seen it, " + one.row.title
                    onClicked: sheet.seen(one.row.run)
                }
            }
        }

        Flow {
            width: parent.width
            spacing: Theme.gap2

            Button {
                visible: sheet.view.missed.length > 1
                symbol: "check"
                text: "I have seen all of them"
                onClicked: sheet.seen("")
            }

            Button {
                visible: text !== ""
                look: "quiet"
                text: sheet.view.missed_more
                onClicked: sheet.unfolded()
            }
        }
    }
}
