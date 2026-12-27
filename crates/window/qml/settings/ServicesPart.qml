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
                        text: "Put it into the keyring"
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
        text: "Add a service"
        onClicked: {
            form.visible = true;
            name.forceActiveFocus();
        }
    }

    Column {
        id: form

        property string kind: "openai"

        width: parent.width
        visible: false
        spacing: Theme.gap3

        Choice {
            width: Math.min(parent.width, Theme.sized(420))
            label: "Kind of service"
            chosen: form.kind
            options: [
                {
                    key: "openai",
                    words: "OpenAI, or whatever speaks like it"
                },
                {
                    key: "anthropic",
                    words: "Anthropic"
                },
                {
                    key: "gemini",
                    words: "Google Gemini"
                },
                {
                    key: "ollama",
                    words: "Ollama on another computer"
                }
            ]
            onAsked: key => form.kind = key
        }

        Words {
            width: parent.width
            text: form.kind === "openai" ? "LM Studio, llama.cpp, vLLM and OpenRouter speak like OpenAI too. Then an address is needed; without one it is OpenAI itself." : form.kind === "ollama" ? "Its address, such as http://attic:11434." : "The address can stay empty."
            color: Theme.soft
        }

        Flow {
            width: parent.width
            spacing: Theme.gap2

            Field {
                id: name

                width: Theme.sized(200)
                label: "Name of the service"
                placeholderText: "Name"
            }

            Field {
                id: address

                width: Theme.sized(320)
                label: "Address"
                placeholderText: form.kind === "ollama" ? "http://attic:11434" : "Address, if it is not the usual one"
                inputMethodHints: Qt.ImhUrlCharactersOnly
            }

            Field {
                id: secret

                width: Theme.sized(280)
                visible: form.kind !== "ollama"
                label: "Key"
                placeholderText: "Key"
                echoMode: TextInput.Password
                inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText
            }
        }

        Words {
            width: parent.width
            visible: form.kind !== "ollama"
            text: part.preferences.view.keyring ? "The key goes into the keyring of this desktop and to this service, and nowhere else." : "This desktop has no keyring, so no key can be kept."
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
                onClicked: if (part.preferences.addService(name.text, form.kind, address.text, secret.text)) {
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
