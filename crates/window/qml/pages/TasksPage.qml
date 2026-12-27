pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// The directory of tasks.
Page {
    id: page

    signal taskWanted(string task)
    signal newTaskWanted(string words)
    signal showingWanted

    title: "Tasks"

    Tasks {
        id: tasks
    }

    Flow {
        width: page.room
        spacing: Theme.gap2

        Button {
            look: "solid"
            symbol: "plus"
            text: "New task"
            onClicked: page.newTaskWanted("")
        }

        Button {
            symbol: "hand"
            text: "Teach it one"
            tip: "Do it once on the phone, and Tactotum writes it down"
            onClicked: page.showingWanted()
        }
    }

    Item {
        width: page.room
        visible: !tasks.view.empty && tasks.view.loaded
        readonly property bool stacked: page.room < sort.natural + Theme.sized(220)
        implicitHeight: stacked ? find.height + Theme.gap2 + sort.height : Math.max(find.height, sort.height)

        Field {
            id: find

            width: parent.stacked ? parent.width : Math.min(Theme.sized(340), parent.width - sort.natural - Theme.gap4)
            leftPadding: Theme.sized(42)
            label: "Search the tasks"
            placeholderText: "Search"
            onTextEdited: tasks.search(text)

            Icon {
                x: Theme.gap4
                anchors.verticalCenter: parent.verticalCenter
                name: "search"
                color: Theme.soft
            }
        }

        Segments {
            id: sort

            x: parent.stacked ? 0 : parent.width - width
            y: parent.stacked ? find.height + Theme.gap2 : 0
            width: parent.stacked ? parent.width : natural
            label: "Order"
            value: tasks.view.order
            options: [
                {
                    key: "next",
                    words: "Next first"
                },
                {
                    key: "title",
                    words: "By name"
                },
                {
                    key: "latest",
                    words: "Latest first"
                }
            ]
            onAsked: key => tasks.sort(key)
        }
    }

    Words {
        width: page.room
        visible: !tasks.view.empty && tasks.view.loaded
        text: tasks.view.count
        color: Theme.soft
    }

    Column {
        id: rows

        // The signs stand under each other a little outside, so that the words begin where all others do.
        x: -Theme.gap2
        width: page.room + Theme.gap2

        Repeater {
            model: Rows {
                rows: tasks.view.rows
            }

            TaskLine {
                width: rows.width
                onOpened: page.taskWanted(row.key)
                onStarted: tasks.start(row.key)
                onSwitched: on => tasks.switchTo(row.key, on)
            }
        }
    }

    Nothing {
        width: page.room
        visible: tasks.view.empty
        title: "What should be done?"
        words: "A task says in your own words what to do on the phone, and when. “Turn on the lights in the hall, every day at 19:00” is enough. Or do it once yourself, and Tactotum writes it down."
    }
}
