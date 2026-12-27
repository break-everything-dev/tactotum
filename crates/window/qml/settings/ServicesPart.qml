pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// The services that can be asked, their keys, and a way to add one.
Column {
    id: part

    required property Preferences preferences
    readonly property var models: preferences.view.models

    spacing: Theme.gap4

    Repeater {
        model: Rows {
            rows: part.models.services
        }

        Rectangle {
            id: service

            required property var row
            property bool keying: false

            width: part.width
            implicitHeight: inside.height + 2 * Theme.gap4
            radius: Theme.corner
            color: Theme.sheet

            Column {
                id: inside

                x: Theme.gap4
                y: Theme.gap4
                width: parent.width - 2 * x
                spacing: Theme.gap2

                Words {
                    width: parent.width
                    text: service.row.label
                    font: Theme.large
                }

                Words {
                    width: parent.width
                    text: service.row.provider + ", " + service.row.address
                    color: Theme.soft
                }

                Words {
                    width: parent.width
                    text: service.row.state
                    color: service.row.trouble ? Theme.trouble : Theme.ink
                }

                Flow {
                    width: parent.width
                    spacing: Theme.gap2

                    Button {
                        visible: service.row.locked && !service.keying
                        symbol: "key-round"
                        text: service.row.has_key ? "Change the key" : "Give it a key"
                        onClicked: service.keying = true
                    }

                    Field {
                        id: key

                        visible: service.keying
                        width: Theme.sized(280)
                        label: "Key for " + service.row.label
                        placeholderText: "Key"
                        echoMode: TextInput.Password
                        inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText
                        onAccepted: keep.click()
                    }

                    Button {
                        id: keep

                        visible: service.keying
                        text: "Keep it"
                        enabled: key.text.trim() !== "" && part.preferences.view.keyring
                        onClicked: {
                            part.preferences.setKey(service.row.key, key.text);
                            key.text = "";
                            service.keying = false;
                        }
                    }

                    Button {
                        visible: service.row.has_key && !service.keying
                        look: "quiet"
                        text: "Forget the key"
                        onClicked: part.preferences.setKey(service.row.key, "")
                    }

                    Button {
                        look: "quiet"
                        symbol: "trash-2"
                        text: "Remove"
                        Accessible.name: "Remove " + service.row.label
                        onClicked: part.preferences.removeService(service.row.key)
                    }
                }
            }
        }
    }

    Button {
        visible: !form.visible
        symbol: "plus"
        text: "Add one"
        Accessible.name: "Add a service"
        onClicked: {
            form.begin("anthropic");
            form.visible = true;
        }
    }

    Column {
        id: form

        property string key: ""
        readonly property var kind: part.models.kinds.find(kind => kind.key === key) ?? part.models.kinds[0]

        function begin(key: string) {
            form.key = key;
            name.text = form.kind.name;
            address.text = "";
        }

        width: parent.width
        visible: false
        spacing: Theme.gap3

        Choice {
            width: Math.min(parent.width, Theme.sized(420))
            label: "Kind of service"
            chosen: form.key
            options: part.models.kinds
            onAsked: key => form.begin(key)
        }

        // What leaves the computer has to be known before, and not afterwards.
        Message {
            width: parent.width
            symbol: "eye"
            words: form.kind.note
        }

        Flow {
            width: parent.width
            spacing: Theme.gap2

            Field {
                id: name

                width: Theme.sized(200)
                label: "Name of the service"
                placeholderText: "What to call it"
            }

            Field {
                id: address

                visible: form.kind.address !== ""
                width: Theme.sized(320)
                label: "Address"
                placeholderText: "Such as " + form.kind.address
                inputMethodHints: Qt.ImhUrlCharactersOnly
            }

            Field {
                id: secret

                width: Theme.sized(280)
                visible: form.kind.locked
                label: "Key"
                placeholderText: form.kind.address !== "" ? "Key, if it wants one" : "Key"
                echoMode: TextInput.Password
                inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText
            }
        }

        Words {
            width: parent.width
            visible: form.kind.locked
            text: part.preferences.view.keyring ? "A key is like a password: it tells the service who is asking, and who pays. You make one on its website, under “API keys”. It is kept where this desktop keeps passwords, and goes to this service and nowhere else." : "A key is like a password for the service. This desktop has no keyring to keep one in."
            color: Theme.soft
        }

        Words {
            width: parent.width
            visible: text !== ""
            text: part.preferences.trouble
            color: Theme.trouble
            font: Theme.strong
            Accessible.role: Accessible.AlertMessage
        }

        Flow {
            width: parent.width
            spacing: Theme.gap2

            Button {
                text: "Add it"
                enabled: name.text.trim() !== ""
                onClicked: if (part.preferences.addService(name.text, form.key, address.text, secret.text)) {
                    name.text = "";
                    address.text = "";
                    secret.text = "";
                    form.visible = false;
                }
            }

            Button {
                look: "quiet"
                text: "Cancel"
                onClicked: {
                    secret.text = "";
                    form.visible = false;
                }
            }
        }
    }
}
