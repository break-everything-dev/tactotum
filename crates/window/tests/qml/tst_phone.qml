import QtQuick
import QtTest
import Tactotum

Item {
    width: 100
    height: 100

    Stage {
        id: stage

        name: "Phone"

        function glass(): Item {
            let found = null;
            tryVerify(() => (found = all(main.window.contentItem).find(item => item instanceof TouchGlass)) !== undefined);
            tryVerify(() => all(found).some(item => item instanceof PhoneGlass && item.glass.seen), 5000, "The phone is seen.");
            return found;
        }

        function test_the_phone_is_touched_where_the_mouse_is() {
            begin("quiet");
            main.window.go("phone", "", "");
            see("Awake and unlocked. Battery 81 %, charging.");
            const screen = glass();
            settle();
            const from = screen.mapToItem(main.window.contentItem, screen.width / 2, screen.height / 4);
            mouseClick(main.window.contentItem, from.x, from.y);
            const place = lastAsked("touch").gesture.tap.point;
            fuzzyCompare(place.x, 540, 12);
            fuzzyCompare(place.y, 600, 24);
        }

        function test_what_is_typed_goes_to_the_phone_and_tab_leads_on() {
            begin("quiet");
            main.window.go("phone", "", "");
            const screen = glass();
            const keys = named("The phone's screen. What you type goes to the phone.", screen);
            keys.forceActiveFocus(Qt.TabFocusReason);
            keyClick("a");
            tryVerify(() => asked("touch").some(touch => touch.gesture.write?.text === "a"));
            keyClick(Qt.Key_Backspace);
            compare(lastAsked("touch").gesture.press, "backspace");
            keyClick(Qt.Key_Tab);
            verify(!keys.activeFocus, "Nobody is caught in here.");
        }

        function test_a_phone_that_sleeps_says_so_and_is_woken() {
            begin("asleep");
            main.window.go("phone", "", "");
            see("Asleep and locked.");
            see("It is asleep. Wake it to see something.");
            press("Wake it");
            tryVerify(() => asked("wake").length === 1);
            see("Awake and unlocked.");
            tryVerify(() => !words().includes("It is asleep."));
        }

        function test_a_code_is_kept_tried_and_forgotten() {
            begin("quiet");
            main.window.go("phone", "", "");
            press("Remove the code");
            see("There is no code.");
            const field = find("PIN of the phone");
            click(field);
            for (const digit of "12")
                keyClick(digit);
            press("Put it into the keyring");
            see("A PIN has at least four digits");
            verify(asked("set_code").length === 0);
            click(field);
            for (const digit of "34")
                keyClick(digit);
            press("Put it into the keyring");
            see("There is a code in the keyring.");
            compare(field.text, "", "It does not stay in the window.");
            press("Try it out");
            see("It works: the phone was locked and unlocked.");
        }

        function test_connecting_by_wifi() {
            begin("fresh");
            main.window.go("phone", "", "");
            see("Nothing is installed on the phone");
            press("By Wi-Fi");
            tryVerify(() => asked("nearby").length > 0);
            for (const [name, words] of [["Address and port", "10.0.0.9:37123"], ["Pairing code", "000000"]]) {
                click(find(name));
                for (const letter of words)
                    keyClick(letter);
            }
            press("Pair");
            see("The phone did not accept the code.");
        }
    }
}
