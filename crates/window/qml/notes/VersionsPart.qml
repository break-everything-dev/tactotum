pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// Former versions of a notebook, and what each of them has changed.
Column {
    id: part

    required property Notebooks notebooks
    readonly property var view: notebooks.view

    spacing: Theme.gap4

    Choice {
        width: Math.min(parent.width, Theme.sized(400))
        visible: part.view.versions.length > 0
        label: "Version"
        chosen: String(part.view.version)
        options: part.view.versions.map((version, place) => ({
                    key: String(place),
                    words: version.when + ", " + version.by.toLowerCase()
                }))
        onAsked: key => part.notebooks.lookAt(Number(key))
    }

    Column {
        id: lines

        width: parent.width
        Accessible.role: Accessible.List
        Accessible.name: "What this version has changed"

        Repeater {
            model: part.view.changes

            Rectangle {
                id: line

                required property var modelData
                readonly property bool changed: modelData.how === "new" || modelData.how === "gone"

                width: lines.width
                height: words.height + Theme.gap1
                color: changed ? Theme.sheet : "transparent"
                Accessible.role: Accessible.ListItem
                Accessible.name: (modelData.how === "new" ? "New: " : modelData.how === "gone" ? "Gone: " : "") + modelData.text

                Icon {
                    visible: line.changed
                    x: Theme.gap2
                    y: Math.round((Theme.body.pixelSize * 1.35 - height) / 2) + 2
                    name: line.modelData.how === "new" ? "plus" : "minus"
                    size: Theme.sized(16)
                }

                Text {
                    id: words

                    x: Theme.sized(34)
                    y: 2
                    width: parent.width - x - Theme.gap2
                    text: line.modelData.html
                    textFormat: Text.StyledText
                    font: Theme.report
                    lineHeight: 1.12
                    wrapMode: Text.Wrap
                    color: line.modelData.how === "new" ? Theme.ink : Theme.soft
                    Accessible.ignored: true
                }
            }
        }
    }

    Words {
        width: parent.width
        visible: part.view.changes.length === 0
        text: part.view.versions.length === 0 ? "There is no earlier version yet. Whenever a run writes in the notebook, the former page is kept here." : "Nothing was changed then."
        color: Theme.soft
    }

    Button {
        visible: part.view.former
        symbol: "rotate-ccw"
        text: "Bring this version back"
        onClicked: part.notebooks.bringBack()
    }
}
