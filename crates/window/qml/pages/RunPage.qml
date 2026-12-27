pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import Tactotum

// A run: the phone as it was at every step, why each of them was done, and what came of it.
Page {
    id: page

    property string run: ""

    signal closed
    signal taskWanted(string task)

    // The step that is looked at. While the run goes on, one looks at the phone itself.
    property int chosen: -1
    readonly property var steps: log.view.steps ?? []
    readonly property var step: steps[chosen] ?? null

    widest: 1080
    lead: Theme.gap3
    Accessible.name: log.view.title

    function look(index: int) {
        chosen = Math.max(0, Math.min(steps.length - 1, index));
        const wanted = steps[chosen];
        if (wanted && wanted.picture && !log.view.live)
            phone.glass.showStep(run, wanted.number);
    }

    Component.onCompleted: {
        log.open(run);
        back.forceActiveFocus();
    }

    RunLog {
        id: log

        // The first look, as soon as there is something to look at.
        property bool looked: false

        onDeleted: page.closed()
        onViewChanged: Qt.callLater(look)

        function look() {
            if (looked || !view.loaded || view.live || page.steps.length === 0)
                return;
            looked = true;
            // Of what went wrong, the end is what one wants to see.
            page.look(view.bad ? page.steps.length - 1 : 0);
        }
    }

    Button {
        id: back

        x: -Theme.gap3
        look: "quiet"
        symbol: "arrow-left"
        text: "Today"
        onClicked: page.closed()
    }

    Column {
        width: page.room
        visible: log.view.loaded && log.view.trouble === ""

        Words {
            width: parent.width
            text: log.view.when
            color: Theme.soft
        }

        Heading {
            width: parent.width
            text: log.view.title
            font: Theme.page
        }

        Row {
            width: parent.width
            topPadding: Theme.gap2
            spacing: Theme.gap3

            Touch {
                id: sign

                how: log.view.touched
            }

            Column {
                width: parent.width - sign.width - parent.spacing

                Words {
                    width: parent.width
                    visible: log.view.bad || log.view.live || log.view.touched === "out"
                    text: log.view.live ? log.view.busy : log.view.how
                    font: Theme.large
                    color: log.view.bad ? Theme.trouble : Theme.ink
                }

                Said {
                    width: parent.width
                    visible: text !== ""
                    text: log.view.report
                    font: Theme.reportLarge
                }
            }
        }
    }

    Item {
        id: halves

        readonly property bool wide: page.room > Theme.sized(560)

        width: page.room
        visible: log.view.loaded && log.view.trouble === ""
        implicitHeight: wide ? Math.max(phone.height, list.height) : phone.height + Theme.gap5 + list.height

        PhoneGlass {
            id: phone

            width: Theme.sized(shape < 1 ? 380 : 236)
            visible: page.steps.length > 0 || log.view.live
            phone: log.view.live && page.Window.window?.visible ? log.view.phone : ""

            TouchedSpot {
                spot: log.view.live ? null : page.step?.spot ?? null
            }

            Words {
                anchors.centerIn: parent
                width: parent.width - 2 * Theme.gap4
                horizontalAlignment: Text.AlignHCenter
                visible: !phone.glass.seen
                color: "#ffffff"
                text: phone.glass.trouble !== "" ? phone.glass.trouble : page.step && !page.step.picture ? "There is no picture of this step." : ""
            }
        }

        Column {
            id: list

            x: halves.wide && phone.visible ? phone.width + Theme.sized(44) : 0
            y: halves.wide || !phone.visible ? 0 : phone.height + Theme.gap5
            width: parent.width - x
            Accessible.role: Accessible.List
            Accessible.name: "Steps"

            Repeater {
                model: Rows {
                    rows: page.steps
                }

                StepCard {
                    required property int index

                    width: list.width
                    chosen: index === page.chosen
                    enabled: !log.view.live
                    onClicked: page.look(index)
                }
            }

            Words {
                width: parent.width
                visible: page.steps.length === 0 && !log.view.live
                text: "Nothing was done on the phone."
                color: Theme.soft
            }
        }
    }

    TimeLine {
        width: page.room
        visible: page.steps.length > 1 && !log.view.live
        steps: page.steps
        chosen: page.chosen
        share: page.step?.share ?? 0
        onStepAsked: index => page.look(index)
    }

    Words {
        width: page.room
        visible: text !== ""
        text: log.view.effort
        color: Theme.soft
    }

    Flow {
        width: page.room
        visible: log.view.loaded && log.view.trouble === ""
        spacing: Theme.gap2

        Button {
            visible: log.view.live
            look: "solid"
            symbol: "square"
            text: "Stop"
            onClicked: log.stop()
        }

        Button {
            visible: !log.view.live && log.view.task !== ""
            symbol: "play"
            text: "Do it again"
            onClicked: {
                log.again();
                page.closed();
            }
        }

        Button {
            visible: log.view.task !== ""
            symbol: "pencil"
            text: "Change the task"
            onClicked: page.taskWanted(log.view.task)
        }

        Button {
            visible: !log.view.live
            symbol: "bookmark"
            text: log.view.kept ? "Do not keep it" : "Keep it"
            onClicked: log.keep(!log.view.kept)
        }

        Button {
            visible: !log.view.live
            look: "quiet"
            symbol: "trash-2"
            text: "Delete…"
            onClicked: removal.open()
        }
    }

    Words {
        width: page.room
        visible: text !== "" && !log.view.live
        text: log.view.until
        color: Theme.soft
    }

    Nothing {
        width: page.room
        visible: log.view.trouble !== ""
        title: "There is nothing left to see"
        words: log.view.trouble
        button: "Back to today"
        onPressed: page.closed()
    }

    Dialog {
        id: removal

        title: "Delete this run?"
        yes: "Delete it"
        no: "Keep it"
        grave: true
        onAccepted: log.remove()

        contentItem: Words {
            text: "Its film, its pictures and its steps are gone at once. What the task remembers stays."
        }
    }

    Keys.onLeftPressed: look(chosen - 1)
    Keys.onRightPressed: look(chosen + 1)
}
