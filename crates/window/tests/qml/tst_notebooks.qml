import QtQuick

Item {
    width: 100
    height: 100

    Stage {
        name: "Notebooks"

        function open() {
            begin("quiet");
            main.window.go("notebooks", "", "");
            press("learning");
            see("Still difficult");
        }

        function test_reading_and_correcting() {
            open();
            verify(!words().includes("**"), "Nobody has to read markup.");
            press("Change it");
            const page = find("The page");
            page.text = "# Portuguese\n\nWe are at lesson 16.";
            press("Save");
            compare(lastAsked("write_notebook").name, "learning");
            see("We are at lesson 16.");
        }

        function test_former_versions_say_what_changed_and_come_back() {
            open();
            press("Earlier versions");
            see("Next");
            const choice = find("Version");
            choice.asked("2");
            press("Bring this version back");
            verify(lastAsked("write_notebook").text.includes("lesson 13"));
        }

        function test_the_journal_is_searched() {
            open();
            press("What happened");
            see("Lesson 13 without a mistake.");
            click(find("Search the journal"));
            for (const letter of "past")
                keyClick(letter);
            see("1 entry found");
            verify(!words().includes("Lesson 13 without a mistake."));
        }
    }
}
