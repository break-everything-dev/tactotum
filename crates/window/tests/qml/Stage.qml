import QtQuick
import QtTest
import Tactotum

// What every test needs: the pretend service, the whole program, and ways to find what a person would see.
TestCase {
    id: stage

    property Main main: null
    readonly property PretendService service: PretendService {}

    when: windowShown
    visible: true

    Component {
        id: program

        Main {}
    }

    // Opens the program while the service stands at a scene. `greeted` is somebody who has yet to take the first steps.
    function begin(scene: string, greeted: bool) {
        // Whatever Qt complains about is a mistake of ours, except that there is no desktop here for the icon,
        // and no fonts but our own.
        failOnWarning(/^(?![\s\S]*(No native|Cannot find font directory))[\s\S]+/);
        service.start(scene, !greeted);
        launch();
        service.stopTheClock();
        settle();
        verify(!complained(), "Nobody is greeted with a complaint.");
    }

    // Starts the program, as somebody does who has used it before or not, whatever it remembers. It stands in
    // no window of ours, just as in real life: Qt does not show a window that waits for the one around it.
    function launch() {
        main = program.createObject(null) as Main;
        tryVerify(() => main.shell.view.connected, 5000, "The service answers.");
        tryVerify(() => asked("notebooks").length > 0, 5000, "Everything has been asked.");
        stage.parent = main.window.contentItem;
    }

    // Ends the program, but not the service.
    function leave() {
        stage.parent = home;
        if (main)
            main.destroy();
        main = null;
        wait(0);
    }

    // Whether the window says that the service could not be asked.
    function complained(): bool {
        return words().includes("not there at the moment");
    }

    function cleanup() {
        leave();
        service.stop();
        wait(0);
    }

    property Item home: null
    Component.onCompleted: home = parent

    function settle() {
        wait(30);
        waitForRendering(main.window.contentItem, 200);
    }

    // Everything visible in an item, itself included.
    function all(item: Item): var {
        let found = [item];
        for (const child of item.children) {
            if (child.visible)
                found = found.concat(all(child));
        }
        return found;
    }

    function named(name: string, inside: Item): Item {
        const found = all(inside ?? main.window.contentItem).filter(item => item.Accessible.name === name && !item.Accessible.ignored);
        return found.length > 0 ? found[found.length - 1] : null;
    }

    // Waits for something with this name, as a screen service would say it.
    function find(name: string, inside: Item): Item {
        tryVerify(() => named(name, inside) !== null, 3000, "There is “" + name + "”.");
        return named(name, inside);
    }

    // Presses something, after scrolling to it as a person would.
    function click(item: Item) {
        settle();
        for (let around = item.parent; around; around = around.parent) {
            (around as Scroll)?.reveal(item);
        }
        settle();
        mouseClick(item);
        settle();
    }

    function press(name: string, inside: Item) {
        const item = find(name, inside);
        verify(item.enabled, "“" + name + "” can be pressed.");
        click(item);
    }

    // All words that can be read.
    function words(inside: Item): string {
        return all(inside ?? main.window.contentItem).filter(item => item instanceof Text || item instanceof TextEdit).map(item => item.text).join("\n");
    }

    function see(what: string, inside: Item) {
        tryVerify(() => words(inside).includes(what), 3000, "“" + what + "” can be read.");
    }

    // The requests of one kind that the service has got, the last one at the end: what stands in them, or `true`. What
    // has just been asked is on its way, on another thread, and counts as well.
    function asked(what: string): var {
        for (let patience = 0; patience < 300 && !service.isQuiet(); patience++)
            wait(10);
        const requests = service.requests().split("\n").filter(line => line !== "").map(line => JSON.parse(line));
        return requests.filter(request => request === what || request[what] !== undefined).map(request => request[what] ?? true);
    }

    function lastAsked(what: string): var {
        tryVerify(() => asked(what).length > 0, 3000, "The service was asked to " + what + ".");
        const requests = asked(what);
        return requests[requests.length - 1];
    }
}
