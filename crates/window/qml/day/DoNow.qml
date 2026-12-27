import QtQuick
import Tactotum

// Say it, and it is done: once, or from now on.
Item {
    id: line

    // What is said about a time that stands in the words.
    required property string wish

    signal once(string words)
    signal task(string words)
    signal written(string words)

    readonly property bool wide: width > Theme.sized(680)

    implicitHeight: heard.visible ? heard.y + heard.height : wide ? words.height : acts.y + acts.height

    function clear() {
        words.text = "";
    }

    Field {
        id: words

        width: line.wide ? parent.width - acts.width - Theme.gap2 : parent.width
        height: Theme.sized(52)
        leftPadding: Theme.sized(20)
        font: Theme.written(18)
        label: "What should be done now?"
        placeholderText: "What should be done now?"
        onTextChanged: line.written(text)
        onAccepted: if (text.trim() !== "")
            line.once(text)
    }

    Row {
        id: acts

        x: line.wide ? parent.width - width : 0
        y: line.wide ? (words.height - height) / 2 : words.height + Theme.gap2
        spacing: Theme.gap2

        Button {
            look: words.text.trim() === "" ? "outline" : "solid"
            enabled: words.text.trim() !== ""
            text: "Do it once"
            onClicked: line.once(words.text)
        }

        Button {
            text: "Make it a task"
            enabled: words.text.trim() !== ""
            onClicked: line.task(words.text)
        }
    }

    Words {
        id: heard

        y: (line.wide ? words.height : acts.y + acts.height) + Theme.gap2
        x: Theme.sized(20)
        width: parent.width - x
        visible: text !== "" && words.text.trim() !== ""
        text: line.wish
        color: Theme.soft
    }
}
