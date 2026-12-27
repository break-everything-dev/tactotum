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

        function test_adding_a_service() {
            open("quiet");
            press("Where models come from");
            press("Add a service");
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

        function test_only_a_suspicion_can_be_taken_back() {
            open("quiet");
            see("First Harbour Bank");
            verify(named("May be used again, First Harbour Bank") === null);
            press("It has nothing to do with money, Coin Collector");
            compare(lastAsked("save_settings").harmless[0], "com.example.coins");
        }

        function test_looking_whether_everything_is_there() {
            open("quiet");
            press("Look whether everything is there");
            see("The keyring is open.");
            see("“tactotum service install” has systemd start it.");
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
