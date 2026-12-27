pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// Which model to take: those that we have tried, what they need, and how to get them.
Column {
    id: part

    required property Preferences preferences
    readonly property var models: preferences.view.models

    spacing: Theme.gap4

    Words {
        width: parent.width
        visible: text !== ""
        text: part.models.fits
    }

    Repeater {
        model: Rows {
            rows: part.models.picks
        }

        Rectangle {
            id: pick

            required property var row

            width: part.width
            implicitHeight: inside.height + 2 * Theme.gap4
            radius: Theme.corner
            color: Theme.sheet

            Column {
                id: inside

                x: Theme.gap4
                y: Theme.gap4
                width: parent.width - 2 * x
                spacing: Theme.gap2

                Words {
                    width: parent.width
                    text: pick.row.model + (pick.row.fits ? ", for this computer" : "")
                    font: Theme.strong
                }

                Words {
                    width: parent.width
                    text: pick.row.words
                }

                Button {
                    visible: pick.row.here !== ""
                    enabled: !pick.row.chosen
                    symbol: "check"
                    text: pick.row.chosen ? "This one decides" : "Take this one"
                    Accessible.name: text + ", " + pick.row.model
                    onClicked: {
                        part.preferences.give("decide", pick.row.here);
                        part.preferences.tryModel(pick.row.here);
                    }
                }

                Command {
                    visible: pick.row.here === ""
                    width: Math.min(parent.width, implicitWidth)
                    words: pick.row.command
                }
            }
        }
    }

    Words {
        width: parent.width
        text: "These were small tasks on a made-up phone; on a real one, expect a little less. The command is for a terminal, once Ollama is there. In a name, “4b” or “8b” is the size: larger ones are cleverer and slower. “vl” means that it can see pictures. Claude, GPT and Gemini should do well too, but we have not tried them."
        color: Theme.soft
    }
}
