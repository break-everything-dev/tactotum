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
            press("Stop, Read the water meter");
            compare(lastAsked("stop").run, "0900");
            see("You pressed stop.");
            compare(named("Stop, Read the water meter"), null);
        }

        // Where it stands on every page, and that nothing pushes it away.
        function test_stop_is_always_in_the_same_place() {
            begin("busy");
            main.window.width = 900;
            main.window.height = 600;
            settle();
            const place = () => {
                const stop = find("Stop, Read the water meter");
                return stop.mapToItem(main.window.contentItem, 0, 0);
            };
            const first = place();
            verify(first.y > 400 && first.y + 40 < main.window.height, "It is in sight.");
            for (const page of ["tasks", "show", "phone", "notebooks", "settings"]) {
                main.window.go(page, "", "");
                settle();
                compare(place(), first, page);
            }
            main.window.go("run", "0900", "");
            settle();
            compare(place(), first, "the page of the run");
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

        function test_leaving_out_means_the_row_that_was_pressed() {
            begin("quiet");
            // The last one is that of tomorrow.
            press("Skip, Evening lights");
            press("Only tomorrow at 19:00");
            compare(lastAsked("skip").how.at, "2026-12-28T19:00:00Z");
            see("Will be left out");
            press("Do it after all, Evening lights");
            compare(lastAsked("unskip").at, "2026-12-28T19:00:00Z");
            press("Skip, Language lesson");
            press("Leave out the next 3 times");
            compare(lastAsked("skip").how.next, 3);
        }

        // At the lower edge there is no room below the button.
        function test_the_menu_of_the_last_row_can_be_seen_and_reached_by_keyboard() {
            begin("quiet");
            main.window.width = 960;
            main.window.height = 640;
            press("Skip, Language lesson");
            const once = find("Only tomorrow at 21:30");
            const last = find("Leave out the next 3 times");
            const top = once.mapToItem(main.window.contentItem, 0, 0).y;
            const bottom = last.mapToItem(main.window.contentItem, 0, last.height).y;
            verify(top > 0 && bottom < main.window.height, "All of it is in the window: " + top + " to " + bottom);
            const content = once.parent;
            verify(content.parent.height > content.height, "It has a ground, so that the rows do not shine through.");
            keyClick(Qt.Key_Return);
            compare(lastAsked("skip").how.at, "2026-12-28T21:30:00Z");
        }

        function test_what_went_wrong_last_night_waits_until_it_has_been_seen() {
            begin("morning");
            see("Four things did not go as planned");
            see("Lumen wants you to sign in again.");
            press("Show one more");
            see("There was a price on the button");
            press("I have seen it, Lamps off");
            compare(lastAsked("seen").run, "0794");
            see("Three things did not go as planned");
            press("I have seen all of them");
            compare(lastAsked("seen").run, null);
            tryVerify(() => !words().includes("did not go as planned"));
            press("Show them, Yesterday: four done, three did not work");
            see("Lamps off");
        }

        function test_a_time_in_the_sentence_becomes_the_time_of_the_task() {
            begin("quiet");
            const field = find("What should be done now?");
            click(field);
            field.text = "Turn off the lamps every weekday at 22:30";
            see("Every weekday at 22:30. “Make it a task” takes that as its time.");
            press("Make it a task");
            tryCompare(find("When?"), "text", "every weekday at 22:30");
            see("I have taken this out of your sentence.");
            press("Save");
            compare(lastAsked("save_task").when, "every weekday at 22:30");
            compare(lastAsked("save_task").instructions, "Turn off the lamps");
            see("is saved. Next: tomorrow at 22:30.");
        }

        function test_a_pause_with_an_end() {
            begin("quiet");
            press("Pause everything");
            press("Until Sunday, 3 January");
            const asked = lastAsked("pause");
            compare(asked.paused, true);
            compare(asked.until, "2027-01-03T00:00:00Z");
            see("Paused until Sunday, 3 January.");
            verify(!words().includes("Do it after all"));
            press("Go on");
            compare(lastAsked("pause").paused, false);
            tryVerify(() => !words().includes("Paused until"));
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
            press("Show them, Ten more, all as they should be");
            see("Open for ten minutes.");
        }
    }
}
