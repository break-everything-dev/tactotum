import QtQuick
import Tactotum

// A task wants to do something that it may not do alone, and stands still until somebody answers. Nothing
// else in the window looks like this.
Rectangle {
    id: sheet

    required property var question
    required property var day

    readonly property bool wide: width > Theme.sized(640)

    implicitHeight: (wide ? Math.max(words.height, answers.height) : words.height + Theme.gap4 + answers.height) + 2 * Theme.gap5
    radius: Theme.corner
    color: Theme.tip
    Accessible.role: Accessible.AlertMessage
    Accessible.name: question.asks + " " + question.what + " " + question.until

    Column {
        id: words

        x: Theme.gap5
        y: Theme.gap5
        width: sheet.wide ? parent.width - answers.width - 3 * Theme.gap5 : parent.width - 2 * x
        spacing: Theme.gap1

        Words {
            width: parent.width
            text: sheet.question.asks
            color: Theme.tipInk
            Accessible.ignored: true
        }

        Heading {
            width: parent.width
            text: sheet.question.what
            font: Theme.titled(26)
            color: Theme.tipInk
        }

        Words {
            width: parent.width
            text: sheet.question.until
            color: Theme.tipInk
            Accessible.ignored: true
        }
    }

    Row {
        id: answers

        x: sheet.wide ? parent.width - width - Theme.gap5 : Theme.gap5
        y: sheet.wide ? (parent.height - height) / 2 : words.y + words.height + Theme.gap4
        spacing: Theme.gap2

        Button {
            look: "solid"
            asking: true
            symbol: "check"
            text: "Yes, do it"
            Accessible.description: sheet.question.what
            onClicked: sheet.day.answer(sheet.question.run, true)
        }

        Button {
            asking: true
            text: "No"
            Accessible.description: sheet.question.what
            onClicked: sheet.day.answer(sheet.question.run, false)
        }
    }
}
