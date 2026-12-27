import QtQuick
import Tactotum

// A part of a page under a title of its own.
Column {
    id: part

    property string title: ""
    property string note: ""
    default property alias parts: inside.data

    spacing: Theme.gap3

    Column {
        width: parent.width
        spacing: Theme.gap1

        Heading {
            width: parent.width
            visible: text !== ""
            text: part.title
        }

        Words {
            width: parent.width
            visible: text !== ""
            text: part.note
            color: Theme.soft
        }
    }

    Column {
        id: inside

        width: parent.width
        spacing: Theme.gap4
    }
}
