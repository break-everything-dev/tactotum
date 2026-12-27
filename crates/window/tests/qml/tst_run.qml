import QtQuick
import Tactotum

Item {
    width: 100
    height: 100

    Stage {
        name: "Run"

        function test_every_step_can_be_looked_at() {
            begin("quiet");
            press("Weather and calendar. 14 seconds. Dry until four, then rain. Two appointments, the first at 9:15.");
            see("Read the forecast until tonight");
            see("The rain begins at four");
            compare(lastAsked("step_picture").step, 1);
            press("3. Opened the calendar");
            compare(lastAsked("step_picture").step, 3);
            keyClick(Qt.Key_Right);
            compare(lastAsked("step_picture").step, 4);
        }

        function test_a_film_is_played_and_its_steps_are_places_in_it() {
            begin("quiet");
            main.window.go("run", "0770", "");
            see("0:00 of 0:07");
            verify(asked("step_picture").length === 0, "The film shows everything.");
            const glass = all(main.window.contentItem).find(item => item instanceof PhoneGlass).glass;
            press("3. Switched on “Ceiling lamp”");
            tryCompare(glass, "position", 2600);
            press("Speed: 1 times");
            press("Speed: 2 times");
            press("Speed: 4 times");
            press("Play");
            tryVerify(() => glass.playing);
            tryCompare(glass, "position", 7000, 3000);
            verify(!glass.playing, "At the end it stands still.");
            const chosen = all(main.window.contentItem).find(item => item instanceof StepCard && item.chosen);
            compare(chosen.row.number, 4, "The step that is being done is marked.");
        }

        function test_what_went_wrong_begins_at_the_end() {
            begin("quiet");
            main.window.go("run", "0820", "");
            see("The notice is still there.");
            tryVerify(() => asked("step_picture").length > 0);
            compare(lastAsked("step_picture").step, 4);
        }

        function test_keeping_and_deleting() {
            begin("quiet");
            main.window.go("run", "0810", "");
            see("Will be thrown away");
            press("Keep it");
            see("Kept until you delete it.");
            press("Delete…");
            press("Delete it");
            compare(lastAsked("delete_run").run, "0810");
            see("One thing done today, one did not work.");
        }

        function test_a_run_that_is_gone_says_so() {
            begin("quiet");
            main.window.go("run", "0001", "");
            see("This run has been thrown away.");
        }

        function test_what_goes_on_can_be_followed_and_stopped() {
            begin("busy");
            main.window.go("run", "0900", "");
            see("Looking at the screen");
            press("Stop");
            compare(lastAsked("stop").run, "0900");
            see("You pressed stop.");
        }
    }
}
