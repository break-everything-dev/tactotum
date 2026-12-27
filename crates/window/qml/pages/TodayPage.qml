pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// The day as it unfolds: what was done, what is being done, what comes.
Page {
    id: page

    signal runWanted(string run)
    signal taskWanted(string task)
    signal newTaskWanted(string words)

    title: day.view.headline
    above: day.view.date

    Day {
        id: day
    }

    Repeater {
        model: Rows {
            rows: day.view.questions
        }

        QuestionSheet {
            required property var row

            width: page.room
            question: row
            day: day
        }
    }

    DoNow {
        id: now

        width: page.room
        onOnce: words => {
            day.once(words);
            clear();
        }
        onTask: words => page.newTaskWanted(words)
    }

    Column {
        id: rows

        width: page.room
        topPadding: Theme.gap3

        Repeater {
            model: Rows {
                rows: day.view.rows
            }

            Loader {
                id: holder

                required property var row

                width: rows.width
                sourceComponent: ({
                        "ran": ran,
                        "live": live,
                        "now": now_,
                        "due": due,
                        "earlier": earlier,
                        "day": title,
                        "more": title
                    })[row.kind]

                Component {
                    id: ran

                    RanRow {
                        row: holder.row
                        onOpened: page.runWanted(row.run)
                    }
                }

                Component {
                    id: live

                    LiveRow {
                        row: holder.row
                        day: day
                        onOpened: page.runWanted(row.run)
                    }
                }

                Component {
                    id: due

                    DueRow {
                        row: holder.row
                        day: day
                        onOpened: page.taskWanted(row.task)
                    }
                }

                Component {
                    id: now_

                    DayRow {
                        id: present

                        time: holder.row.time
                        gap: Theme.sized(holder.row.gap)
                        above: holder.row.above
                        below: holder.row.below
                        touched: "now"
                        strong: true

                        Words {
                            y: present.start
                            width: parent.width
                            text: "Now"
                            font: Theme.strong
                        }
                    }
                }

                Component {
                    id: title

                    DayRow {
                        id: named

                        time: ""
                        gap: Theme.sized(holder.row.gap)
                        above: holder.row.above
                        below: holder.row.below

                        Heading {
                            y: named.first - height / 2
                            width: parent.width
                            text: holder.row.title
                            font: holder.row.kind === "day" ? Theme.heading : Theme.body
                        }
                    }
                }

                Component {
                    id: earlier

                    DayRow {
                        id: folded

                        time: holder.row.time
                        above: holder.row.above
                        below: holder.row.below
                        touched: "done"

                        Words {
                            id: many

                            y: folded.start
                            width: Math.min(Math.ceil(implicitWidth), parent.width - unfold.width - Theme.gap2)
                            text: holder.row.title
                        }

                        Button {
                            id: unfold

                            anchors.left: many.right
                            anchors.leftMargin: Theme.gap2
                            anchors.verticalCenter: many.verticalCenter
                            implicitHeight: Theme.sized(32)
                            look: "quiet"
                            text: holder.row.open ? "Fold them up" : "Show them"
                            onClicked: day.unfold()
                        }
                    }
                }
            }
        }
    }
}
