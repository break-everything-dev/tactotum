import QtQuick
import QtQuick.Templates as T
import Tactotum

// A slip of paper that opens at a button and says how to go on. It opens where there is room for it: below, or above
// what stands at the lower edge. Escape and a press beside it put it away.
T.Popup {
    id: slip

    // Whether it stands above its button.
    property bool upward: false

    function place() {
        const window = T.Overlay.overlay;
        if (!window || !parent)
            return;
        const above = parent.mapToItem(window, 0, 0).y;
        const below = window.height - above - parent.height;
        upward = implicitHeight + Theme.gap1 + margins > below && above > below;
    }

    x: (parent?.width ?? 0) - width
    y: upward ? -height - Theme.gap1 : (parent?.height ?? 0) + Theme.gap1
    width: Math.min(implicitWidth, (T.Overlay.overlay?.width ?? implicitWidth) - 2 * margins)
    implicitWidth: Theme.sized(340)
    implicitHeight: implicitContentHeight + topPadding + bottomPadding
    margins: Theme.gap2
    padding: Theme.gap4
    focus: true
    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutside
    onAboutToShow: place()

    background: Rectangle {
        color: Theme.sheet
        radius: Theme.corner
        border.width: Theme.line
        border.color: Theme.edge
    }
}
