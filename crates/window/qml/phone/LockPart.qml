import QtQuick
import Tactotum

// The code that unlocks the phone while nobody is there: what happens to it, and how to do without.
Part {
    id: part

    required property Handset handset
    readonly property var view: handset.view
    property string kind: "pin"

    title: "When the phone is locked"

    Words {
        width: parent.width
        text: part.view.code.words
    }

    Column {
        width: parent.width
        visible: !part.view.code.kept && part.view.code.possible
        spacing: Theme.gap3

        Words {
            width: parent.width
            text: "If you give it here, the code goes into the keyring of this desktop, where it is encrypted, and from there only to the phone. It appears in no film, no picture and no log, and no model ever sees it."
            color: Theme.soft
        }

        Segments {
            width: parent.width
            label: "Kind of code"
            value: part.kind
            options: [
                {
                    key: "pin",
                    words: "PIN"
                },
                {
                    key: "password",
                    words: "Password"
                },
                {
                    key: "pattern",
                    words: "Pattern"
                }
            ]
            onAsked: key => {
                part.kind = key;
                code.text = "";
                pad.pattern = "";
            }
        }

        PatternPad {
            id: pad

            visible: part.kind === "pattern"
            onDrawn: pattern => code.text = pattern
        }

        Flow {
            width: parent.width
            spacing: Theme.gap2

            Field {
                id: code

                width: Theme.sized(230)
                label: ({
                        "pin": "PIN of the phone",
                        "password": "Password of the phone",
                        "pattern": "Dots of the pattern as numbers from 1 to 9"
                    })[part.kind] ?? ""
                placeholderText: part.kind === "pattern" ? "Or as numbers: 1478" : ""
                echoMode: TextInput.Password
                inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText
                onTextEdited: pad.pattern = part.kind === "pattern" ? text : ""
                onAccepted: keep.click()
            }

            Button {
                id: keep

                symbol: "lock"
                text: part.view.busy === "keeping" ? "One moment…" : "Put it into the keyring"
                enabled: code.text !== "" && part.view.busy === ""
                onClicked: part.handset.keepCode(part.kind, code.text)
            }
        }

        Connections {
            target: part.handset

            function onCodeKept() {
                code.text = "";
                pad.pattern = "";
            }
        }
    }

    Flow {
        width: parent.width
        visible: part.view.code.kept
        spacing: Theme.gap2

        Button {
            symbol: "lock-open"
            text: part.view.busy === "unlocking" ? "Trying…" : "Try it out"
            tip: "Locks the phone and unlocks it again, once"
            enabled: part.view.busy === "" && part.view.ready
            onClicked: part.handset.tryUnlocking()
        }

        Button {
            look: "quiet"
            text: "Remove the code"
            onClicked: part.handset.forgetCode()
        }
    }

    Words {
        width: parent.width
        visible: !part.view.code.kept
        text: "Or keep nothing here: in the phone's settings, under “Security”, “Extend Unlock” lets it stay unlocked at home or near a watch that you wear."
        color: Theme.soft
    }
}
