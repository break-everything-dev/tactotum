pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// The strip on the left: where one can go, and how things stand there. A finger has drawn a stroke to where one is.
Rectangle {
    id: rail

    required property var view
    required property string page

    signal asked(string page)
    signal stopPressed(string run)
    signal goOnPressed
    // For so many days, or none for as long as somebody likes.
    signal pauseWanted(int days)

    implicitWidth: Theme.sized(204)
    color: Theme.rail
    Accessible.role: Accessible.PageTabList
    Accessible.name: "Pages"

    Row {
        id: sign

        x: Theme.gap5
        y: Theme.gap5
        spacing: Theme.gap3

        Mark {
            height: Theme.sized(32)
            steps: rail.view.steps
        }

        Text {
            // Next to very large letters the sign is enough.
            visible: x + implicitWidth < rail.width - sign.x
            anchors.verticalCenter: parent.verticalCenter
            text: "Tactotum"
            color: Theme.ink
            font: Theme.titled(23)
            Accessible.ignored: true
        }
    }

    // Very large letters in a low window do not leave room for everything.
    Flickable {
        id: strip

        // Goes to where the keyboard is.
        function follow(entry: Item) {
            contentY = Math.max(entry.y + entry.height - height, Math.min(contentY, entry.y));
        }

        anchors.top: sign.bottom
        anchors.topMargin: Theme.gap5
        anchors.bottom: foot.top
        width: parent.width
        contentHeight: entries.height
        interactive: contentHeight > height
        boundsBehavior: Flickable.StopAtBounds
        clip: interactive

        Column {
            id: entries

            width: parent.width

            Repeater {
                model: Rows {
                    rows: rail.view.pages
                }

                Pressable {
                    id: entry

                    required property var row
                    readonly property bool open: row.key === rail.page

                    width: rail.width
                    height: words.implicitHeight + 2 * Theme.sized(9)
                    hoverEnabled: true
                    text: row.title
                    onClicked: rail.asked(row.key)
                    onVisualFocusChanged: if (visualFocus)
                        strip.follow(entry)
                    Accessible.role: Accessible.PageTab
                    Accessible.name: row.title
                    Accessible.description: row.waiting > 0 ? row.waiting + " waiting for your answer" : row.note
                    Accessible.selected: open

                    contentItem: Item {
                        Column {
                            id: words

                            x: Theme.gap5 + Theme.gap2
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - x - Theme.gap3

                            Words {
                                width: parent.width
                                text: entry.row.title
                                font: entry.open ? Theme.strongly(17) : Theme.written(17)
                                Accessible.ignored: true
                            }

                            Words {
                                width: parent.width
                                visible: text !== ""
                                text: entry.row.note
                                color: Theme.soft
                                font: Theme.small
                                maximumLineCount: 2
                                elide: Text.ElideRight
                                Accessible.ignored: true
                            }
                        }

                        Rectangle {
                            visible: entry.row.waiting > 0
                            anchors.right: parent.right
                            anchors.rightMargin: Theme.gap4
                            anchors.verticalCenter: parent.verticalCenter
                            width: Theme.sized(26)
                            height: width
                            radius: width / 2
                            color: Theme.tip
                            border.width: Theme.line
                            border.color: Theme.trace

                            Text {
                                anchors.centerIn: parent
                                text: entry.row.waiting
                                font: Theme.smallStrong
                                color: Theme.tipInk
                                Accessible.ignored: true
                            }
                        }
                    }
                    background: Item {
                        Rectangle {
                            x: -radius
                            y: Theme.sized(9) + Math.round((Theme.sized(17) * 1.35 - height) / 2)
                            width: entry.open ? radius + Theme.gap5 - Theme.gap1 : entry.hovered ? radius + Theme.gap3 : 0
                            height: Theme.stroke
                            radius: height / 2
                            color: entry.open ? Theme.trace : Theme.ahead

                            Behavior on width {
                                NumberAnimation {
                                    duration: Theme.quick
                                }
                            }
                        }
                    }

                    HoverHandler {
                        cursorShape: Qt.PointingHandCursor
                    }

                    FocusRing {
                        shown: entry.visualFocus
                        away: -5
                        corner: Theme.corner
                    }
                }
            }
        }
    }

    // The same place on every page, and always in sight.
    Column {
        id: foot

        x: Theme.gap3
        width: parent.width - 2 * x
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Theme.gap4
        topPadding: Theme.gap2
        spacing: Theme.gap2

        Repeater {
            model: Rows {
                rows: rail.view.stops
            }

            Column {
                id: stop

                required property var row

                width: foot.width
                spacing: Theme.gap1

                Words {
                    x: Theme.gap3
                    width: parent.width - x
                    text: stop.row.title
                    font: Theme.small
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    Accessible.ignored: true
                }

                Button {
                    width: parent.width
                    look: "solid"
                    symbol: "square"
                    text: "Stop"
                    tip: "At once, wherever it is"
                    Accessible.name: "Stop, " + stop.row.title
                    onClicked: rail.stopPressed(stop.row.key)
                }
            }
        }

        Words {
            x: Theme.gap3
            width: parent.width - x
            visible: text !== ""
            text: rail.view.paused_until
            font: Theme.small
        }

        Button {
            id: pause

            width: parent.width
            leading: true
            visible: rail.view.connected
            look: rail.view.paused ? "outline" : "quiet"
            symbol: rail.view.paused ? "play" : "pause"
            text: rail.view.pause
            tip: menu.visible ? "" : rail.view.paused ? "Tasks start by themselves again" : "Nothing starts by itself. What is running goes on"
            font: Theme.smallStrong
            onClicked: rail.view.paused ? rail.goOnPressed() : menu.open()

            PauseMenu {
                id: menu

                ends: rail.view.pause_days
                onChosen: days => rail.pauseWanted(days)
            }
        }
    }
}
