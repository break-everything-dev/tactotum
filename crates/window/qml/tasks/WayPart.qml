pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// The way that Tactotum has learned, and how the last runs went.
Column {
    id: part

    required property var view
    required property Editor editor

    signal runWanted(string run)

    spacing: Theme.gap6

    Part {
        width: parent.width
        title: "The way it knows"
        note: part.view.way_words

        Column {
            id: way

            width: parent.width
            visible: part.view.way.length > 0

            Repeater {
                model: part.view.way

                StepLine {
                    required property int index
                    required property string modelData

                    width: way.width
                    step: ({
                            what: modelData,
                            busy: false,
                            above: index > 0,
                            below: index < part.view.way.length - 1
                        })
                }
            }
        }

        Button {
            visible: part.view.way.length > 0
            symbol: "rotate-ccw"
            text: "Forget the way"
            tip: "The next run works it out again. That takes longer, once."
            onClicked: part.editor.forgetWay()
        }
    }

    Part {
        width: parent.width
        visible: part.view.runs.length > 0
        title: "The last times"

        Column {
            id: runs

            x: -Theme.gap2
            width: parent.width + Theme.gap2

            Repeater {
                model: Rows {
                    rows: part.view.runs
                }

                Pressable {
                    id: run

                    required property var row

                    width: runs.width
                    height: Math.max(sign.height, words.height) + 2 * Theme.gap2
                    hoverEnabled: true
                    onClicked: part.runWanted(row.key)
                    Accessible.role: Accessible.Button
                    Accessible.name: row.when + ": " + row.how

                    background: Rectangle {
                        radius: Theme.round
                        color: run.hovered ? Theme.hover : "transparent"
                    }

                    Touch {
                        id: sign

                        x: Theme.gap2
                        anchors.verticalCenter: parent.verticalCenter
                        size: Theme.sized(22)
                        how: run.row.touched
                    }

                    Words {
                        id: words

                        x: sign.x + sign.width + Theme.gap3
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - x - how.width - Theme.gap4
                        text: run.row.when
                        Accessible.ignored: true
                    }

                    Words {
                        id: how

                        anchors.right: parent.right
                        anchors.rightMargin: Theme.gap3
                        anchors.verticalCenter: parent.verticalCenter
                        text: run.row.how
                        color: run.row.trouble ? Theme.trouble : Theme.soft
                        font: run.row.trouble ? Theme.strong : Theme.body
                        wrapMode: Text.NoWrap
                        Accessible.ignored: true
                    }

                    FocusRing {
                        shown: run.visualFocus
                    }
                }
            }
        }
    }
}
