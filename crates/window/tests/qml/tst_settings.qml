import QtQuick
import Tactotum

Item {
    width: 100
    height: 100

    Stage {
        name: "Settings"

        function open(scene: string) {
            begin(scene);
            main.window.go("settings", "", "");
            see("Models");
        }

        function test_light_and_dark_and_letters() {
            open("quiet");
            press("Dark");
            tryVerify(() => Theme.dark);
            press("130 %");
            tryVerify(() => Math.abs(Theme.letters - 1.3) < 0.01);
            compare(lastAsked("save_settings").theme, "dark");
        }

        function test_trying_a_model() {
            open("quiet");
            press("Try it");
            see("It works: answered in 1.2 s, and it can see pictures.");
        }

        function test_which_model_to_take() {
            open("quiet");
            press("Which one should I take?");
            see("gemma4:e4b");
            see("It did 57 of 57 small tasks right when we tried it.");
            see("ollama pull qwen3-vl:4b-instruct");
        }

        function test_adding_a_service() {
            open("quiet");
            press("Use one on the internet, or on another computer");
            press("Add a service");
            see("Anthropic gets to see what is on the phone's screen");
            find("Kind of service").asked("other");
            for (const [name, words] of [["Name of the service", "Attic"], ["Address", "attic"]]) {
                click(find(name));
                for (const letter of words)
                    keyClick(letter);
            }
            press("Add it");
            see("The address begins with http");
            const address = find("Address");
            address.text = "http://attic:8080/v1";
            press("Add it");
            tryVerify(() => lastAsked("save_settings").services.Attic?.address === "http://attic:8080/v1");
            see("Attic");
        }

        function test_an_app_that_may_be_about_money_is_only_opened_after_a_question() {
            open("quiet");
            see("First Harbour Bank");
            compare(named("It has nothing to do with money, First Harbour Bank"), null);
            press("It has nothing to do with money, Coin Collector");
            see("Coin Collector is out of bounds, because its name sounds like money (“coin”).");
            // The safe answer is the one that the Enter key finds.
            keyClick(Qt.Key_Return);
            settle();
            compare(asked("save_settings").length, 0);
            press("It has nothing to do with money, Coin Collector");
            keyClick(Qt.Key_Escape);
            compare(asked("save_settings").length, 0);
            press("It has nothing to do with money, Coin Collector");
            press("Let tasks open Coin Collector");
            compare(lastAsked("save_settings").harmless[0], "com.example.coins");
        }

        function test_looking_whether_everything_is_there() {
            open("quiet");
            press("Look whether everything is there");
            see("The keyring is open.");
            see("After a restart of this computer nothing is done until you open Tactotum.");
        }

        function test_numbers_and_switches() {
            open("quiet");
            press("Throw films and pictures away after: more");
            compare(lastAsked("save_settings").keep_days, 4);
            see("4 days");
            press("Lock it again");
            compare(lastAsked("save_settings").lock_after, false);
        }

        function test_starting_with_the_desktop() {
            open("quiet");
            press("Start together with the desktop");
            tryVerify(() => find("Start together with the desktop").on);
            press("Start together with the desktop");
            tryVerify(() => !find("Start together with the desktop").on);
        }
    }
}
