pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// What hardly anybody changes.
Fold {
    id: part

    required property var view
    required property Editor editor

    title: "Everything else"
    note: view.unusual
    onOpenChanged: if (open)
        editor.lookUpApps()

    Setting {
        title: "If somebody is using the phone"
        note: part.view.in_use_words
        stacked: true

        Segments {
            width: parent?.width ?? 0
            label: "If somebody is using the phone"
            value: part.view.in_use
            options: [
                {
                    key: "wait",
                    words: "Wait"
                },
                {
                    key: "skip",
                    words: "Leave it out"
                },
                {
                    key: "run",
                    words: "Do it anyway"
                }
            ]
            onAsked: key => part.editor.write("in_use", key)
        }
    }

    Setting {
        title: "Which apps it may use"
        note: part.view.apps_words
        stacked: true

        Column {
            width: parent?.width ?? 0
            spacing: Theme.gap2

            Flow {
                width: parent.width
                spacing: Theme.gap2

                Repeater {
                    model: Rows {
                        rows: part.view.apps
                    }

                    Chip {
                        required property var row

                        text: row.label
                        chooses: true
                        chosen: row.on
                        onClicked: part.editor.allow(row.key, !row.on)
                    }
                }
            }

            Words {
                width: parent.width
                visible: part.view.apps.length === 0
                text: "The apps can be chosen here while the phone is connected."
                font: Theme.small
                color: Theme.soft
            }
        }
    }

    Setting {
        visible: part.view.phones.length > 0
        title: "On which phone"

        Choice {
            width: Math.min(Theme.sized(280), part.width)
            label: "On which phone"
            options: part.view.phones
            chosen: part.view.phone
            onAsked: key => part.editor.write("phone", key)
        }
    }

    Setting {
        title: "Give up after"
        note: "A task that takes longer than this has lost its way."

        Stepper {
            label: "Give up after"
            words: part.view.minutes_words
            number: part.view.minutes
            to: 120
            by: part.view.minutes >= 20 ? 10 : part.view.minutes >= 10 ? 5 : 1
            onAsked: number => part.editor.write("minutes", String(number))
        }
    }

    Setting {
        title: "Film it"
        note: part.view.film ? "You can watch afterwards what was done. The film is thrown away after a few days." : "Only the steps are written down."

        Switch {
            label: "Film it"
            on: part.view.film
            onAsked: on => part.editor.switchTo("film", on)
        }
    }

    Setting {
        visible: part.view.sets.length > 1
        title: "Models"
        note: "Who decides what to do. The sets are made in the settings."

        Choice {
            width: Math.min(Theme.sized(280), part.width)
            label: "Models"
            options: part.view.sets
            chosen: part.view.models
            onAsked: key => part.editor.write("models", key)
        }
    }
}
