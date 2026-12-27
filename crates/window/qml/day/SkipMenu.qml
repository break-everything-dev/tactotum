import QtQuick
import QtQuick.Templates as T
import Tactotum

// How often to leave a task out: this once, for today, or the next few times.
T.Popup {
    id: menu

    required property string title

    signal once
    signal today
    signal times(int count)

    property int count: 3

    function leave() {
        times(count);
        close();
    }

    y: (parent?.height ?? 0) + Theme.gap1
    x: (parent?.width ?? 0) - width
    width: Theme.sized(330)
    margins: Theme.gap2
    padding: Theme.gap4
    focus: true
    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutside

    contentItem: Column {
        spacing: Theme.gap3

        Words {
            width: parent.width
            text: "Leave out “" + menu.title + "”"
            font: Theme.strong
        }

        Flow {
            width: parent.width
            spacing: Theme.gap2

            Button {
                focus: true
                look: "solid"
                text: "This once"
                onClicked: {
                    menu.once();
                    menu.close();
                }
            }

            Button {
                text: "For today"
                onClicked: {
                    menu.today();
                    menu.close();
                }
            }
        }

        Flow {
            width: parent.width
            spacing: Theme.gap2

            Stepper {
                label: "The next times"
                words: menu.count + " times"
                number: menu.count
                from: 2
                to: 60
                onAsked: number => menu.count = number
            }

            Button {
                look: "quiet"
                text: "Leave out"
                Accessible.name: "Leave out the next " + menu.count + " times"
                onClicked: menu.leave()
            }
        }
    }

    background: Rectangle {
        color: Theme.sheet
        radius: Theme.corner
        border.width: Theme.line
        border.color: Theme.edge
    }
}
