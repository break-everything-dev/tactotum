import QtQuick
import Tactotum

// Our sign: a finger that comes out of a cuff and touches something, which together is a T. It taps once for
// every step that is being done.
Item {
    id: mark

    // How many steps there have been.
    property int steps: 0

    // It is drawn on the grid of assets/tactotum.svg.
    readonly property real unit: height / 50

    implicitHeight: Theme.sized(34)
    width: 44 * unit
    Accessible.ignored: true

    onStepsChanged: if (steps > 0 && !Theme.still)
        tap.restart()

    Rectangle {
        id: spot

        property real swell: 1

        anchors.horizontalCenter: parent.horizontalCenter
        y: 34 * mark.unit - height / 2
        width: 30 * mark.unit * swell
        height: width
        radius: width / 2
        color: Theme.tip
    }

    Rectangle {
        width: parent.width
        height: 13 * mark.unit
        color: Theme.trace
    }

    Rectangle {
        id: finger

        property real reach: 0

        x: 14 * mark.unit
        y: 16 * mark.unit
        width: 16 * mark.unit
        height: (26 + reach) * mark.unit
        bottomLeftRadius: width / 2
        bottomRightRadius: width / 2
        color: Theme.trace
    }

    SequentialAnimation {
        id: tap

        NumberAnimation {
            target: finger
            property: "reach"
            to: -7
            duration: Theme.quick
            easing.type: Easing.OutQuad
        }
        NumberAnimation {
            target: finger
            property: "reach"
            to: 0
            duration: Theme.quick
            easing.type: Easing.InQuad
        }
        NumberAnimation {
            target: spot
            property: "swell"
            from: 1.18
            to: 1
            duration: Theme.calm
            easing.type: Easing.OutQuad
        }
    }
}
