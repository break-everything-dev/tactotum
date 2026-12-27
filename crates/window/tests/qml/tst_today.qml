import QtQuick
import Tactotum

Item {
    width: 100
    height: 100

    Stage {
        name: "Today"

        function test_the_day_at_a_glance() {
            begin("quiet");
            see("Two things done today, one did not work.");
            see("Dry until four, then rain.");
            see("Did not work");
            see("Tomorrow");
        }

        function test_what_runs_is_seen_step_by_step() {
            begin("busy");
            see("Working on “Read the water meter”.");
            see("Wrote “04812” into “Cold water”");
            service.tell(JSON.stringify({
                step: {
                    run: "0900",
                    step: {
                        number: 4,
                        at_millis: 12000,
                        what: "Tapped “Save”",
                        source: "route",
                        package: "",
                        decided_millis: 1,
                        acted_millis: 1,
                        picture: false
                    }
                }
            }));
            see("Tapped “Save”");
            press("Stop");
            compare(lastAsked("stop").run, "0900");
            see("You pressed stop.");
        }

        function test_the_phone_is_seen_while_something_runs() {
            begin("quiet");
            main.window.width = 1200;
            press("Start now, Evening lights");
            see("Working on “Evening lights”.");
            tryVerify(() => all(main.window.contentItem).some(item => item instanceof PhoneGlass && item.glass.seen), 4000, "The phone is seen.");
        }

        function test_a_question_is_answered() {
            begin("question");
            see("May I tap “Send” in Chatter?");
            compare(main.shell.view.pages[0].waiting, 1);
            press("Yes, do it");
            compare(lastAsked("answer").yes, true);
            tryVerify(() => !words().includes("May I tap"));
        }

        function test_saying_what_should_be_done_now() {
            begin("quiet");
            const field = find("What should be done now?");
            click(field);
            for (const letter of "Water it")
                keyClick(letter);
            press("Do it once");
            compare(lastAsked("do").task.instructions, "Water it");
            compare(field.text, "", "There is room for the next wish.");
            see("Working on “Water it”.");
        }

        function test_putting_off_leaving_out_and_back() {
            begin("quiet");
            see("In 12 minutes");
            press("Later, Fetch the parcel notice");
            compare(lastAsked("later").task, "parcel");
            see("Put off from 11:45");
            press("Back to its time, Fetch the parcel notice");
            compare(lastAsked("unskip").task, "parcel");
            tryVerify(() => !words().includes("Put off from"));
        }

        function test_leaving_out_once_today_or_the_next_few_times() {
            begin("quiet");
            press("Skip, Evening lights");
            press("Leave out the next 3 times");
            compare(lastAsked("skip").how.next, 3);
            see("Will be left out");
            press("Do it after all, Evening lights");
            press("Skip, Language lesson");
            press("For today");
            compare(lastAsked("skip").how, "today");
        }

        function test_a_service_that_crashes_is_missed_and_found_again() {
            begin("quiet");
            service.stop();
            // We start it again ourselves, but here there is no program next to the tests.
            see("service is missing");
            verify(!main.shell.view.connected);
            service.start("quiet", true);
            press("Try again");
            tryVerify(() => main.shell.view.connected);
            see("Two things done today");
        }

        function test_many_things_are_folded_and_unfolded() {
            begin("many");
            see("more, all as they should be");
            verify(!words().includes("Open for ten minutes."));
            press("Show them");
            see("Open for ten minutes.");
        }
    }
}
