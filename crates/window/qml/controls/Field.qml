import QtQuick
import QtQuick.Templates as T
import Tactotum

// A line to write in. `value` is what the page knows; what somebody writes is theirs until they are done,
// which `settled` says.
T.TextField {
    id: control

    property string value: ""
    required property string label

    signal settled(string words)

    implicitWidth: Theme.sized(300)
    implicitHeight: Theme.control
    leftPadding: Theme.gap4
    rightPadding: Theme.gap4
    verticalAlignment: TextInput.AlignVCenter
    font: Theme.body
    color: Theme.ink
    placeholderTextColor: Theme.soft
    selectionColor: Theme.tip
    selectedTextColor: Theme.tipInk
    selectByMouse: true
    opacity: enabled ? 1 : 0.45
    Accessible.role: Accessible.EditableText
    Accessible.name: label

    onValueChanged: if (!activeFocus)
        text = value
    Component.onCompleted: text = value
    onEditingFinished: if (text !== value)
        settled(text)

    Text {
        anchors.fill: parent
        leftPadding: control.leftPadding
        rightPadding: control.rightPadding
        verticalAlignment: Text.AlignVCenter
        visible: control.text === "" && control.preeditText === ""
        text: control.placeholderText
        font: control.font
        color: control.placeholderTextColor
        elide: Text.ElideRight
        Accessible.ignored: true
    }

    background: Rectangle {
        color: Theme.well
        radius: Math.min(height / 2, Theme.round)
        border.width: Theme.line
        border.color: control.activeFocus ? Theme.focus : Theme.edge
    }
}
