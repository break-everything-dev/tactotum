pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// What the task may do without asking, and what it remembers.
Column {
    id: part

    required property var view
    required property Editor editor

    spacing: Theme.gap6

    Part {
        width: parent.width
        title: "What may it do alone?"

        Setting {
            title: "Send and publish"
            note: part.view.send ? "Messages and posts go out without asking you." : "Before anything goes out to other people, it asks you and waits."

            Switch {
                label: "Send and publish"
                note: "Whether messages and posts go out without asking you"
                on: part.view.send
                onAsked: on => part.editor.switchTo("send", on)
            }
        }

        Setting {
            title: "Delete"
            note: part.view.delete ? "It may delete, uninstall and reset without asking you." : "Before anything is deleted, it asks you and waits."

            Switch {
                label: "Delete"
                note: "Whether it may delete, uninstall and reset without asking you"
                on: part.view.delete
                onAsked: on => part.editor.switchTo("delete", on)
            }
        }

        Row {
            width: parent.width
            spacing: Theme.gap3

            Icon {
                y: Math.round((Theme.body.pixelSize * 1.35 - height) / 2)
                name: "ban"
            }

            Words {
                width: parent.width - x
                text: "Money is out of bounds, for this task and for every other. It never pays, buys or transfers anything, and there is no switch for that."
            }
        }
    }

    Part {
        width: parent.width
        title: "What does it remember?"

        Segments {
            width: parent.width
            label: "What does it remember?"
            value: part.view.memory
            options: [
                {
                    key: "off",
                    words: "Nothing"
                },
                {
                    key: "own",
                    words: "Its own notebook"
                },
                {
                    key: "shared",
                    words: "A shared notebook"
                }
            ]
            onAsked: key => part.editor.write("memory", key)
        }

        Words {
            width: parent.width
            color: Theme.soft
            text: ({
                    "off": "Each time stands alone. Right for lights and alarms.",
                    "own": "After each run it writes down how things stand, and reads that before the next one. You can read and change it too.",
                    "shared": "Several tasks read and write the same notebook, so that one can go on where another has stopped."
                })[part.view.memory] ?? ""
        }

        Column {
            width: parent.width
            visible: part.view.memory === "shared"
            spacing: Theme.gap2

            Field {
                id: notebook

                width: parent.width
                label: "Name of the notebook"
                placeholderText: "Name of the notebook, such as: Learning"
                value: part.view.notebook
                onTextEdited: part.editor.write("notebook", text)
            }

            Flow {
                width: parent.width
                spacing: Theme.gap2

                Repeater {
                    model: Rows {
                        rows: part.view.notebooks
                    }

                    Chip {
                        required property var row

                        text: row.words
                        chooses: true
                        chosen: row.key === part.view.notebook
                        onClicked: {
                            notebook.text = row.key;
                            part.editor.write("notebook", row.key);
                        }
                    }
                }
            }
        }
    }
}
