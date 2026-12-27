import QtQuick
import Tactotum

// Something small to press: a suggestion, or one of many that can be chosen together.
Pressable {
    id: chip

    // It can be chosen, and is.
    property bool chooses: false
    property bool chosen: false

    implicitWidth: implicitContentWidth + leftPadding + rightPadding
    implicitHeight: Theme.sized(32)
    horizontalPadding: Theme.sized(12)
    hoverEnabled: true
    Accessible.role: chooses ? Accessible.CheckBox : Accessible.Button
    Accessible.name: text
    Accessible.checkable: chooses
    Accessible.checked: chosen

    contentItem: Row {
        spacing: Theme.gap1

        Icon {
            anchors.verticalCenter: parent.verticalCenter
            visible: chip.chosen
            name: "check"
            size: Theme.sized(16)
            color: Theme.traceInk
        }

        Words {
            anchors.verticalCenter: parent.verticalCenter
            text: chip.text
            font: Theme.small
            color: chip.chosen ? Theme.traceInk : Theme.ink
            wrapMode: Text.NoWrap
            Accessible.ignored: true
        }
    }
    background: Rectangle {
        radius: height / 2
        color: chip.chosen ? Theme.trace : chip.hovered ? Theme.hover : "transparent"
        border.width: chip.chosen ? 0 : 1
        border.color: Theme.edge
    }

    HoverHandler {
        cursorShape: Qt.PointingHandCursor
    }

    FocusRing {
        shown: chip.visualFocus
    }
}
