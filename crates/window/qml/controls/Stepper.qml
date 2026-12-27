import QtQuick
import Tactotum

// A small number that is counted up and down.
Row {
    id: stepper

    required property string label
    // The number as people read it.
    required property string words
    required property int number
    property int from: 1
    property int to: 99
    property int by: 1

    signal asked(int number)

    function ask(number: int) {
        const wanted = Math.max(from, Math.min(to, number));
        if (wanted !== stepper.number)
            asked(wanted);
    }

    spacing: Theme.gap1
    Accessible.role: Accessible.SpinBox
    Accessible.name: label
    Accessible.description: words

    IconButton {
        symbol: "minus"
        look: "outline"
        tip: "Less"
        Accessible.name: stepper.label + ": less"
        enabled: stepper.number > stepper.from
        onClicked: stepper.ask(stepper.number - stepper.by)
    }

    Words {
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(Theme.sized(96), implicitWidth + 2 * Theme.gap2)
        horizontalAlignment: Text.AlignHCenter
        text: stepper.words
        font: Theme.strong
        wrapMode: Text.NoWrap
    }

    IconButton {
        symbol: "plus"
        look: "outline"
        tip: "More"
        Accessible.name: stepper.label + ": more"
        enabled: stepper.number < stepper.to
        onClicked: stepper.ask(stepper.number + stepper.by)
    }
}
