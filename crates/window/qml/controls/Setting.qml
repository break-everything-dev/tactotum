import QtQuick
import Tactotum

// One thing that can be set: what it is, what it means, and the control beside or below it.
Item {
    id: setting

    required property string title
    property string note: ""
    // The control stands below the words even if there is room beside them.
    property bool stacked: false
    default property alias control: holder.data

    readonly property bool below: stacked || width < Theme.sized(420) && holder.childrenRect.width > Theme.sized(90)

    width: parent?.width ?? 0
    implicitHeight: below ? words.height + Theme.gap2 + holder.height : Math.max(words.height, holder.height)

    Column {
        id: words

        y: setting.below ? 0 : Math.max(0, (setting.height - height) / 2)
        width: setting.below ? parent.width : parent.width - holder.childrenRect.width - Theme.gap4

        Words {
            width: parent.width
            text: setting.title
            font: Theme.strong
            Accessible.ignored: true
        }

        Words {
            width: parent.width
            visible: text !== ""
            text: setting.note
            color: Theme.soft
            Accessible.ignored: true
        }
    }

    Item {
        id: holder

        x: setting.below ? 0 : setting.width - childrenRect.width
        y: setting.below ? words.height + Theme.gap2 : Math.max(0, (setting.height - height) / 2)
        width: setting.below ? setting.width : childrenRect.width
        height: childrenRect.height
    }
}
