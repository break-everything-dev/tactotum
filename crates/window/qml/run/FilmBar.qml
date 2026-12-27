import QtQuick
import Tactotum

// The time line of a run, and what is needed to play its film.
Item {
    id: bar

    required property var steps
    required property Glass glass
    property int chosen: -1
    // Without a film there are only the pictures of the steps.
    readonly property bool film: glass.length > 0
    property int speed: 1
    readonly property real stepShare: steps[chosen]?.share ?? 0

    signal stepAsked(int index)

    function clock(millis: real): string {
        const seconds = Math.floor(millis / 1000);
        return Math.floor(seconds / 60) + ":" + String(seconds % 60).padStart(2, "0");
    }

    function toggle() {
        glass.play(glass.playing ? 0 : speed);
    }

    implicitHeight: Math.max(line.implicitHeight, play.implicitHeight)

    Button {
        id: play

        visible: bar.film
        width: visible ? implicitWidth : 0
        anchors.verticalCenter: parent.verticalCenter
        look: "solid"
        symbol: bar.glass.playing ? "pause" : "play"
        horizontalPadding: 0
        tip: bar.glass.playing ? "Halt (space)" : "Play (space)"
        Accessible.name: bar.glass.playing ? "Halt" : "Play"
        onClicked: bar.toggle()
    }

    TimeLine {
        id: line

        x: play.width + (bar.film ? Theme.gap3 : 0)
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - x - (bar.film ? times.width + Theme.gap3 : 0)
        steps: bar.steps
        chosen: bar.chosen
        free: bar.film
        length: bar.film ? bar.glass.length : 0
        share: bar.film ? bar.glass.position / bar.glass.length : bar.stepShare
        onStepAsked: index => bar.stepAsked(index)
        onAsked: share => bar.glass.seek(share * bar.glass.length)
    }

    Row {
        id: times

        visible: bar.film
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: Theme.gap2

        Words {
            anchors.verticalCenter: parent.verticalCenter
            text: bar.clock(bar.glass.position) + " of " + bar.clock(bar.glass.length)
            color: Theme.soft
            wrapMode: Text.NoWrap
        }

        Button {
            look: "quiet"
            text: bar.speed + "×"
            tip: "How fast it is played"
            Accessible.name: "Speed: " + bar.speed + " times"
            onClicked: {
                bar.speed = bar.speed >= 8 ? 1 : bar.speed * 2;
                if (bar.glass.playing)
                    bar.glass.play(bar.speed);
            }
        }
    }
}
