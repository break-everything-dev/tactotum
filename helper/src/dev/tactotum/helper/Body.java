package dev.tactotum.helper;

import java.io.IOException;
import java.util.Collections;
import java.util.HashSet;
import java.util.Set;
import java.util.function.Consumer;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Everything that the helper can do, put together. */
final class Body {
    private static final String DONE = "null";

    private final String version;
    private final Consumer<String> news;
    private final Automation automation;
    private final Windows windows;
    private final Eyes eyes;
    private final Pulse pulse;
    private final Arrival arrival;
    private final Glass glass;
    private final State state;
    private final Fingers fingers;
    private final Apps apps;
    private final Hands hands;
    private final Pictures pictures;
    private final Lock lock;
    /** Only made when it is needed: a phone without notices can still do everything else. */
    private volatile Notices notices;
    private final Showing showing;

    /** For whom we work, show a notice, and watch. When they hang up, that is over. */
    private Client worker;

    private Client notifier;
    private Client watcher;

    Body(String version, Consumer<String> news) {
        this.version = version;
        this.news = news;
        // Events may come before everything is there.
        Pulse[] listening = new Pulse[1];
        Showing[] watching = new Showing[1];
        automation =
                Automation.open(
                        event -> {
                            if (listening[0] != null) {
                                listening[0].hear(event);
                            }
                            if (watching[0] != null) {
                                watching[0].hear(event);
                            }
                            if (notices != null) {
                                notices.hear(event);
                            }
                        });
        windows = new Windows(automation);
        eyes = new Eyes(automation, windows);
        pulse = new Pulse(windows);
        glass = new Glass(windows);
        state = new State(glass, windows);
        fingers = new Fingers();
        apps = new Apps();
        arrival = new Arrival(automation, windows, pulse);
        hands = new Hands(automation, eyes, windows, pulse, arrival, fingers, apps, glass);
        pictures = new Pictures(automation);
        lock = new Lock(state, eyes, fingers);
        showing = new Showing(automation, eyes, windows, pulse, glass, moment -> news.accept("{\"moment\":" + moment + "}"));
        listening[0] = pulse;
        watching[0] = showing;
        glass.start(() -> news.accept("\"finger\""));
        state.listen(() -> news.accept("\"presence\""));
    }

    /** Answers one question. */
    Wire.Message serve(Client client, JSONObject request, byte[] bytes)
            throws Refused, JSONException, IOException, InterruptedException {
        switch (request.getString("do")) {
            case "hello":
                return words(
                        new JSONObject()
                                .put("version", version)
                                .put("can_touch", fingers.allowed())
                                .toString());
            case "feels_fingers":
                return words(String.valueOf(glass.works()));
            case "look":
                return words(Tell.screen(eyes.look()));
            case "picture":
                return picture(request);
            case "clock":
                return words(String.valueOf(micros()));
            case "act":
                state.acted();
                try {
                    hands.act(request.get("gesture"), request.getLong("look"));
                } finally {
                    state.acted();
                }
                return words(DONE);
            case "settle":
                return words(String.valueOf(arrival.settle(request.getLong("quiet"), request.getLong("limit"))));
            case "apps":
                return words(Tell.apps(apps.list()));
            case "presence":
                return words(state.tell().toString());
            case "begin":
                begin(client, request);
                return words(DONE);
            case "end":
                end(client);
                return words(DONE);
            case "unlock":
                return unlock(request, bytes);
            case "lock":
                return words(String.valueOf(lock.close()));
            case "notice":
                return words(notice(client, request));
            case "remove_notice":
                removeNotice(client);
                return words(DONE);
            case "watch":
                watch(client);
                return words(DONE);
            case "stop_watching":
                return words(stopWatching(client));
            case "quit":
                close();
                System.exit(0);
                return words(DONE);
            default:
                throw new Refused(Refused.OTHER, "the helper on the phone does not know this request");
        }
    }

    /** The clock by which the moving image is timed. */
    private static long micros() {
        return System.nanoTime() / 1000;
    }

    private static Wire.Message words(String words) {
        return new Wire.Message(words, Wire.NOTHING);
    }

    private Wire.Message picture(JSONObject request) throws Refused, JSONException {
        Windows.Scene scene = windows.now();
        long taken = micros();
        Pictures.Picture picture = pictures.take(request.getInt("longest"), request.optBoolean("exact"));
        String about =
                new JSONObject()
                        .put("generation", scene.generation)
                        .put("micros", taken)
                        .put("width", picture.width)
                        .put("height", picture.height)
                        .put("screen_width", scene.screen.width())
                        .put("screen_height", scene.screen.height())
                        .toString();
        return new Wire.Message(about, picture.bytes);
    }

    private synchronized void begin(Client client, JSONObject request) throws JSONException {
        worker = client;
        Set<String> packages = new HashSet<>();
        JSONArray listed = request.getJSONArray("out_of_bounds");
        for (int i = 0; i < listed.length(); i++) {
            packages.add(listed.getString(i));
        }
        hands.keepOff(packages);
        glass.watch(!request.optBoolean("despite_fingers"));
        state.stayAwake(true);
    }

    private synchronized void end(Client client) {
        if (worker == client) {
            worker = null;
            hands.keepOff(Collections.emptySet()); // The next one brings a list of its own.
            glass.watch(false);
            state.stayAwake(false);
        }
    }

    private Wire.Message unlock(JSONObject request, byte[] code) throws JSONException {
        state.acted();
        String result = lock.open(request.isNull("kind") ? null : request.getString("kind"), code);
        state.acted();
        return words(
                new JSONObject()
                        .put("result", result)
                        .put("wanted", lock.wanted == null ? JSONObject.NULL : lock.wanted)
                        .toString());
    }

    private synchronized String notice(Client client, JSONObject request) throws JSONException {
        JSONArray buttons = request.getJSONArray("buttons");
        String[] answers = new String[buttons.length()];
        String[] names = new String[buttons.length()];
        for (int i = 0; i < answers.length; i++) {
            answers[i] = buttons.getJSONObject(i).getString("answer");
            names[i] = buttons.getJSONObject(i).getString("name");
        }
        if (notices == null) {
            notices = new Notices(answer -> news.accept("{\"answer\":" + JSONObject.quote(answer) + "}"));
        }
        notifier = client;
        notices.show(
                request.getString("title"),
                request.getString("text"),
                answers,
                names);
        return String.valueOf(notices.isShown());
    }

    private synchronized void removeNotice(Client client) {
        if (notifier == client) {
            notifier = null;
            notices.remove();
        }
    }

    private synchronized void watch(Client client) {
        watcher = client;
        showing.start();
    }

    private synchronized String stopWatching(Client client) throws IOException {
        if (watcher != client) {
            return DONE;
        }
        watcher = null;
        return showing.finish();
    }

    /** Somebody has hung up. What they wanted is over. */
    void release(Client client) {
        if (client.hasVanished() && lock.liesOpen()) {
            // They may be back in a moment. If not, we have to be awake to lock the phone.
            Log.attempt("stay awake", () -> state.linger(2 * Server.GRACE_MILLIS));
        }
        end(client);
        removeNotice(client);
        Log.attempt("stop watching", () -> stopWatching(client));
    }

    void close() {
        if (notices != null) {
            notices.forget();
        }
        automation.close();
    }

    /** Nobody is left who could lock the phone. */
    void lockWhatWeOpened() {
        if (lock.liesOpen()) {
            lock.close();
        }
    }
}
