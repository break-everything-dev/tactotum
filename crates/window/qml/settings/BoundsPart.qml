pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// What no task may touch: money, always, and whatever the owner adds.
Part {
    id: part

    required property Preferences preferences
    readonly property var bounds: preferences.view.bounds

    title: "Out of bounds"

    Row {
        width: parent.width
        spacing: Theme.gap3

        Icon {
            y: Math.round((Theme.body.pixelSize * 1.35 - height) / 2)
            name: "ban"
        }

        Words {
            width: parent.width - x
            text: "Money is out of bounds and cannot be switched on. Tactotum opens no banks, wallets or shops at the checkout, whoever asks for it: a task, a model, or you in this window."
        }
    }

    Column {
        id: apps

        width: parent.width

        Repeater {
            model: Rows {
                rows: part.bounds.apps
            }

            Item {
                id: app

                required property var row
                readonly property bool narrow: width < Theme.sized(560)

                width: apps.width
                height: (narrow ? words.height + (act.visible ? act.height + Theme.gap1 : 0) : Math.max(words.height, act.height)) + Theme.gap3

                Column {
                    id: words

                    width: app.narrow ? parent.width : parent.width - act.width - Theme.gap4

                    Words {
                        width: parent.width
                        text: app.row.label
                        font: Theme.strong
                    }

                    Words {
                        width: parent.width
                        text: app.row.why
                        color: Theme.soft
                    }
                }

                Button {
                    id: act

                    visible: app.row.act !== "none"
                    width: visible ? implicitWidth : 0
                    x: app.narrow ? 0 : parent.width - width
                    y: app.narrow ? words.height + Theme.gap1 : Math.max(0, (words.height - height) / 2)
                    text: ({
                            "harmless": "It has nothing to do with money…",
                            "suspect": "Out of bounds after all",
                            "remove": "May be used again"
                        })[app.row.act] ?? ""
                    Accessible.name: text.replace("…", "") + ", " + app.row.label
                    onClicked: {
                        if (app.row.act !== "harmless")
                            return part.preferences.bound(app.row.key, app.row.act);
                        opening.app = app.row;
                        opening.open();
                    }
                }
            }
        }
    }

    Words {
        width: parent.width
        visible: part.bounds.apps.length === 0
        text: "The apps on your phone are listed here while it is connected."
        color: Theme.soft
    }

    Setting {
        visible: part.bounds.others.length > 0
        title: "Keep it away from another app"
        note: "Such as your messages or your mail."
        stacked: true

        Choice {
            width: Math.min(Theme.sized(420), part.width)
            label: "Keep it away from another app"
            placeholder: "Choose an app"
            options: part.bounds.others
            chosen: ""
            onAsked: key => part.preferences.bound(key, "add")
        }
    }

    Dialog {
        id: opening

        property var app: null

        widest: 560
        title: "Let tasks use " + (app?.label ?? "") + "?"
        yes: "Let tasks open " + (app?.label ?? "")
        no: "No, keep away from it"
        grave: true
        onAccepted: part.preferences.bound(app.key, "harmless")

        contentItem: Words {
            text: opening.app?.asks ?? ""
        }
    }
}
