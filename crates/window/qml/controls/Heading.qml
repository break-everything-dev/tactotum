import QtQuick
import Tactotum

// The title of a page or of a part of it.
Text {
    color: Theme.ink
    font: Theme.heading
    wrapMode: Text.Wrap
    textFormat: Text.PlainText
    lineHeight: 1.02
    Accessible.role: Accessible.Heading
    Accessible.name: text
}
