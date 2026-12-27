import QtQuick
import Tactotum

// The keys that every phone has, under its picture.
Row {
    id: keys

    required property Handset handset

    spacing: Theme.gap1

    IconButton {
        symbol: "triangle"
        tip: "Back (Escape)"
        rotation: -90
        onClicked: keys.handset.press("back")
    }

    IconButton {
        symbol: "circle"
        tip: "To the home screen (Home)"
        onClicked: keys.handset.press("home")
    }

    IconButton {
        symbol: "square"
        tip: "The apps used last"
        onClicked: keys.handset.press("recents")
    }

    IconButton {
        symbol: "bell"
        tip: "Notices"
        onClicked: keys.handset.press("notifications")
    }

    IconButton {
        symbol: "volume-1"
        tip: "Softer"
        onClicked: keys.handset.press("softer")
    }

    IconButton {
        symbol: "volume-2"
        tip: "Louder"
        onClicked: keys.handset.press("louder")
    }
}
