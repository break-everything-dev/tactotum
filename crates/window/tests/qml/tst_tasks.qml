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
            // Neither Escape nor a press beside it costs anything.
            keyClick(Qt.Key_Escape);
            compare(find("Title").text, "Lights");
            press("Today");
            mouseClick(main.window.contentItem, 5, 5);
            settle();
            compare(find("Title").text, "Lights");
            press("Today");
            press("Go on writing");
            compare(find("Title").text, "Lights");
            press("Today");
            press("Throw it away");
            see("Two things done today");
        }

        function test_a_task_without_a_time_says_so() {
            begin("quiet");
            main.window.go("task", "", "Air the cellar");
            see("No time: it never starts by itself, only when you say so.");
            press("Save");
            see("“Air the cellar” is saved. It has no time, so it runs only when you start it.");
            see("Never by itself, only when you start it");
            compare(named("Air the cellar: on its own time"), null, "There is nothing to switch on.");
        }

        function test_a_time_among_the_instructions_is_asked_about_before_saving() {
            begin("quiet");
            main.window.go("task", "", "");
            write("What should be done?", "Air the cellar on fridays at 17:00");
            see("Your sentence says “on fridays at 17:00”. Is that when it should be done?");
            press("Save");
            see("When should it be done?");
            const answers = all(main.window.contentItem).filter(item => item.Accessible.name === "Every Friday at 17:00");
            click(answers[answers.length - 1]);
            compare(lastAsked("save_task").when, "on fridays at 17:00");
            compare(lastAsked("save_task").instructions, "Air the cellar");
        }

        function test_a_task_can_be_left_out_on_its_own_page() {
            begin("quiet");
            main.window.go("task", "evening-lights", "");
            press("Skip…");
            press("Only today at 19:00");
            compare(lastAsked("skip").how.at, "2026-12-27T19:00:00Z");
            see("Will be left out today at 19:00.");
            press("Do it after all");
            compare(lastAsked("unskip").task, "evening-lights");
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
