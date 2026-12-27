pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// Writing a task, and changing one: what to do in one's own words, when, and what it may do alone.
Item {
    id: page

    // The task, or nothing for a new one, which may begin with these words.
    property string task: ""
    property string words: ""
    // It begins with what has just been shown.
    property bool shown: false

    signal closed
    signal runWanted(string run)

    // Whether it can be left without losing anything. If not, it asks, and `closed` may follow.
    function mayLeave(): bool {
        if (!editor.view.changed)
            return true;
        unsaved.open();
        return false;
    }

    function leave() {
        if (mayLeave())
            closed();
    }

    Component.onCompleted: {
        if (shown)
            editor.openShown();
        else
            editor.open(task, words);
        (task === "" ? instructions : back).forceActiveFocus();
        instructions.cursorPosition = instructions.length;
    }

    Editor {
        id: editor

        onSaved: page.closed()
        onDeleted: page.closed()
    }

    Page {
        id: paper

        width: parent.width
        height: parent.height - foot.height
        widest: 1080
        lead: Theme.gap3

        Button {
            id: back

            x: -Theme.gap3
            look: "quiet"
            symbol: "arrow-left"
            text: "Tasks"
            onClicked: page.leave()
        }

        Heading {
            width: paper.room
            text: editor.view.heading
            font: Theme.page
        }

        Repeater {
            model: editor.view.doubts

            Message {
                required property string modelData

                width: paper.room
                symbol: "circle-question-mark"
                words: modelData
            }
        }

        Grid {
            id: halves

            readonly property bool wide: paper.room > Theme.sized(860)
            readonly property real first: wide ? Math.round((paper.room - columnSpacing) * 0.56) : paper.room
            readonly property real second: wide ? paper.room - first - columnSpacing : paper.room

            width: paper.room
            topPadding: Theme.gap2
            columns: wide ? 2 : 1
            columnSpacing: Theme.sized(56)
            rowSpacing: Theme.gap6

            Column {
                width: halves.first
                spacing: Theme.gap6

                Part {
                    width: parent.width
                    title: "What should be done?"

                    Writing {
                        id: instructions

                        width: parent.width
                        implicitHeight: Math.max(Theme.sized(112), contentHeight + topPadding + bottomPadding)
                        font: Theme.written(18)
                        label: "What should be done?"
                        placeholderText: "Say it as you would to somebody who holds your phone for the first time. Such as: “Turn on the lights in the kitchen and the hall in Lumen.”"
                        text: editor.view.instructions
                        onTextChanged: if (activeFocus && text !== editor.view.instructions)
                            editor.write("instructions", text)
                    }

                    Column {
                        width: parent.width
                        spacing: Theme.gap1

                        Words {
                            text: "Title"
                            color: Theme.soft
                            Accessible.ignored: true
                        }

                        Field {
                            width: parent.width
                            label: "Title"
                            placeholderText: editor.view.suggestion
                            value: editor.view.title
                            onTextEdited: editor.write("title", text)
                        }
                    }
                }

                WhenPart {
                    width: parent.width
                    view: editor.view
                    editor: editor
                }

                RarePart {
                    width: parent.width
                    visible: halves.wide
                    view: editor.view
                    editor: editor
                }
            }

            Column {
                width: halves.second
                spacing: Theme.gap6

                MannersPart {
                    width: parent.width
                    view: editor.view
                    editor: editor
                }

                RarePart {
                    width: parent.width
                    visible: !halves.wide
                    view: editor.view
                    editor: editor
                }

                WayPart {
                    width: parent.width
                    view: editor.view
                    editor: editor
                    onRunWanted: run => page.runWanted(run)
                }
            }
        }
    }

    // What can be done with the whole of it stays in sight.
    Rectangle {
        id: foot

        anchors.bottom: parent.bottom
        width: parent.width
        height: acts.height + 2 * Theme.gap3
        color: Theme.sheet

        Flow {
            id: acts

            x: paper.narrow ? Theme.gap5 : Theme.gap6
            y: Theme.gap3
            width: Math.min(parent.width - 2 * x - (away.visible ? away.width : 0), Theme.sized(860))
            spacing: Theme.gap2

            Button {
                look: "solid"
                text: "Save"
                enabled: editor.view.ready && (editor.view.changed || editor.view.new)
                onClicked: editor.view.offer !== "" ? timing.open() : editor.save(false)
            }

            Button {
                symbol: "play"
                text: editor.view.changed || editor.view.new ? "Save and do it now" : "Do it now"
                enabled: editor.view.ready
                onClicked: editor.save(true)
            }

            Button {
                look: "quiet"
                text: editor.view.changed ? "Cancel" : "Close"
                onClicked: page.leave()
            }

            Words {
                height: Theme.control
                visible: text !== ""
                verticalAlignment: Text.AlignVCenter
                text: editor.view.trouble
                color: Theme.trouble
                font: Theme.strong
                Accessible.role: Accessible.AlertMessage
            }
        }

        Button {
            id: away

            visible: !editor.view.new
            anchors.right: parent.right
            anchors.rightMargin: Theme.gap5
            y: Theme.gap3
            look: "quiet"
            symbol: "trash-2"
            text: "Delete…"
            onClicked: removal.open()
        }
    }

    Dialog {
        id: unsaved

        title: "Keep what you have written?"
        yes: "Save"
        other: "Throw it away"
        no: "Go on writing"
        onAccepted: editor.save(false)
        onOtherwise: page.closed()

        contentItem: Words {
            text: "This task has changed and has not been saved."
        }
    }

    Dialog {
        id: timing

        title: "When should it be done?"
        yes: editor.view.offer
        other: "Only when I say so"
        no: "Go on writing"
        onAccepted: {
            editor.takeOffer();
            editor.save(false);
        }
        onOtherwise: editor.save(false)

        contentItem: Words {
            text: editor.view.offered + " Without a time it never starts by itself."
        }
    }

    Dialog {
        id: removal

        title: "Delete “" + editor.view.heading + "”?"
        yes: "Delete it"
        no: "Keep it"
        grave: true
        onAccepted: editor.remove()

        contentItem: Words {
            text: "The way it knows goes too, and so does its notebook if no other task uses it. What it has done stays under “Today” until its time is up."
        }
    }
}
