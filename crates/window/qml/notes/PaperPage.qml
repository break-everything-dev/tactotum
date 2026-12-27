pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// The page of a notebook, made readable. Nothing in it is a link, and nothing is loaded.
Column {
    id: paper

    // Blocks from model/markdown.rs.
    required property var blocks

    spacing: Theme.gap2

    Repeater {
        model: paper.blocks

        Item {
            id: block

            required property int index
            required property var modelData
            readonly property bool heading: modelData.kind === "heading"
            readonly property bool item: modelData.kind === "item"

            width: paper.width
            implicitHeight: words.y + words.height

            Rectangle {
                visible: block.item && block.modelData.mark === ""
                x: words.x - Theme.gap4
                y: words.y + Math.round(Theme.body.pixelSize * 0.5)
                width: Theme.sized(6)
                height: width
                radius: width / 2
                color: Theme.trace
            }

            Words {
                visible: block.item && block.modelData.mark !== ""
                x: words.x - width - Theme.gap1
                y: words.y
                text: block.modelData.mark
                font: Theme.strong
            }

            Text {
                id: words

                x: block.item ? Theme.gap5 + block.modelData.level * Theme.gap5 : 0
                y: block.heading && block.index > 0 ? Theme.gap3 : 0
                width: parent.width - x
                text: block.modelData.html
                textFormat: Text.StyledText
                font: block.heading ? (block.modelData.level === 1 ? Theme.heading : Theme.large) : Theme.report
                color: Theme.ink
                lineHeight: 1.12
                wrapMode: Text.Wrap
                Accessible.role: block.heading ? Accessible.Heading : Accessible.StaticText
                Accessible.name: text.replace(/<[^>]*>/g, "")
            }
        }
    }
}
