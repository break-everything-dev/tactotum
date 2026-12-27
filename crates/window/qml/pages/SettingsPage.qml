pragma ComponentBehavior: Bound
import QtQuick
import Tactotum

// What holds for all tasks.
Page {
    id: page

    signal firstStepsWanted

    readonly property var view: preferences.view

    title: "Settings"
    widest: 760

    Preferences {
        id: preferences
    }

    component Group: Part {
        id: group

        required property string name

        width: page.room

        Repeater {
            model: Rows {
                rows: page.view.items.filter(item => item.group === group.name)
            }

            SettingLine {
                preferences: preferences
            }
        }
    }

    Column {
        width: page.room
        visible: page.view.loaded
        spacing: Theme.sized(48)

        Part {
            width: parent.width
            title: "Models"

            ModelsPart {
                width: parent.width
                preferences: preferences
            }
        }

        Group {
            name: "notices"
            title: "Notices"
        }

        Group {
            name: "phone"
            title: "On the phone"
        }

        Group {
            name: "keeping"
            title: "Films and pictures"
            note: "They take " + page.view.films + "."
        }

        BoundsPart {
            width: parent.width
            preferences: preferences
        }

        Part {
            width: parent.width
            title: "This window"

            Setting {
                title: "Light or dark"
                stacked: true

                Segments {
                    width: parent?.width ?? 0
                    label: "Light or dark"
                    value: page.view.theme
                    options: [
                        {
                            key: "system",
                            words: "As the desktop"
                        },
                        {
                            key: "light",
                            words: "Light"
                        },
                        {
                            key: "dark",
                            words: "Dark"
                        }
                    ]
                    onAsked: key => preferences.setTheme(key)
                }
            }

            Setting {
                title: "Size of the letters"
                stacked: true

                Segments {
                    width: parent?.width ?? 0
                    label: "Size of the letters"
                    value: String(page.view.letters)
                    options: page.view.sizes.map(size => ({
                                key: String(size),
                                words: size + " %"
                            }))
                    onAsked: key => preferences.setLetters(Number(key))
                }
            }

            Setting {
                title: "Less movement"
                note: "Nothing glides or grows; everything is simply there."

                Switch {
                    label: "Less movement"
                    on: page.view.less_motion
                    onAsked: on => preferences.setLessMotion(on)
                }
            }

            Setting {
                title: "Start together with the desktop"
                note: "Then tasks are done on time after a restart, too. Only the icon next to the clock appears."

                Switch {
                    label: "Start together with the desktop"
                    on: page.view.autostart
                    onAsked: on => preferences.setAutostart(on)
                }
            }
        }

        AboutPart {
            width: parent.width
            preferences: preferences
            onFirstStepsWanted: page.firstStepsWanted()
        }
    }
}
