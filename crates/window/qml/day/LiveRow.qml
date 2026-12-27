pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import Tactotum

// What is being done at this moment: every step as it comes, and the phone. The way to stop it is where it always is, at
// the foot of the rail.
DayRow {
    id: live

    required property var row

    signal opened

    time: row.time
    gap: Theme.sized(row.gap)
    above: row.above
    below: row.below
    touched: "now"
    strong: true

    Rectangle {
        width: parent.width
        height: Math.max(inside.y + inside.height, phone.visible ? phone.height : 0) + 2 * Theme.gap4
        radius: Theme.corner
        color: Theme.sheet

        // The sheet hangs on the line.
        Rectangle {
            x: -width / 2
            y: live.first - height / 2
            width: Theme.sized(14)
            height: width
            rotation: 45
            color: parent.color
            z: -1
        }

        Column {
            id: inside

            x: Theme.gap5
            y: Theme.gap4
            width: parent.width - 2 * x - (phone.visible ? phone.width + Theme.gap3 : 0)
            spacing: Theme.gap2

            Heading {
                width: parent.width
                text: live.row.title
            }

            Words {
                width: parent.width
                text: live.row.how
                color: Theme.soft
            }

            Column {
                id: steps

                width: parent.width
                topPadding: Theme.gap2

                Repeater {
                    model: Rows {
                        rows: live.row.steps
                    }

                    StepLine {
                        required property var row

                        width: steps.width
                        step: row
                    }
                }
            }

            Button {
                x: -Theme.gap3
                look: "quiet"
                text: "Look at it closely"
                onClicked: live.opened()
            }
        }

        PhoneGlass {
            id: phone

            visible: parent.width > Theme.sized(430)
            x: parent.width - width - Theme.gap4
            y: Theme.gap4
            width: Theme.sized(shape < 1 ? 220 : 132)
            // Seen only while somebody can see it.
            phone: visible && Window.window?.visible ? live.row.phone : ""
            longest: 720
        }
    }
}
