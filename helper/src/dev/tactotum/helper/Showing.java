package dev.tactotum.helper;

import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.graphics.Point;
import android.graphics.Rect;
import android.os.SystemClock;
import android.view.ViewConfiguration;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import java.io.IOException;
import java.util.List;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import org.json.JSONObject;

/**
 * Watches a person who shows how something is done.
 *
 * <p>Fingers are felt on the glass itself. What they touched is taken from the screen as it was just before: while a
 * finger is still down, the app has not done anything yet.
 */
final class Showing {
    /** Two taps within this time belong together. */
    private static final long DOUBLE_TAP_MILLIS = 300;

    /** How long an app may take to come to the front after its icon was tapped. */
    private static final long OPENING_MILLIS = 4000;

    /** What an app writes into a field within this time after a tap was not written by the person. */
    private static final long ANSWER_MILLIS = 400;

    /** The screen is read again when it has been quiet for so long, to be prepared for the next finger. */
    private static final long QUIET_MILLIS = 80;

    private final Automation automation;
    private final Eyes eyes;
    private final Windows windows;
    private final Pulse pulse;
    private final Glass glass;
    private final Consumer<String> tell;
    private final LinkedBlockingQueue<Runnable> work = new LinkedBlockingQueue<>();
    private final float density = Shell.get().getResources().getDisplayMetrics().density;
    private volatile boolean watching;
    private Thread worker;
    private long begun;
    private String home = "";

    /** The screen as it was last read. */
    private Eyes.Look latest;

    /** What has been done but not told yet, because what follows may belong to it. */
    private Deed pending;

    private Writing writing;
    private long tappedAt;
    private Point down;
    private long downAt;
    private float path;
    private Eyes.Look before;

    /** Something that was done. */
    private static final class Deed {
        final long at;
        final Eyes.Look before;
        String words;
        Point tapped;

        Deed(long at, Eyes.Look before, String words) {
            this.at = at;
            this.before = before;
            this.words = words;
        }
    }

    /** A field that is being written into. */
    private static final class Writing {
        long at;
        Eyes.Look before;
        int field;
        AccessibilityNodeInfo node;
        String text;
        boolean secret;
    }

    Showing(
            Automation automation,
            Eyes eyes,
            Windows windows,
            Pulse pulse,
            Glass glass,
            Consumer<String> tell) {
        this.automation = automation;
        this.eyes = eyes;
        this.windows = windows;
        this.pulse = pulse;
        this.glass = glass;
        this.tell = tell;
    }

