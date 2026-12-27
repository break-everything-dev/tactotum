import QtQuick
import Tactotum

// How often to leave a task out: exactly this time, for the rest of the day, or the next few times.
Slip {
    id: menu

    required property string title
    // `Only tomorrow at 19:30`, and from when several times are counted.
    required property string onceWords
    required property string from
    // It is due more than once today.
    property bool againToday: false

    signal once
    signal today
    signal times(int count)

    property int count: 3

    function choose(done: var) {
        done();
        close();
    }

    contentItem: Column {
        spacing: Theme.gap3

        Words {
            width: parent.width
            text: "Leave out “" + menu.title + "”"
            font: Theme.strong
        }

        Button {
            focus: true
            look: "solid"
            text: menu.onceWords
            onClicked: menu.choose(menu.once)
        }

        Button {
            visible: menu.againToday
            text: "All that is left of today"
            onClicked: menu.choose(menu.today)
        }

        Column {
            width: parent.width

            Flow {
                width: parent.width
                spacing: Theme.gap2

                Stepper {
                    label: "How many times"
                    words: menu.count + " times"
                    number: menu.count
                    from: 2
                    to: 60
                    onAsked: number => menu.count = number
                }

                Button {
                    text: "Leave out"
                    Accessible.name: "Leave out the next " + menu.count + " times"
                    onClicked: menu.choose(() => menu.times(menu.count))
                }
            }

            Words {
                width: parent.width
                text: menu.from
                color: Theme.soft
            }
        }
    }
}
