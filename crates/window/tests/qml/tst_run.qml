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
            see("How it ended");
            compare(lastAsked("step_picture").step, 0, "The end is what one wants to see first.");
            press("3. Opened the calendar");
            compare(lastAsked("step_picture").step, 3);
            keyClick(Qt.Key_Left);
            compare(lastAsked("step_picture").step, 2);
        }

        function test_a_film_is_played_and_its_steps_are_places_in_it() {
            begin("quiet");
            main.window.go("run", "0770", "");
            see("0:07 of 0:07");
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
            verify(chosen.row.number === 4 || chosen.row.key === "end", "The step that is being done is marked.");
        }

        function test_what_went_wrong_has_been_seen_once_it_was_looked_at() {
            begin("quiet");
            see("One thing did not go as planned");
            main.window.go("run", "0820", "");
            see("The notice is still there.");
            compare(lastAsked("seen").run, "0820");
            press("Today");
            verify(!words().includes("did not go as planned"));
        }

        function test_what_was_tried_once_can_be_tried_again_or_shown() {
            begin("morning");
            main.window.go("run", "0794", "");
            press("Try it again");
            compare(lastAsked("do").task.instructions, "Lamps off");
            main.window.go("run", "0794", "");
            press("Make it a task");
            compare(find("What should be done?").text, "Lamps off");
            press("Close");
            main.window.go("run", "0794", "");
            press("Show it how");
            see("Teach it something");
        }

        function test_a_question_is_answered_where_one_looks() {
            begin("question");
            main.window.go("run", "0900", "");
            see("May I tap “Send” in Chatter?");
            press("No");
            compare(lastAsked("answer").yes, false);
            see("You said no");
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
            press("Stop, Read the water meter");
            compare(lastAsked("stop").run, "0900");
            see("You pressed stop.");
        }
    }
}
