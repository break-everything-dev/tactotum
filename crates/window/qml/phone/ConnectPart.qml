pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// How to connect a phone, step by step, by cable or by Wi-Fi. What the phone calls things is written as it stands there.
Column {
    id: part

    required property Handset handset
    readonly property var view: handset.view
    property string by: "cable"

    spacing: Theme.gap5

    Segments {
        width: parent.width
        label: "How to connect"
        value: part.by
        options: [
            {
                key: "cable",
                words: "By cable"
            },
            {
                key: "wifi",
                words: "By Wi-Fi"
            }
        ]
        onAsked: key => {
            part.by = key;
            if (key === "wifi")
                part.handset.lookAround();
        }
    }

    Column {
        width: parent.width

        Instruction {
            number: 1
            words: "On the phone, open the settings, go to “About phone” and tap “Build number” seven times."
            note: "On some phones it is called “Software information” or “OS version”. The phone then says that you are a developer. That changes nothing by itself."
        }

        Instruction {
            visible: part.by === "cable"
            number: 2
            words: "Go to “System”, “Developer options”, and switch on “USB debugging”."
            note: "This lets a computer that you allow control the phone."
        }

        Instruction {
            visible: part.by === "cable"
            number: 3
            words: "Connect the phone with a cable."
            note: "Some cables only charge. If nothing happens, try another one."
        }

        Instruction {
            visible: part.by === "cable"
            number: 4
            last: true
            words: "The phone asks whether to allow USB debugging. Tick “Always allow from this computer”, and tap “Allow”."
        }

        Instruction {
            visible: part.by === "wifi"
            number: 2
            words: "Go to “System”, “Developer options”, “Wireless debugging”, and switch it on."
            note: "The phone and this computer have to be in the same Wi-Fi. This needs Android 11 or newer."
        }

        Instruction {
            visible: part.by === "wifi"
            number: 3
            words: "Tap “Pair device with pairing code”, and write here what the phone shows."

            Flow {
                width: parent?.width ?? 0
                spacing: Theme.gap2

                Field {
                    id: address

                    width: Theme.sized(230)
                    label: "Address and port"
                    placeholderText: "Address and port"
                    value: part.view.nearby.find(phone => phone.pairing)?.address ?? ""
                }

                Field {
                    id: code

                    width: Theme.sized(130)
                    label: "Pairing code"
                    placeholderText: "Code"
                    inputMethodHints: Qt.ImhDigitsOnly
                    maximumLength: 7
                    onAccepted: pair.click()
                }

                Button {
                    id: pair

                    text: part.view.busy === "pairing" ? "Pairing…" : "Pair"
                    enabled: address.text.trim() !== "" && code.text.trim().length >= 6 && part.view.busy === ""
                    onClicked: part.handset.pair(address.text, code.text)
                }
            }
        }

        Instruction {
            visible: part.by === "wifi"
            number: 4
            last: true
            words: "Close that window on the phone, and connect."
            note: part.view.nobody ? "No phone in the Wi-Fi says that it can be connected. Write the address here that stands under “Wireless debugging”." : ""

            Column {
                width: parent?.width ?? 0
                spacing: Theme.gap2

                Repeater {
                    model: Rows {
                        rows: part.view.nearby.filter(phone => !phone.pairing)
                    }

                    Button {
                        required property var row

                        symbol: "wifi"
                        text: "Connect " + row.name
                        enabled: part.view.busy === ""
                        onClicked: part.handset.connect(row.address)
                    }
                }

                Flow {
                    width: parent.width
                    spacing: Theme.gap2

                    Field {
                        id: other

                        width: Theme.sized(230)
                        visible: part.view.nobody
                        label: "Address and port to connect"
                        placeholderText: "Address and port"
                        onAccepted: part.handset.connect(text)
                    }

                    Button {
                        visible: part.view.nobody
                        text: "Connect"
                        enabled: other.text.trim() !== "" && part.view.busy === ""
                        onClicked: part.handset.connect(other.text)
                    }

                    Button {
                        look: "quiet"
                        symbol: "refresh-cw"
                        text: part.view.busy === "looking" ? "Looking…" : "Look again"
                        enabled: part.view.busy === ""
                        onClicked: part.handset.lookAround()
                    }
                }
            }
        }
    }

    Message {
        width: parent.width
        visible: part.view.said !== ""
        words: part.view.said
        trouble: !part.view.good
        symbol: part.view.good ? "check" : "circle-alert"
    }
}
