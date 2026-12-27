import QtQuick
import Tactotum

// A symbol by its name at lucide.dev. The symbols are letters of a font, so they are sharp at every size.
// They say nothing to a screen reader: that is up to whatever carries them.
//
// `scripts/build-window-assets.py` makes the font and writes this list.
Text {
    id: icon

    required property string name
    property real size: Theme.icon

    readonly property var places: ({
            "arrow-left": "\ue048",
            "arrow-up-down": "\ue37d",
            "ban": "\ue051",
            "battery-charging": "\ue054",
            "battery-medium": "\ue057",
            "bell": "\ue059",
            "bookmark": "\ue060",
            "calendar-plus": "\ue2bc",
            "check": "\ue06c",
            "chevron-down": "\ue06d",
            "chevron-right": "\ue06f",
            "circle": "\ue076",
            "circle-alert": "\ue077",
            "circle-question-mark": "\ue082",
            "clock": "\ue087",
            "cloud": "\ue088",
            "copy": "\ue09e",
            "cpu": "\ue0a9",
            "delete": "\ue0ae",
            "download": "\ue0b2",
            "external-link": "\ue0b9",
            "eye": "\ue0ba",
            "eye-off": "\ue0bb",
            "film": "\ue0d0",
            "folder-open": "\ue247",
            "hand": "\ue1d7",
            "history": "\ue1f5",
            "image": "\ue0f6",
            "info": "\ue0f9",
            "key-round": "\ue4a3",
            "keyboard": "\ue284",
            "lock": "\ue10b",
            "lock-open": "\ue10c",
            "minus": "\ue11c",
            "monitor": "\ue11d",
            "moon": "\ue11e",
            "notebook-pen": "\ue596",
            "pause": "\ue12e",
            "pencil": "\ue1f9",
            "phone-call": "\ue134",
            "play": "\ue13c",
            "plus": "\ue13d",
            "power": "\ue140",
            "refresh-cw": "\ue145",
            "rotate-ccw": "\ue148",
            "route": "\ue53e",
            "search": "\ue151",
            "send": "\ue152",
            "skip-forward": "\ue160",
            "smartphone": "\ue163",
            "square": "\ue167",
            "square-stack": "\ue4a2",
            "sun": "\ue178",
            "trash-2": "\ue18e",
            "triangle": "\ue192",
            "undo-2": "\ue2a1",
            "usb": "\ue356",
            "volume-1": "\ue1aa",
            "volume-2": "\ue1ab",
            "wifi": "\ue1ae",
            "x": "\ue1b2"
        })

    text: places[name] ?? ""
    font.family: Theme.symbolFile.font.family
    font.pixelSize: size
    color: Theme.ink
    width: size
    height: size
    horizontalAlignment: Text.AlignHCenter
    verticalAlignment: Text.AlignVCenter
    Accessible.ignored: true
}
