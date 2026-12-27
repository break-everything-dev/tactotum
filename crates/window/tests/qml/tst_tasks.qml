import QtQuick

Item {
    width: 100
    height: 100

    Stage {
        name: "Tasks"

        function write(name: string, words: string) {
            const field = find(name);
            click(field);
            field.selectAll();
            for (const letter of words)
                keyClick(letter);
        }

        function test_the_directory_finds_and_sorts() {
            begin("many");
            main.window.go("tasks", "", "");
            see("60 tasks, 8 switched off");
            write("Search the tasks", "lamp attic");
            see("1 of 60 tasks contain");
            see("Check the lamp in the attic");
            verify(!words().includes("Evening lights"));
        }

        function test_switching_off_is_seen_and_asked_for() {
            begin("quiet");
            main.window.go("tasks", "", "");
            press("Evening lights: on its own time");
            compare(lastAsked("save_task").enabled, false);
            see("8 tasks, 2 switched off");
        }

        function test_writing_a_task() {
            begin("quiet");
            main.window.go("tasks", "", "");
            press("New task");
            verify(!find("Save").enabled, "Nothing to do is no task.");
            write("What should be done?", "Air the cellar");
            write("When?", "weekdays at 7");
            see("Every weekday at 07:00");
            press("Send and publish");
            press("Its own notebook");
            press("Save");
            const task = lastAsked("save_task");
            compare(task.title, "Air the cellar");
            compare(task.when, "weekdays at 7");
            compare(task.allowed.send, true);
            compare(task.memory, "own");
            see("9 tasks");
        }

        function test_what_is_not_understood_cannot_be_saved() {
            begin("quiet");
            main.window.go("task", "", "Air the cellar");
            write("When?", "when it smells");
            tryVerify(() => !find("Save").enabled);
        }

        function test_a_model_is_asked_what_somebody_means() {
            begin("quiet");
            main.window.go("task", "", "Air the cellar");
            write("When?", "each working morning, halfish seven");
            press("Ask a model what I mean");
            see("Do you mean: Every weekday at 07:30?");
            press("Yes");
            compare(find("When?").text, "Every weekday at 07:30");
            tryVerify(() => find("Save").enabled);
        }

        function test_nothing_written_is_lost_without_a_question() {
            begin("quiet");
            main.window.go("task", "evening-lights", "");
            write("Title", "Lights");
            press("Today");
            see("Keep what you have written?");
            press("Throw it away");
            see("Two things done today");
        }

        function test_the_way_can_be_forgotten() {
            begin("quiet");
            main.window.go("task", "evening-lights", "");
            see("Switch on “Ceiling lamp”");
            press("Forget the way");
            compare(lastAsked("forget_route").task, "evening-lights");
            see("It does not know the way yet.");
        }

        function test_words_from_today_become_a_task() {
            begin("quiet");
            write("What should be done now?", "Air it");
            press("Make it a task");
            see("A new task");
            compare(find("What should be done?").text, "Air it");
        }
    }
}
