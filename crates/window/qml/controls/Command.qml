import QtQuick
import Tactotum

// Something to enter in a terminal, to be read, selected or copied.
Rectangle {
    id: command

    required property string words

    implicitWidth: text.implicitWidth + copy.width + 2 * Theme.gap3
    implicitHeight: Math.max(text.implicitHeight + 2 * Theme.gap2, copy.height)
    radius: Theme.corner
    color: Theme.well
    border.width: 1
    border.color: Theme.edge

    TextEdit {
        id: text

        x: Theme.gap3
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - copy.width - 2 * Theme.gap3
        text: command.words
        readOnly: true
        selectByMouse: true
        activeFocusOnTab: false
        font: Theme.body
        color: Theme.ink
        selectionColor: Theme.tip
        selectedTextColor: Theme.tipInk
        wrapMode: TextEdit.Wrap
        textFormat: TextEdit.PlainText
        Accessible.role: Accessible.StaticText
        Accessible.name: command.words
    }

    IconButton {
        id: copy

        property bool done: false

        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        symbol: done ? "check" : "copy"
        tip: done ? "Copied" : "Copy it"
        Accessible.name: tip + ": " + command.words
        onClicked: {
            text.selectAll();
            text.copy();
            text.deselect();
            done = true;
        }
    }
}
