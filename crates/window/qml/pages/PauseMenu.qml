import QtQuick
import Tactotum

// For how long nothing should start by itself: until somebody says so, or for so many days.
Slip {
    id: menu

    // When a pause of one, two, three … days would end.
    required property var ends
    property int days: 7

    signal chosen(int days)

    function choose(days: int) {
        chosen(days);
        close();
    }

    x: 0
    contentItem: Column {
        spacing: Theme.gap3

        Words {
            width: parent.width
            text: "Nothing starts by itself. What is running goes on, and you can still start things by hand."
        }

        Button {
            focus: true
            look: "solid"
            text: "Until I say so"
            onClicked: menu.choose(0)
        }

        Button {
            text: "Until tomorrow"
            onClicked: menu.choose(1)
        }

        Flow {
            width: parent.width
            spacing: Theme.gap2

            Stepper {
                label: "For how many days"
                words: menu.days + " days"
                number: menu.days
                from: 2
                to: menu.ends.length
                onAsked: number => menu.days = number
            }

            Button {
                text: "Until " + (menu.ends[menu.days - 1] ?? "")
                onClicked: menu.choose(menu.days)
            }
        }
    }
}
