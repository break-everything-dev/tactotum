import QtQuick

Item {
    width: 100
    height: 100

    Stage {
        name: "Show"

        function test_showing_becomes_a_task_with_questions() {
            begin("quiet");
            main.window.go("show", "", "");
            press("Begin");
            see("What I have seen");
            see("Tapped the first song in the list");
            press("That was it");
            see("Is it always the first song");
            see("just as you have shown it");
            press("Save");
            const task = lastAsked("save_task");
            compare(task.id, "shown-1", "The way that was shown is kept with it.");
            verify(task.instructions.includes("morning piano"));
        }

        function test_what_was_shown_can_be_forgotten() {
            begin("quiet");
            main.window.go("show", "", "");
            press("Begin");
            press("Forget it");
            tryVerify(() => asked("cancel_showing").length === 1);
            see("do it once, on the phone itself");
        }

        function test_without_a_phone_there_is_a_way_to_one() {
            begin("fresh");
            main.window.go("show", "", "");
            press("Connect the phone");
            see("Connect your phone");
        }
    }
}
