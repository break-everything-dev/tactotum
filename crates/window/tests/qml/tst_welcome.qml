import QtQuick

Item {
    width: 100
    height: 100

    Stage {
        name: "Welcome"

        function test_the_short_way_to_the_first_success() {
            begin("fresh", true);
            see("Good day. I am Tactotum.");
            see("Connect the phone with a cable.");
            // The phone is connected.
            press("By Wi-Fi");
            tryVerify(() => asked("nearby").length > 0);
            for (const [name, words] of [["Address and port", "10.0.0.9:37123"], ["Pairing code", "123456"]]) {
                click(find(name));
                for (const letter of words)
                    keyClick(letter);
            }
            press("Pair");
            see("Something has to understand what is on the screen.");
            find("The model that decides").asked("ollama/example-vl:8b");
            see("It works: answered in 1.2 s, and it can see pictures.");
            press("Go on with this one");
            see("Choose another one");
            press("Yes, start by itself");
            see("Tactotum starts by itself when you log in.");
            press("Look in the settings how full the battery is");
            compare(lastAsked("do").task.instructions, "Look in the settings how full the battery is");
            see("Unlocking the phone");
            press("Stop");
            compare(asked("stop").length, 1);
        }

        function test_it_can_be_left_and_taken_up_again() {
            begin("fresh", true);
            press("Leave this for later");
            see("Nothing to do yet.");
            main.window.go("settings", "", "");
            press("Take the first steps again");
            see("Good day. I am Tactotum.");
        }
    }
}
