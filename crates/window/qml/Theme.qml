pragma Singleton
import QtQuick
import Tactotum

// Every colour, letter, size and duration of the window. Nothing else in QML has numbers of its own for
// them. The colours come from model/colours.rs, where their contrast is tested.
//
// Two rules of shape: what can be touched is round, like a fingertip; what is only to be read has the corners
// of a sheet of paper. And one of letters: what Tactotum itself has written is in italics.
QtObject {
    id: theme

    readonly property Look look: Look {
        systemDark: Application.styleHints.colorScheme === Qt.Dark
    }
    readonly property var colours: look.view.colours

    readonly property bool dark: colours.dark
    readonly property color ground: colours.ground
    readonly property color sheet: colours.sheet
    readonly property color well: colours.well
    readonly property color rail: colours.rail
    readonly property color ink: colours.ink
    readonly property color soft: colours.soft
    readonly property color edge: colours.edge
    readonly property color hair: colours.hair
    readonly property color hover: colours.hover
    readonly property color trace: colours.trace
    readonly property color traceInk: colours.trace_ink
    readonly property color ahead: colours.ahead
    readonly property color tip: colours.tip
    readonly property color tipHover: colours.tip_hover
    readonly property color tipInk: colours.tip_ink
    readonly property color solid: colours.solid
    readonly property color solidHover: colours.solid_hover
    readonly property color solidInk: colours.solid_ink
    readonly property color focus: colours.focus
    readonly property color trouble: colours.trouble
    readonly property color troubleTint: colours.trouble_tint
    readonly property color glass: colours.glass
    readonly property color glassOff: colours.glass_off
    // Over everything that has to wait while something is asked.
    readonly property color shade: "#99160d08"

    // ---- letters ----
    readonly property FontLoader regularFile: FontLoader {
        source: "qrc:/tactotum/assets/fonts/ProzaLibre_400Regular.ttf"
    }
    readonly property FontLoader italicFile: FontLoader {
        source: "qrc:/tactotum/assets/fonts/ProzaLibre_400Regular_Italic.ttf"
    }
    readonly property FontLoader mediumFile: FontLoader {
        source: "qrc:/tactotum/assets/fonts/ProzaLibre_500Medium.ttf"
    }
    readonly property FontLoader strongFile: FontLoader {
        source: "qrc:/tactotum/assets/fonts/ProzaLibre_600SemiBold.ttf"
    }
    readonly property FontLoader symbolFile: FontLoader {
        source: "qrc:/tactotum/assets/fonts/TactotumSymbols.ttf"
    }

    // Letters, and whatever is as large as they are, follow the size that the owner has chosen.
    readonly property real letters: look.view.letters
    function sized(pixels: real): int {
        return Math.round(pixels * letters);
    }

    function written(pixels: real): font {
        return Qt.font({
            family: regularFile.font.family,
            pixelSize: sized(pixels)
        });
    }
    function said(pixels: real): font {
        return Qt.font({
            family: italicFile.font.family,
            pixelSize: sized(pixels),
            italic: true
        });
    }
    function titled(pixels: real): font {
        return Qt.font({
            family: mediumFile.font.family,
            pixelSize: sized(pixels),
            weight: Font.Medium,
            letterSpacing: -0.012 * pixels * letters
        });
    }
    function strongly(pixels: real): font {
        return Qt.font({
            family: strongFile.font.family,
            pixelSize: sized(pixels),
            weight: Font.DemiBold
        });
    }

    readonly property font small: written(14)
    readonly property font smallStrong: strongly(14)
    readonly property font body: written(16)
    readonly property font strong: strongly(16)
    // Under the mouse, where a press leads somewhere.
    readonly property font bodyLink: Qt.font({
        family: regularFile.font.family,
        pixelSize: sized(16),
        underline: true
    })
    // What Tactotum says itself: how something went, why it did what it did, what it remembers.
    readonly property font report: said(16)
    readonly property font reportLarge: said(19)
    readonly property font large: strongly(19)
    readonly property font heading: titled(22)
    readonly property font page: titled(33)

    // ---- sizes ----
    readonly property int gap1: 4
    readonly property int gap2: 8
    readonly property int gap3: 12
    readonly property int gap4: 16
    readonly property int gap5: 24
    readonly property int gap6: 40
    readonly property int control: sized(40)
    readonly property int icon: sized(18)
    // The corners of paper, and those of a touchable thing that is higher than one line.
    readonly property int corner: 4
    readonly property int round: sized(20)
    readonly property int line: 2
    // How wide a finger draws, and how large it touches.
    readonly property int stroke: sized(14)
    readonly property int touch: sized(28)

    // ---- motion ----
    readonly property bool still: look.view.less_motion
    readonly property int quick: still ? 0 : 110
    readonly property int calm: still ? 0 : 240
}
