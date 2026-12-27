pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Templates as T
import Tactotum

// One of a few, all of them in sight. The arrow keys go from one to the next.
Flow {
    id: segments

    // Each with `key` and `words`.
    required property var options
    property string value: ""
    required property string label

    signal asked(string key)

    // How wide all of them are beside each other, for those who have to make room.
    readonly property real natural: {
        let sum = (repeater.count - 1) * spacing;
        for (let at = 0; at < repeater.count; at++)
            sum += (repeater.itemAt(at) as Option)?.full ?? 0;
        return sum;
    }

    component Option: Pressable {
        // How wide it is with everything on one line.
        readonly property real full: implicitContentWidth + leftPadding + rightPadding
    }

    spacing: Theme.gap2
    Accessible.role: Accessible.Grouping
    Accessible.name: label

    function _go(from: int, by: int) {
        const next = repeater.itemAt((from + by + repeater.count) % repeater.count) as T.AbstractButton;
        next.forceActiveFocus(Qt.TabFocusReason);
        next.clicked();
    }

    Repeater {
        id: repeater

        model: Rows {
            rows: segments.options
        }

        Option {
            id: option

            required property int index
            required property var row
            readonly property bool chosen: row.key === segments.value

            implicitWidth: Math.min(full, Math.max(segments.width, Theme.sized(120)))
            implicitHeight: Math.max(Theme.sized(38), implicitContentHeight + 2 * Theme.gap2)
            leftPadding: Theme.sized(10)
            rightPadding: Theme.sized(16)
            text: row.words
            hoverEnabled: true
            activeFocusOnTab: chosen || (index === 0 && !segments.options.some(one => one.key === segments.value))
            onClicked: segments.asked(row.key)
            Keys.onRightPressed: segments._go(index, 1)
            Keys.onLeftPressed: segments._go(index, -1)
            Keys.onDownPressed: segments._go(index, 1)
            Keys.onUpPressed: segments._go(index, -1)
            Accessible.role: Accessible.RadioButton
            Accessible.name: text
            Accessible.checkable: true
            Accessible.checked: chosen

            contentItem: Row {
                spacing: Theme.gap2

                // A touch: full where one is, empty elsewhere.
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: Theme.sized(16)
                    height: width
                    radius: width / 2
                    color: option.chosen ? Theme.traceInk : "transparent"
                    border.width: option.chosen ? Math.round(width / 4) : Theme.line
                    border.color: option.chosen ? Theme.traceInk : Theme.edge
                }

                Words {
                    anchors.verticalCenter: parent.verticalCenter
                    text: option.text
                    color: option.chosen ? Theme.traceInk : Theme.ink
                    font: option.chosen ? Theme.strong : Theme.body
                    wrapMode: Text.NoWrap
                    Accessible.ignored: true
                }
            }
            background: Rectangle {
                radius: Math.min(height / 2, Theme.round)
                color: option.chosen ? Theme.trace : option.hovered ? Theme.hover : Theme.sheet
                border.width: option.chosen ? 0 : Theme.line
                border.color: Theme.edge
            }

            HoverHandler {
                cursorShape: Qt.PointingHandCursor
            }

            FocusRing {
                shown: option.visualFocus
            }
        }
    }
}
