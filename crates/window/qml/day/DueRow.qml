pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// Something that is still to come, and what can be said about it now. The next one says it in words, the
// others in symbols.
DayRow {
    id: due

    required property var row
    required property var day

    signal opened

    time: row.time
    gap: Theme.sized(row.gap)
    above: row.above
    below: row.below
    touched: row.touched

    readonly property bool wide: width - beyond > Theme.sized(row.next ? 640 : 420)

    Column {
        id: words

        y: due.start
        width: due.wide ? parent.width - acts.width - Theme.gap4 : parent.width

        Pressable {
            id: title

            width: Math.min(parent.width, Math.ceil(measure.advanceWidth) + 2)
            height: name.implicitHeight
            hoverEnabled: true
            onClicked: due.opened()
            Accessible.role: Accessible.Link
            Accessible.name: due.row.title
            Accessible.description: due.row.how

            TextMetrics {
                id: measure

                font: Theme.strong
                text: due.row.title
            }

            contentItem: Words {
                id: name

                text: due.row.title
                font: Theme.strong
                color: due.row.off ? Theme.soft : Theme.ink
                Accessible.ignored: true

                Rectangle {
                    visible: title.hovered
                    y: parent.height - height
                    width: parent.width
                    height: 1
                    color: parent.color
                }
            }

            FocusRing {
                shown: title.visualFocus
                corner: Theme.corner
            }
        }

        Words {
            width: parent.width
            visible: text !== ""
            text: due.row.how
            color: due.row.next && !due.row.off ? Theme.ink : Theme.soft
        }
    }

    Row {
        id: acts

        x: due.wide ? parent.width - width : due.row.next ? 0 : -Theme.gap3
        y: due.wide ? due.row.next ? Math.max(0, words.y + (words.height - height) / 2) : due.first - height / 2 : words.y + words.height + Theme.gap1
        spacing: due.row.next ? Theme.gap2 : 0

        Button {
            visible: due.row.off || due.row.moved
            look: due.row.next ? "outline" : "quiet"
            symbol: "undo-2"
            text: due.row.undo
            Accessible.name: text + ", " + due.row.title
            onClicked: due.day.undo(due.row.task, due.row.at)
        }

        Button {
            visible: !due.row.off
            look: due.row.next ? "outline" : "quiet"
            symbol: "play"
            text: due.row.next ? "Start now" : ""
            tip: due.row.next ? "" : "Start now"
            horizontalPadding: due.row.next ? Theme.sized(16) : 0
            Accessible.name: "Start now, " + due.row.title
            Accessible.description: tip
            onClicked: due.day.start(due.row.task)
        }

        Button {
            visible: !due.row.off
            look: due.row.next ? "outline" : "quiet"
            symbol: "clock"
            text: due.row.next ? "Later" : ""
            tip: due.row.later
            horizontalPadding: due.row.next ? Theme.sized(16) : 0
            Accessible.name: "Later, " + due.row.title
            Accessible.description: tip
            onClicked: due.day.later(due.row.task)
        }

        Button {
            visible: !due.row.off
            look: due.row.next ? "outline" : "quiet"
            symbol: "skip-forward"
            text: due.row.next ? "Skip" : ""
            tip: skipping.visible ? "" : "Leaves it out, once or more often"
            horizontalPadding: due.row.next ? Theme.sized(16) : 0
            Accessible.name: "Skip, " + due.row.title
            Accessible.description: tip
            onClicked: skipping.open()

            SkipMenu {
                id: skipping

                title: due.row.title
                onceWords: due.row.once
                from: due.row.from
                againToday: due.row.again_today
                onOnce: due.day.skipAt(due.row.task, due.row.at)
                onToday: due.day.skipToday(due.row.task)
                onTimes: count => due.day.skip(due.row.task, count)
            }
        }
    }
}
