pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// Who decides what to do on the phone. One choice is enough; the rest is folded away.
Column {
    id: part

    required property Preferences preferences
    // The first steps show only what is needed.
    property bool brief: false
    readonly property var models: preferences.view.models

    spacing: Theme.gap5

    Message {
        width: parent.width
        visible: part.models.advice !== ""
        words: part.models.advice
        button: "Look again"
        onPressed: part.preferences.findModels()
    }

    // Whoever has none yet needs it at once.
    PicksPart {
        width: parent.width
        visible: part.models.options.length === 0 && part.models.advice !== ""
        preferences: part.preferences
    }

    Setting {
        visible: part.models.options.length > 0
        title: "The model that decides"
        note: "It is asked whenever something on the phone is new. One that can see also gets along with games and maps."
        stacked: true

        Column {
            width: parent?.width ?? 0
            spacing: Theme.gap3

            Flow {
                width: parent.width
                spacing: Theme.gap2

                Choice {
                    width: Math.min(Theme.sized(420), part.width)
                    label: "The model that decides"
                    placeholder: "Choose one"
                    options: part.models.options
                    chosen: part.models.decide
                    onAsked: key => {
                        part.preferences.give("decide", key);
                        part.preferences.tryModel(key);
                    }
                }

                Button {
                    symbol: "play"
                    text: "Try it"
                    enabled: part.models.decide !== "" && !part.models.trying
                    onClicked: part.preferences.tryModel(part.models.decide)
                }
            }

            Row {
                width: parent.width
                visible: part.models.words !== ""
                spacing: Theme.gap2

                Touch {
                    id: sign

                    visible: part.models.state !== "none"
                    size: Theme.sized(22)
                    how: part.models.state === "bad" ? "failed" : "done"
                }

                Words {
                    width: parent.width - (sign.visible ? sign.width + parent.spacing : 0)
                    text: part.models.words
                }
            }
        }
    }

    Fold {
        width: parent.width
        visible: part.models.options.length > 0
        title: "Which one should I take?"
        note: part.models.fits !== "" ? part.models.fits : "What we have tried, and what each of them needs"

        PicksPart {
            width: parent?.width ?? 0
            preferences: part.preferences
        }
    }

    Setting {
        visible: !part.brief
        title: "Only ask models on this computer"
        note: part.models.only_here ? "Nothing about your phone leaves this computer." : "A service on the internet that you add below gets to see what is on the phone's screen, whenever it is asked."

        Switch {
            label: "Only ask models on this computer"
            note: "Whether services on other computers are left alone"
            on: part.models.only_here
            onAsked: on => part.preferences.switchTo("only_this_computer", on)
        }
    }

    Fold {
        width: parent.width
        title: "Use one on the internet, or on another computer"
        note: part.models.services.map(service => service.label).join(", ")

        ServicesPart {
            width: parent?.width ?? 0
            preferences: part.preferences
        }
    }

    Fold {
        width: parent.width
        visible: !part.brief
        title: "A model for every job"
        note: "Another one for pictures, for hard questions, or for some tasks"

        Repeater {
            model: Rows {
                rows: part.models.jobs
            }

            Setting {
                id: job

                required property var row

                title: row.title
                note: row.note
                stacked: true

                Choice {
                    width: Math.min(Theme.sized(420), part.width)
                    label: job.row.title
                    options: job.row.options
                    chosen: job.row.chosen
                    onAsked: key => part.preferences.give(job.row.key, key)
                }
            }
        }

        Setting {
            title: "Sets"
            note: "A set is a choice of models with a name. Every task can use another one, such as a clever one for a game and a quick one for the lights."
            stacked: true

            Column {
                width: parent?.width ?? 0
                spacing: Theme.gap3

                Segments {
                    width: parent.width
                    visible: part.models.sets.length > 0
                    label: "Set"
                    value: part.models.set
                    options: part.models.sets
                    onAsked: key => part.preferences.openSet(key)
                }

                Flow {
                    width: parent.width
                    visible: part.models.sets.length > 1
                    spacing: Theme.gap2

                    Button {
                        text: "Use “" + part.models.set + "” unless a task says otherwise"
                        visible: part.models.set !== part.models.usual
                        onClicked: part.preferences.useSet(part.models.set)
                    }

                    Button {
                        look: "quiet"
                        symbol: "trash-2"
                        text: "Remove it"
                        visible: part.models.set !== part.models.usual
                        onClicked: part.preferences.removeSet(part.models.set)
                    }

                    Words {
                        visible: part.models.set === part.models.usual
                        text: "This is the one that tasks use unless they say otherwise."
                        color: Theme.soft
                    }
                }

                Flow {
                    width: parent.width
                    spacing: Theme.gap2

                    Field {
                        id: name

                        width: Theme.sized(230)
                        label: "Name of a new set"
                        placeholderText: "Name of a new set"
                        onAccepted: add.click()
                    }

                    Button {
                        id: add

                        symbol: "plus"
                        text: "Add it"
                        enabled: name.text.trim() !== ""
                        onClicked: {
                            part.preferences.addSet(name.text);
                            name.text = "";
                        }
                    }
                }
            }
        }
    }
}
