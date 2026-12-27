pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// The person does it once, and Tactotum writes it down.
Page {
    id: page

    signal drafted
    signal phoneWanted

    readonly property var view: showing.view

    title: view.watching ? "I am watching" : "Show me how it is done"
    widest: 1080

    Handset {
        id: handset
    }

    Showing {
        id: showing

        onDrafted: page.drafted()
    }

    Nothing {
        width: page.room
        visible: page.view.phone === ""
        title: "First, a phone"
        words: "To show something, the phone has to be connected."
        button: "Connect the phone"
        onPressed: page.phoneWanted()
    }

    Column {
        width: Math.min(page.room, Theme.sized(720))
        visible: page.view.phone !== "" && !page.view.watching && !page.view.writing
        spacing: Theme.gap2

        Instruction {
            number: 1
            words: "Press “Begin”, and do it once, on the phone itself or here in its picture."
            note: "Take your time. How long you wait does not count, only what you do."
        }

        Instruction {
            number: 2
            words: "Press “That was it”. Tactotum turns what you did into instructions in plain English."
        }

        Instruction {
            number: 3
            last: true
            words: "Look them over. Where it could be meant in several ways, it asks you."
            note: "You show one case. Say in the instructions what should be different the next time, such as “the newest message” instead of a name."
        }

        Button {
            look: "solid"
            symbol: "hand"
            text: "Begin"
            onClicked: showing.begin()
        }
    }

    Message {
        width: page.room
        visible: page.view.trouble !== ""
        trouble: true
        words: page.view.trouble
    }

    Grid {
        id: halves

        readonly property bool wide: page.room > Theme.sized(620)

        width: page.room
        visible: page.view.watching || page.view.writing
        columns: wide ? 2 : 1
        columnSpacing: Theme.sized(52)
        rowSpacing: Theme.gap5

        Column {
            spacing: Theme.gap2

            TouchGlass {
                id: glass

                handset: handset
                phone: page.view.phone
                usable: page.view.watching
            }

            PhoneKeys {
                anchors.horizontalCenter: glass.horizontalCenter
                handset: handset
            }
        }

        Column {
            id: right

            width: halves.wide ? page.room - glass.width - halves.columnSpacing : page.room
            spacing: Theme.gap4

            Heading {
                width: parent.width
                text: page.view.writing ? "Writing it down…" : page.view.steps.length === 0 ? "Go on, I see every touch" : "What I have seen"
            }

            Column {
                id: steps

                width: parent.width
                Accessible.role: Accessible.List
                Accessible.name: "Steps so far"

                Repeater {
                    model: Rows {
                        rows: page.view.steps
                    }

                    StepLine {
                        required property var row

                        width: steps.width
                        step: row
                    }
                }
            }

            Flow {
                width: parent.width
                spacing: Theme.gap2

                Button {
                    look: "solid"
                    symbol: "check"
                    text: "That was it"
                    enabled: page.view.steps.length > 0 && !page.view.writing
                    onClicked: showing.finish()
                }

                Button {
                    text: "Forget it"
                    enabled: !page.view.writing
                    onClicked: showing.cancel()
                }
            }
        }
    }
}
