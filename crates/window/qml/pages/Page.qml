import QtQuick
import Tactotum

// A page that scrolls, with its title. `above` stands over the title, small.
Scroll {
    id: page

    property string title: ""
    property string above: ""
    default property alias parts: parts.data
    readonly property bool narrow: width < Theme.sized(720)
    readonly property real room: parts.width
    property real widest: 1000

    Accessible.role: Accessible.Pane
    Accessible.name: title

    Column {
        id: parts

        x: page.narrow ? Theme.gap5 : Theme.gap6
        width: Math.min(Theme.sized(page.widest), page.width - x - Theme.gap5)
        topPadding: Theme.gap5 + Theme.gap2
        bottomPadding: Theme.gap6
        spacing: Theme.gap4

        Column {
            width: parent.width
            visible: page.title !== ""

            Words {
                width: parent.width
                visible: text !== ""
                text: page.above
                color: Theme.soft
            }

            Heading {
                width: parent.width
                text: page.title
                font: Theme.page
            }
        }
    }
}
