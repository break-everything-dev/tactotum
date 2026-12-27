pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// The phone: how it is, touching it from here, unlocking it, and connecting one.
Page {
    id: page

    property bool connecting: false
    readonly property var view: handset.view
    readonly property bool there: view.phone !== ""

    title: there && !connecting ? view.name : "Connect your phone"
    above: there && !connecting ? view.how : ""
    widest: 1080

    Handset {
        id: handset
    }

    Segments {
        width: page.room
        visible: page.view.phones.length > 1 && !page.connecting
        label: "Which phone"
        value: page.view.phone
        options: page.view.phones
        onAsked: key => handset.choose(key)
    }

    Message {
        width: page.room
        visible: page.there && page.view.trouble !== "" && !page.connecting
        trouble: true
        words: page.view.trouble
    }

    Words {
        width: Math.min(page.room, Theme.sized(720))
        visible: page.view.loaded && !page.there
        text: "Nothing is installed on the phone and no account is needed. Tactotum uses what Android offers to developers: a connection that you switch on, allow, and can end at any time."
    }

    Grid {
        id: halves

        readonly property bool wide: page.room > Theme.sized(620)

        width: page.room
        visible: page.there && !page.connecting
        topPadding: Theme.gap2
        columns: wide ? 2 : 1
        columnSpacing: Theme.sized(52)
        rowSpacing: Theme.gap5

        Column {
            id: left

            visible: page.view.ready
            spacing: Theme.gap2

            TouchGlass {
                id: glass

                handset: handset
                phone: page.view.phone
            }

            PhoneKeys {
                anchors.horizontalCenter: glass.horizontalCenter
                handset: handset
            }
        }

        Column {
            width: halves.wide && left.visible ? page.room - left.width - halves.columnSpacing : page.room
            spacing: Theme.gap6

            Column {
                width: parent.width
                visible: page.view.ready
                spacing: Theme.gap2

                Words {
                    width: parent.width
                    text: page.view.state
                    font: Theme.written(18)
                }

                Words {
                    width: parent.width
                    text: "Click on the picture to touch the phone, hold and drag as with a finger. What you type goes there too. Money is out of bounds here as well."
                    color: Theme.soft
                }

                Repeater {
                    model: page.view.limits

                    Message {
                        required property string modelData

                        width: parent?.width ?? 0
                        words: modelData
                    }
                }

                Flow {
                    width: parent.width
                    topPadding: Theme.gap2
                    spacing: Theme.gap2

                    Button {
                        symbol: "sun"
                        text: page.view.busy === "waking" ? "Waking it…" : "Wake and unlock"
                        enabled: page.view.busy === ""
                        onClicked: handset.wake(true)
                    }

                    Button {
                        symbol: "lock"
                        text: page.view.busy === "locking" ? "Locking it…" : "Lock"
                        enabled: page.view.busy === ""
                        onClicked: handset.wake(false)
                    }
                }
            }

            LockPart {
                width: parent.width
                handset: handset
            }

            Message {
                width: parent.width
                visible: page.view.said !== ""
                words: page.view.said
                trouble: !page.view.good
                symbol: page.view.good ? "check" : "circle-alert"
            }

            Part {
                width: parent.width
                title: "The connection"

                Flow {
                    width: parent.width
                    spacing: Theme.gap2

                    Button {
                        symbol: "plus"
                        text: "Connect another phone"
                        onClicked: page.connecting = true
                    }

                    Button {
                        visible: page.view.wifi
                        look: "quiet"
                        text: "Disconnect"
                        onClicked: handset.disconnect()
                    }
                }
            }
        }
    }

    ConnectPart {
        width: Math.min(page.room, Theme.sized(720))
        visible: page.view.loaded && (!page.there || page.connecting)
        handset: handset
    }

    Button {
        visible: page.connecting && page.there
        symbol: "arrow-left"
        text: "Back to " + page.view.name
        onClicked: page.connecting = false
    }
}