    /** Begins to watch, from the beginning if we are watching already. */
    void start() {
        stop();
        PackageManager packages = Shell.get().getPackageManager();
        ResolveInfo launcher =
                packages.resolveActivity(
                        new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME),
                        PackageManager.MATCH_DEFAULT_ONLY);
        home = launcher == null ? "" : launcher.activityInfo.packageName;
        // Whoever is told that we are watching may touch the phone at once, so the first look comes before.
        latest = eyes.look();
        begun = SystemClock.uptimeMillis();
        pending = null;
        writing = null;
        down = null;
        work.clear();
        watching = true;
        worker = new Thread(this::work, "showing");
        worker.start();
        glass.listen(
                new Glass.Listener() {
                    @Override
                    public void down(Point at, long time) {
                        work.add(() -> fingerDown(at, time));
                    }

                    @Override
                    public void move(Point at, long time) {
                        work.add(() -> fingerMoved(at));
                    }

                    @Override
                    public void up(Point at, long time) {
                        work.add(() -> fingerUp(at, time));
                    }
                });
    }

    private void stop() {
        glass.listen(null);
        watching = false;
        Thread thread = worker;
        if (thread != null) {
            thread.interrupt();
            try {
                thread.join(2000);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
            worker = null;
        }
    }

    /** Ends watching and tells what the screen shows at last. */
    String finish() throws IOException {
        stop();
        Runnable rest;
        while ((rest = work.poll()) != null) {
            rest.run();
        }
        flush();
        flushWriting();
        return Tell.screen(eyes.look());
    }

    /** Android says that something has happened. */
    void hear(AccessibilityEvent event) {
        if (watching && event.getEventType() == AccessibilityEvent.TYPE_VIEW_TEXT_CHANGED) {
            AccessibilityNodeInfo source = event.getSource();
            if (source != null && source.isEditable() && source.isFocused()) {
                boolean secret = event.isPassword() || source.isPassword();
                String text = secret ? "" : String.valueOf(source.isShowingHintText() ? "" : source.getText());
                long now = SystemClock.uptimeMillis();
                work.add(() -> written(source, text, secret, now));
            }
        }
    }

    private void work() {
        while (watching) {
            try {
                Runnable next = work.poll(QUIET_MILLIS, TimeUnit.MILLISECONDS);
                if (next != null) {
                    next.run();
                    continue;
                }
                if (pending != null && SystemClock.uptimeMillis() - pending.at > DOUBLE_TAP_MILLIS) {
                    flush();
                }
                boolean stale = latest == null || pulse.changedSince(latest.at);
                if (stale && down == null) {
                    latest = eyes.look();
                }
            } catch (InterruptedException e) {
                return;
            } catch (RuntimeException e) {
                Log.warn("missed something that was shown", e);
            }
        }
    }

    private void fingerDown(Point at, long time) {
        down = at;
        downAt = time;
        path = 0;
        // The app only acts when the finger leaves. If it has stayed down while we looked, we have seen what it is about
        // to touch. If it was quicker, what we saw earlier is nearer to that than what the app has made of it.
        before = latest;
        if (latest == null || pulse.changedSince(latest.at)) {
            latest = eyes.look();
            if (before == null || glass.left() < time) {
                before = latest;
            }
        }
    }

    private void fingerMoved(Point at) {
        if (down != null) {
            path = Math.max(path, (float) Math.hypot(at.x - down.x, at.y - down.y));
        }
    }

    private void fingerUp(Point at, long time) {
        Point from = down;
        down = null;
        if (from == null || before == null) {
            return;
        }
        fingerMovedTo(from, at);
        Windows.Window touched = before.scene.at(from.x, from.y);
        long millis = time - downAt;
        boolean moved = path > 12 * density;
        if (touched != null && touched.kind == Windows.Kind.KEYBOARD) {
            keyboard(touched, at);
            return;
        }
        flushWriting();
        tappedAt = time;
        if (moved) {
            String key = edge(from, at, millis);
            put(new Deed(downAt, before, key != null ? pressed(key) : swiped(from, at, millis)));
            return;
        }
        if (touched != null && touched.kind == Windows.Kind.ASIDE) {
            String key = button(touched, at);
            if (key != null) {
                put(new Deed(downAt, before, pressed(key)));
            }
            return;
        }
        boolean held = millis >= ViewConfiguration.getLongPressTimeout();
        Deed first = pending;
        if (!held
                && first != null
                && first.tapped != null
                && downAt - first.at < DOUBLE_TAP_MILLIS + 100
                && Math.hypot(first.tapped.x - at.x, first.tapped.y - at.y) < 40 * density
                && first.before.scene.generation == before.scene.generation) {
            first.words = touched("double_tapped", first.tapped, first.before);
            first.tapped = null;
            flush();
            return;
        }
        Deed deed = new Deed(downAt, before, touched(held ? "held" : "tapped", at, before));
        if (!held) {
            deed.tapped = at;
        }
        put(deed);
    }

    private void fingerMovedTo(Point from, Point at) {
        path = Math.max(path, (float) Math.hypot(at.x - from.x, at.y - from.y));
    }

    /** The key at the lower right that searches, sends or goes on leaves no text behind. */
    private void keyboard(Windows.Window keyboard, Point at) {
        Rect keys = keyboard.bounds;
        boolean corner =
                at.x > keys.left + keys.width() * 4 / 5 && at.y > keys.top + keys.height() * 3 / 5;
        if (!corner) {
            return;
        }
        Eyes.Look look = before;
        long touchedAt = downAt;
        String text = writing == null ? null : writing.text;
        // Whether it was that key shows a moment later: the text is the same, and something else has changed.
        long until = SystemClock.uptimeMillis() + 400;
        while (SystemClock.uptimeMillis() < until) {
            Runnable next;
            try {
                next = work.poll(50, TimeUnit.MILLISECONDS);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                return;
            }
            if (next != null) {
                next.run();
            }
        }
        String now = writing == null ? null : writing.text;
        boolean same = text == null ? now == null : text.equals(now);
        if (same && pulse.changedSince(touchedAt)) {
            flushWriting();
            put(new Deed(touchedAt, look, pressed("enter")));
        }
    }

    private void written(AccessibilityNodeInfo source, String text, boolean secret, long now) {
        if (now - tappedAt < ANSWER_MILLIS) {
            return; // The app has filled it in because of the tap: a suggestion that was chosen, or a cross.
        }
        if (writing != null && !writing.node.equals(source)) {
            flushWriting();
        }
        if (writing == null) {
            flush();
            Eyes.Look look = before != null ? before : latest;
            writing = new Writing();
            writing.at = now;
            writing.before = look;
            writing.node = source;
            writing.field = -1;
            for (int i = 0; look != null && i < look.things.size(); i++) {
                if (look.things.get(i).node.equals(source)) {
                    writing.field = i;
                }
            }
        }
        writing.text = text;
        writing.secret |= secret;
    }

    private void flushWriting() {
        Writing done = writing;
        writing = null;
        if (done == null || done.before == null) {
            return;
        }
        String node = done.field < 0 ? "null" : String.valueOf(done.field);
        String text = done.secret ? "\"\"" : JSONObject.quote(done.text);
        String words = "{\"wrote\":{\"node\":" + node + ",\"text\":" + text + ",\"secret\":" + done.secret + "}}";
        send(new Deed(done.at, done.before, words));
    }

    private void put(Deed deed) {
        flush();
        pending = deed;
    }

    /** Tells what was done last, now that nothing more can belong to it. */
    private void flush() {
        Deed deed = pending;
        pending = null;
        if (deed == null) {
            return;
        }
        if (deed.tapped != null && deed.before.scene.app().equals(home)) {
            String opened = opened(deed.before);
            if (opened != null) {
                deed.words = "{\"opened\":{\"package\":" + JSONObject.quote(opened) + "}}";
            }
        }
        send(deed);
    }

    /** The app that has come to the front after a tap on the home screen, or {@code null}. */
    private String opened(Eyes.Look before) {
        long until = SystemClock.uptimeMillis() + OPENING_MILLIS;
        while (true) {
            Windows.Scene now = windows.now();
            if (!now.app().isEmpty() && !now.app().equals(home) && now.top != null && now.app().equals(now.top.getPackageName())) {
                return now.app();
            }
            boolean waiting = now.top != null && !now.top.getPackageName().equals(home);
            if (!waiting || SystemClock.uptimeMillis() > until) {
                return null; // Something on the home screen itself: a folder, a page, a widget.
            }
            SystemClock.sleep(50);
        }
    }

    private void send(Deed deed) {
        try {
            tell.accept(
                    "{\"at_millis\":"
                            + Math.max(0, deed.at - begun)
                            + ",\"before\":"
                            + Tell.screen(deed.before)
                            + ",\"deed\":"
                            + deed.words
                            + "}");
        } catch (IOException e) {
            Log.warn("could not tell what was shown", e);
        }
    }

    private static String pressed(String key) {
        return "{\"pressed\":\"" + key + "\"}";
    }

    private static String touched(String kind, Point at, Eyes.Look look) {
        int node = look.at(at.x, at.y);
        return "{\"" + kind + "\":{\"at\":" + Tell.point(at) + ",\"node\":" + (node < 0 ? "null" : node) + "}}";
    }

    private static String swiped(Point from, Point to, long millis) {
        return "{\"swiped\":{\"from\":"
                + Tell.point(from)
                + ",\"to\":"
                + Tell.point(to)
                + ",\"millis\":"
                + millis
                + "}}";
    }

    /** What a line from the edge of the glass means, or {@code null} if it is none. */
    private String edge(Point from, Point to, long millis) {
        Rect screen = before.scene.screen;
        int across = to.x - from.x;
        int along = to.y - from.y;
        boolean upright = Math.abs(along) > Math.abs(across);
        if (upright && from.y < 24 * density && along > 0) {
            return "notifications";
        }
        if (hasButtons()) {
            return null;
        }
        if (upright && from.y > screen.height() - 32 * density && along < 0) {
            return millis > 600 ? "recents" : "home";
        }
        boolean fromSide = from.x < 24 * density || from.x > screen.width() - 24 * density;
        return !upright && fromSide ? "back" : null;
    }

    /** There are buttons for back and home, so lines from the edges mean nothing. */
    private boolean hasButtons() {
        for (Windows.Window window : before.scene.windows) {
            if (window.kind == Windows.Kind.ASIDE && window.owner.equals("com.android.systemui")) {
                AccessibilityNodeInfo root = automation.root(window.info);
                if (root != null && !root.findAccessibilityNodeInfosByViewId("com.android.systemui:id/back").isEmpty()) {
                    return true;
                }
            }
        }
        return false;
    }

    private String button(Windows.Window bar, Point at) {
        AccessibilityNodeInfo root = automation.root(bar.info);
        String[][] keys = {{"back", "back"}, {"home", "home"}, {"home_button", "home"}, {"recent_apps", "recents"}};
        for (String[] key : keys) {
            if (root == null) {
                break;
            }
            List<AccessibilityNodeInfo> found =
                    root.findAccessibilityNodeInfosByViewId("com.android.systemui:id/" + key[0]);
            for (AccessibilityNodeInfo node : found) {
                Rect bounds = new Rect();
                node.getBoundsInScreen(bounds);
                if (bounds.contains(at.x, at.y)) {
                    return key[1];
                }
            }
        }
        return null;
    }
}
