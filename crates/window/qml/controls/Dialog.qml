import QtQuick
import QtQuick.Templates as T
import Tactotum

// Something that has to be decided before anything else. Escape and a press beside it are always "no", so "no" has to be
// what nobody regrets.
T.Dialog {
    id: dialog

    // The button that does it, and the one that does not.
    property string yes: ""
    property string no: "Cancel"
    // A third way, where there is one.
    property string other: ""
    // Whether something is lost or allowed for good. Then "no" is what the eye and the Enter key find.
    property bool grave: false

    signal otherwise
    property real widest: 480

    parent: T.Overlay.overlay
    x: parent ? Math.round((parent.width - width) / 2) : 0
    y: parent ? Math.round((parent.height - height) / 2) : 0
    width: Math.min(Theme.sized(widest), (parent?.width ?? 0) - 2 * Theme.gap5)
    height: Math.min(implicitHeight, (parent?.height ?? 0) - 2 * Theme.gap5)
    implicitHeight: implicitContentHeight + topPadding + bottomPadding + (header?.implicitHeight ?? 0) + (footer?.implicitHeight ?? 0)
    padding: Theme.gap5
    topPadding: Theme.gap3
    modal: true
    focus: true

    header: Heading {
        text: dialog.title
        leftPadding: Theme.gap5
        rightPadding: Theme.gap5
        topPadding: Theme.gap5
    }

    footer: Item {
        implicitHeight: buttons.implicitHeight + Theme.gap5
        visible: dialog.yes !== "" || dialog.no !== ""

        Flow {
            id: buttons

            x: Theme.gap5
            // Not that of the parent, which only follows once the height is known.
            width: dialog.width - 2 * Theme.gap5
            spacing: Theme.gap2

            Button {
                visible: dialog.yes !== ""
                focus: !dialog.grave
                look: dialog.grave ? "outline" : "solid"
                text: dialog.yes
                onClicked: dialog.accept()
            }

            Button {
                visible: dialog.other !== ""
                text: dialog.other
                onClicked: {
                    dialog.close();
                    dialog.otherwise();
                }
            }

            Button {
                visible: dialog.no !== ""
                focus: dialog.grave
                look: dialog.grave ? "solid" : "outline"
                text: dialog.no
                onClicked: dialog.reject()
            }
        }
    }

    background: Rectangle {
        color: Theme.sheet
        radius: Theme.corner
        border.width: Theme.dark ? Theme.line : 0
        border.color: Theme.edge
    }

    T.Overlay.modal: Rectangle {
        color: Theme.shade
    }
}
