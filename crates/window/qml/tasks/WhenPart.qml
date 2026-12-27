pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// When, in the owner's words, and underneath how it is understood, at every letter.
Part {
    id: part

    required property var view
    required property Editor editor

    title: "When?"

    Field {
        id: when

        width: parent.width
        implicitHeight: Theme.sized(48)
        font: Theme.written(18)
        label: "When?"
        placeholderText: "Such as: weekdays at 7:30"
        value: part.view.when
        Accessible.description: reading.text + ". " + part.view.next
        onTextEdited: part.editor.write("when", text)
    }

    Row {
        width: parent.width
        spacing: Theme.gap3

        Touch {
            id: sign

            size: Theme.sized(24)
            how: ({
                    "good": "done",
                    "bad": "failed",
                    "none": "ahead"
                })[part.view.understood] ?? "ahead"
        }

        Column {
            width: parent.width - sign.width - parent.spacing
            spacing: 2

            Words {
                id: reading

                width: parent.width
                text: part.view.reading
                font: part.view.understood === "good" || part.view.timeless ? Theme.strong : Theme.body
                color: part.view.understood === "bad" ? Theme.trouble : Theme.ink
            }

            Words {
                width: parent.width
                visible: text !== ""
                text: part.view.next
                color: Theme.soft
            }

            Repeater {
                model: part.view.notes

                Said {
                    required property string modelData

                    width: parent?.width ?? 0
                    text: modelData
                }
            }
        }
    }

    Message {
        width: parent.width
        visible: part.view.offer !== ""
        symbol: "clock"
        words: part.view.offered
        button: part.view.offer
        onPressed: part.editor.takeOffer()
    }

    Row {
        visible: part.view.at !== "" || part.view.out !== ""
        width: parent.width
        spacing: Theme.gap2

        Button {
            id: skip

            visible: part.view.at !== ""
            symbol: "skip-forward"
            text: "Skip…"
            onClicked: skipping.open()

            SkipMenu {
                id: skipping

                x: 0
                title: part.view.heading
                onceWords: part.view.once
                from: part.view.from
                againToday: part.view.again_today
                onOnce: part.editor.skipAt(part.view.at)
                onToday: part.editor.skipToday()
                onTimes: count => part.editor.skip(count)
            }
        }

        Words {
            width: parent.width - (skip.visible ? skip.width + parent.spacing : 0) - (undo.visible ? undo.width + parent.spacing : 0)
            height: Math.max(implicitHeight, Theme.control)
            verticalAlignment: Text.AlignVCenter
            text: part.view.out
            color: Theme.soft
        }

        Button {
            id: undo

            visible: part.view.out !== ""
            look: "quiet"
            symbol: "undo-2"
            text: "Do it after all"
            onClicked: part.editor.undoSkip()
        }
    }

    Button {
        visible: part.view.askable || part.view.asking
        symbol: "circle-question-mark"
        text: part.view.asking ? "Thinking about it…" : "Ask a model what I mean"
        enabled: part.view.askable
        onClicked: part.editor.askWhen()
    }

    Message {
        width: parent.width
        visible: part.view.means !== ""
        symbol: "circle-question-mark"
        words: "Do you mean: " + part.view.means + "?"
        button: "Yes"
        onPressed: {
            when.text = part.view.means;
            part.editor.write("when", part.view.means);
        }
    }

    Words {
        width: parent.width
        visible: text !== ""
        text: part.view.unknown
        color: Theme.soft
    }

    Flow {
        width: parent.width
        spacing: Theme.gap2

        Repeater {
            model: ["Every day at 7:30", "Weekdays at 18:00", "On the 1st of every month at 9:00", "Every 2 hours from 8:00 to 20:00"]

            Chip {
                required property string modelData

                text: modelData
                onClicked: {
                    when.text = modelData;
                    part.editor.write("when", modelData);
                }
            }
        }
    }

    Setting {
        visible: part.view.understood === "good" && !part.view.new
        title: "On its own time"
        note: part.view.enabled ? "It starts by itself." : "It waits until you switch it on again. You can still start it by hand."

        Switch {
            label: "On its own time"
            on: part.view.enabled
            onAsked: on => part.editor.switchTo("enabled", on)
        }
    }
}
