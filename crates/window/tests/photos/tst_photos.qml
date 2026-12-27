pragma ComponentBehavior: Bound
import QtQuick
import Tactotum
import "../qml"

// Not a test: takes the pictures for `examples/photograph.rs`.
Item {
    width: 100
    height: 100

    Stage {
        id: photographer

        name: "Photos"

        function take(name: string, item: Item) {
            wait(300);
            waitForRendering(item, 100);
            const file = service.pictures() + "/" + name + ".png";
            grabImage(item).save(file);
        }

        function wanted(name: string): bool {
            return name.includes(service.picturesOf());
        }

        // Every scene in every light, size and letter that is worth a look.
        function looks(scenes: var): var {
            const rows = [];
            for (const scene of scenes) {
                for (const dark of [false, true]) {
                    for (const size of [[960, 640, 100], [960, 640, 150], [1440, 900, 100], [1440, 900, 150]]) {
                        const tag = scene + "-" + size[0] + (size[2] === 100 ? "" : "-large") + (dark ? "-dark" : "-light");
                        rows.push({
                            tag: tag,
                            scene: scene,
                            dark: dark,
                            width: size[0],
                            height: size[1],
                            letters: size[2]
                        });
                    }
                }
            }
            return rows;
        }

        function dress(look: var) {
            service.dress(look.dark, look.letters);
            tryVerify(() => Theme.dark === look.dark && Math.abs(Theme.letters - look.letters / 100) < 0.01);
            main.window.width = look.width;
            main.window.height = look.height;
            settle();
        }

        // Takes a page from the top, and what lies below.
        function takeAll(name: string) {
            take(name, main.window.contentItem);
            const page = all(main.window.contentItem).find(item => item instanceof Scroll && item.contentHeight > item.height + 10);
            if (!page)
                return;
            page.contentY = Math.min(page.height * 0.85, page.contentHeight - page.height);
            take(name + "-further", main.window.contentItem);
            page.contentY = 0;
        }

        function test_today_data() {
            return looks(["busy", "quiet", "question", "many", "fresh", "trouble", "morning"]).filter(look => wanted("today-" + look.tag));
        }

        function test_today(look) {
            begin(look.scene);
            dress(look);
            takeAll("today-" + look.tag);
            if (look.scene === "quiet") {
                press("Skip, Fetch the parcel notice");
                take("today-" + look.tag + "-skip", main.window.contentItem);
                keyClick(Qt.Key_Escape);
                press("Skip, Language lesson");
                take("today-" + look.tag + "-skip-last", main.window.contentItem);
            }
        }

        function test_tasks_data() {
            return looks(["quiet", "many", "fresh"]).filter(look => wanted("tasks-" + look.tag));
        }

        function test_tasks(look) {
            begin(look.scene);
            dress(look);
            main.window.go("tasks", "", "");
            takeAll("tasks-" + look.tag);
        }

        function test_editor_data() {
            return looks(["old", "new", "doubt"]).filter(look => wanted("editor-" + look.tag));
        }

        function test_editor(look) {
            begin("quiet");
            dress(look);
            main.window.go("task", look.scene === "old" ? "language-lesson" : "", look.scene === "doubt" ? "Water the plants on the balcony" : "");
            settle();
            if (look.scene === "doubt") {
                const when = find("When?");
                when.text = "when the cat sneezes";
                when.textEdited();
            }
            takeAll("editor-" + look.tag);
            if (look.scene === "old") {
                press("Everything else");
                const page = all(main.window.contentItem).find(item => item instanceof Scroll);
                page.contentY = page.contentHeight - page.height;
                take("editor-" + look.tag + "-end", main.window.contentItem);
            }
        }

        function test_run_data() {
            return looks(["done", "failed", "live", "film", "asks"]).filter(look => wanted("run-" + look.tag));
        }

        function test_run(look) {
            begin(look.scene === "live" ? "busy" : look.scene === "asks" ? "question" : "quiet");
            dress(look);
            main.window.go("run", {
                "asks": "0900",
                "done": "0810",
                "failed": "0820",
                "film": "0770",
                "live": "0900"
            }[look.scene], "");
            if (look.scene === "done") {
                see("Read the forecast");
                click(all(main.window.contentItem).find(item => item instanceof StepCard && item.row.number === 2));
            }
            if (look.scene === "film") {
                see("0:07 of 0:07");
                click(all(main.window.contentItem).find(item => item instanceof StepCard && item.row.number === 3));
                see("0:02 of 0:07");
            }
            takeAll("run-" + look.tag);
        }

        // Every other page: where to go, and what to do before the picture is taken.
        readonly property var others: ({
                "phone": ["quiet", "phone", () => tryVerify(() => all(main.window.contentItem).some(item => item instanceof PhoneGlass && item.glass.seen))],
                "phone-asleep": ["asleep", "phone", () => see("It is asleep.")],
                "phone-code": ["quiet", "phone", () => {
                        press("Remove the code");
                        press("Pattern");
                        all(main.window.contentItem).find(item => item instanceof PatternPad).pattern = "14789";
                    }],
                "connect": ["fresh", "phone", () => {}],
                "connect-wifi": ["fresh", "phone", () => press("By Wi-Fi")],
                "show": ["quiet", "show", () => {}],
                "show-watching": ["quiet", "show", () => {
                        press("Begin");
                        see("Tapped the first song");
                    }],
                "show-draft": ["quiet", "show", () => {
                        press("Begin");
                        press("That was it");
                        see("Is it always the first song");
                    }],
                "notebooks": ["quiet", "notebooks", () => press("learning")],
                "notebooks-versions": ["quiet", "notebooks", () => {
                        press("learning");
                        press("Earlier versions");
                    }],
                "notebooks-journal": ["quiet", "notebooks", () => press("What happened")],
                "notebooks-none": ["fresh", "notebooks", () => {}],
                "wish": ["quiet", "today", () => {
                        find("What should be done now?").text = "Turn off the lamps every weekday at 22:30";
                        see("takes that as its time");
                    }],
                "pause": ["quiet", "today", () => press("Pause everything")],
                "paused": ["quiet", "today", () => {
                        press("Pause everything");
                        press("Until Sunday, 3 January");
                        see("Paused until Sunday");
                    }],
                "unsaved": ["quiet", "today", () => {
                        main.window.go("task", "evening-lights", "");
                        const title = find("Title");
                        title.text = "Lights";
                        title.textEdited();
                        main.window.go("today", "", "");
                    }],
                "timed": ["quiet", "today", () => {
                        main.window.go("task", "", "Turn off the lamps every weekday at 22:30");
                        see("out of your sentence");
                    }],
                "tip": ["quiet", "today", () => {
                        const pause = find("Pause everything");
                        mouseMove(pause, pause.width / 2, pause.height / 2);
                        wait(800);
                    }],
                "bounds": ["quiet", "settings", () => press("It has nothing to do with money, Coin Collector")],
                "picks": ["quiet", "settings", () => press("Which one should I take?")],
                "settings": ["quiet", "settings", () => see("First Harbour Bank")],
                "settings-models": ["quiet", "settings", () => {
                        press("Use one on the internet, or on another computer");
                        press("Add a service");
                        press("A model for every job");
                    }]
            })

        function test_others_data() {
            return looks(Object.keys(others)).filter(look => wanted(look.tag));
        }

        function test_others(look) {
            const [scene, page, prepare] = others[look.scene];
            begin(scene);
            dress(look);
            main.window.go(page, "", "");
            settle();
            prepare();
            settle();
            takeAll(look.tag);
        }

        function test_welcome_data() {
            return looks(["welcome", "welcome-model", "welcome-start", "welcome-task"]).filter(look => wanted(look.tag));
        }

        function test_welcome(look) {
            begin(look.scene === "welcome" ? "fresh" : "quiet", true);
            if (look.scene === "welcome-model")
                service.forgetModels();
            dress(look);
            if (look.scene === "welcome-start" || look.scene === "welcome-task")
                press("Go on with this one");
            if (look.scene === "welcome-task")
                press("No, I open it myself");
            takeAll(look.tag);
        }

        // The pictures of the README, in both lights. Large, so that they are sharp on every screen.
        function test_readme_data() {
            const rows = [];
            for (const page of ["today", "run", "task"])
                for (const dark of [false, true])
                    rows.push({
                        tag: page + (dark ? "-dark" : "-light"),
                        page: page,
                        dark: dark,
                        width: 1680,
                        height: 1080,
                        letters: 150
                    });
            return rows.filter(look => service.picturesOf().startsWith("readme-") && wanted("readme-" + look.tag));
        }

        function test_readme(look) {
            begin(look.page === "today" ? "busy" : "quiet");
            dress(look);
            if (look.page === "run") {
                main.window.go("run", "0770", "");
                see("0:07 of 0:07");
                click(all(main.window.contentItem).find(item => item instanceof StepCard && item.row.number === 3));
                see("0:02 of 0:07");
            }
            if (look.page === "task")
                main.window.go("task", "language-lesson", "");
            take(look.tag, main.window.contentItem);
        }

        function test_farewell_data() {
            return looks(["farewell"]).filter(look => wanted(look.tag));
        }

        function test_farewell(look) {
            begin("quiet", true);
            main.shell.settleIn(true);
            dress(look);
            main.window.close();
            wait(200);
            take(look.tag, main.window.contentItem);
        }
    }
}
