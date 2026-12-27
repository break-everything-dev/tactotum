pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// The short way to the first success: a phone, a model, and something harmless to do. It can be left at any point
// and taken up again.
Page {
    id: page

    signal finished
    signal stopWanted(string run)

    // How far one has come is worked out from what is there, not from what was pressed.
    readonly property bool phoneThere: handset.view.ready
    readonly property bool modelThere: preferences.view.models.decide !== ""
    // Somebody is content with the model, or wants another one.
    property bool contentWithModel: false
    // Somebody has said whether Tactotum should start by itself.
    property bool askedAboutStart: preferences.view.starts
    readonly property int step: !phoneThere ? 1 : !modelThere || !contentWithModel ? 2 : !askedAboutStart ? 3 : 4
    readonly property var latest: day.view.rows.filter(row => row.kind === "live" || row.kind === "ran").slice(-1)[0] ?? null
    property bool tried: false

    widest: 760
    centred: true

    Handset {
        id: handset
    }

    Preferences {
        id: preferences
    }

    Day {
        id: day
    }

    Row {
        spacing: Theme.gap5
        topPadding: Theme.gap3

        Mark {
            height: Theme.sized(76)
            steps: page.tried ? page.latest?.steps.length ?? 0 : 0
        }

        Column {
            width: page.room - x
            anchors.verticalCenter: parent.verticalCenter

            Heading {
                width: parent.width
                text: "Good day. I am Tactotum."
                font: Theme.page
            }

            Words {
                width: parent.width
                text: "I do things on your phone while you are away. Tell me what and when, in your own words."
                font: Theme.written(18)
            }
        }
    }

    component Stage: Column {
        id: stage

        required property int number
        required property string title
        property string result: ""
        property bool done: false
        property string again: ""
        readonly property bool open: page.step === number
        default property alias parts: inside.data

        signal reopened

        width: page.room
        topPadding: Theme.gap3
        spacing: Theme.gap3

        Row {
            width: parent.width
            spacing: Theme.gap3

            Touch {
                id: sign

                how: stage.done ? "done" : stage.open ? "now" : "ahead"
            }

            Column {
                width: parent.width - sign.width - parent.spacing

                Heading {
                    width: parent.width
                    text: stage.title
                    color: stage.done || stage.open ? Theme.ink : Theme.soft
                }

                Words {
                    width: parent.width
                    visible: text !== ""
                    text: stage.result
                    color: Theme.soft
                }

                Button {
                    x: -Theme.gap3
                    visible: stage.done && stage.again !== ""
                    look: "quiet"
                    text: stage.again
                    onClicked: stage.reopened()
                }
            }
        }

        Column {
            id: inside

            x: sign.width + Theme.gap3
            width: parent.width - x
            visible: stage.open
            spacing: Theme.gap4
        }
    }

    Stage {
        number: 1
        title: "Your phone"
        done: page.phoneThere
        result: page.phoneThere ? handset.view.name + ", " + handset.view.how.charAt(0).toLowerCase() + handset.view.how.slice(1) : ""

        Message {
            width: parent.width
            visible: handset.view.trouble !== ""
            trouble: true
            words: handset.view.trouble
        }

        ConnectPart {
            width: parent.width
            handset: handset
        }
    }

    Stage {
        number: 2
        title: "A model that decides"
        again: "Choose another one"
        onReopened: page.contentWithModel = false
        done: page.modelThere && page.contentWithModel
        result: done ? page.modelName : page.step < 2 ? "" : "Something has to understand what is on the screen. A model on this computer keeps everything here."

        ModelsPart {
            width: parent.width
            preferences: preferences
            brief: true
        }

        Button {
            visible: page.modelThere
            look: "solid"
            text: "Go on with this one"
            onClicked: page.contentWithModel = true
        }
    }

    readonly property string modelName: preferences.view.models.options.find(one => one.key === preferences.view.models.decide)?.words ?? ""

    Stage {
        number: 3
        title: "After a restart"
        done: page.askedAboutStart
        again: "Change that"
        onReopened: page.askedAboutStart = false
        result: page.step < 3 ? "" : !page.askedAboutStart ? "Tasks are only done while Tactotum runs. Shall it start by itself whenever you log in? Only a small icon next to the clock appears." : preferences.view.starts ? "Tactotum starts by itself when you log in." : "Nothing is done after a restart until you open Tactotum."

        Flow {
            width: parent.width
            spacing: Theme.gap2

            Button {
                look: "solid"
                text: "Yes, start by itself"
                onClicked: {
                    preferences.setAutostart(true);
                    page.askedAboutStart = true;
                }
            }

            Button {
                text: "No, I open it myself"
                onClicked: {
                    preferences.setAutostart(false);
                    page.askedAboutStart = true;
                }
            }
        }
    }

    Stage {
        id: first

        number: 4
        title: "Something harmless to begin with"
        done: page.tried && page.latest?.kind === "ran" && !page.latest.trouble

        Words {
            width: parent.width
            visible: !page.tried
            text: "Unlock the phone and lay it down where you can see it. If you touch it, I stop."
        }

        Flow {
            width: parent.width
            visible: !page.tried
            spacing: Theme.gap2

            Repeater {
                model: ["Open the clock and tell me when the next alarm rings", "Look in the settings how full the battery is", "Open the calculator and work out 6 times 7"]

                Button {
                    required property string modelData

                    text: modelData
                    onClicked: {
                        day.once(modelData);
                        page.tried = true;
                    }
                }
            }
        }

        Column {
            id: progress

            width: parent.width
            visible: page.tried && page.latest !== null
            spacing: Theme.gap2

            Words {
                width: parent.width
                text: page.latest?.title ?? ""
                font: Theme.strong
            }

            Button {
                visible: page.latest?.kind === "live"
                look: "solid"
                symbol: "square"
                text: "Stop"
                onClicked: page.stopWanted(page.latest.run)
            }

            Repeater {
                model: Rows {
                    rows: page.tried && page.latest?.kind === "live" ? page.latest.steps : []
                }

                StepLine {
                    required property var row

                    width: progress.width
                    step: row
                }
            }

            Said {
                width: parent.width
                visible: page.latest?.kind === "ran"
                text: page.latest?.report ?? ""
                font: Theme.reportLarge
            }

            Button {
                visible: page.latest?.kind === "ran"
                text: page.latest?.trouble ? "Try something else" : "Another one"
                onClicked: page.tried = false
            }
        }
    }

    Item {
        width: page.room
        implicitHeight: Theme.control + Theme.gap4

        Button {
            x: first.done ? 0 : -Theme.gap3
            y: Theme.gap4
            look: first.done ? "solid" : "quiet"
            text: first.done ? "That is all. Go to today" : "Leave this for later"
            onClicked: page.finished()
        }
    }
}
