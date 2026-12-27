pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// What happened in every run, the newest first, on the same line as the day.
Column {
    id: part

    required property Notebooks notebooks
    readonly property var view: notebooks.view

    signal runWanted(string run)

    spacing: Theme.gap4

    Field {
        id: find

        width: Math.min(parent.width, Theme.sized(400))
        leftPadding: Theme.sized(42)
        label: "Search the journal"
        placeholderText: "Search the journal"
        onTextEdited: part.notebooks.search(text)

        Icon {
            x: Theme.gap4
            anchors.verticalCenter: parent.verticalCenter
            name: "search"
            color: Theme.soft
        }
    }

    Words {
        width: parent.width
        visible: text !== ""
        text: part.view.found
        color: Theme.soft
    }

    Column {
        id: entries

        width: parent.width

        Repeater {
            model: Rows {
                rows: part.view.journal
            }

            Item {
                id: entry

                required property int index
                required property var row

                width: entries.width
                height: words.height + Theme.gap5

                Rectangle {
                    x: Theme.sized(5)
                    y: entry.index === 0 ? Theme.sized(10) : 0
                    width: Theme.sized(6)
                    height: entry.index === entries.children.length - 2 ? Theme.sized(10) - y : parent.height - y
                    color: Theme.trace
                }

                Rectangle {
                    y: Math.round((Theme.body.pixelSize * 1.35 - height) / 2)
                    width: Theme.sized(16)
                    height: width
                    radius: width / 2
                    color: Theme.trace
                }

                Column {
                    id: words

                    x: Theme.sized(34)
                    width: parent.width - x
                    spacing: 2

                    Pressable {
                        id: when

                        implicitWidth: label.implicitWidth
                        implicitHeight: label.implicitHeight
                        hoverEnabled: true
                        onClicked: part.runWanted(entry.row.run)
                        Accessible.role: Accessible.Link
                        Accessible.name: entry.row.when
                        Accessible.description: "Shows the run"

                        contentItem: Words {
                            id: label

                            text: entry.row.when
                            font: when.hovered ? Theme.bodyLink : Theme.body
                            color: Theme.soft
                            wrapMode: Text.NoWrap
                            Accessible.ignored: true
                        }

                        FocusRing {
                            shown: when.visualFocus
                            corner: Theme.corner
                        }
                    }

                    Said {
                        width: parent.width
                        text: entry.row.text
                    }
                }
            }
        }
    }

    Words {
        width: parent.width
        visible: part.view.journal.length === 0 && part.view.found === ""
        text: "Nothing has happened yet."
        color: Theme.soft
    }
}
