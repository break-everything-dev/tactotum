package dev.tactotum.helper;

import android.app.UiAutomation;
import android.accessibilityservice.AccessibilityService;
import android.graphics.Point;
import android.graphics.Rect;
import android.os.SystemClock;
import android.view.KeyEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction;
import java.util.Collections;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import org.json.JSONException;
import org.json.JSONObject;

/** Does things, after having made sure that the screen is still the one that they were meant for. */
final class Hands {
    /** A page that still slides in takes no touches, and Android says so. For so long we try again. */
    private static final long TRYING_MILLIS = 1500;

    /** How long we wait before that, unless something changes earlier. */
    private static final long PAUSE_MILLIS = 40;

    private final UiAutomation ui;
    private final Eyes eyes;
    private final Windows windows;
    private final Pulse pulse;
    private final Arrival arrival;
    private final Fingers fingers;
    private final Pen pen;
    private final Apps apps;
    private final Glass glass;
    private volatile Set<String> outOfBounds = Collections.emptySet();

    Hands(
            Automation automation,
            Eyes eyes,
            Windows windows,
            Pulse pulse,
            Arrival arrival,
            Fingers fingers,
            Apps apps,
            Glass glass) {
        this.ui = automation.ui;
        this.eyes = eyes;
        this.windows = windows;
        this.pulse = pulse;
        this.arrival = arrival;
        this.fingers = fingers;
        this.pen = new Pen(automation, fingers);
        this.apps = apps;
        this.glass = glass;
    }

    /** Keep off these apps from now on, whatever we are told. */
    void keepOff(Set<String> packages) {
        outOfBounds = new HashSet<>(packages);
    }

    /**
     * Does one thing.
     *
     * @param gesture what, as {@code core::gesture::Gesture} is written
     * @param seen the look that it is meant for
     */
    synchronized void act(Object gesture, long seen) throws Refused, JSONException, InterruptedException {
        JSONObject gestures = (JSONObject) gesture;
        String kind = gestures.keys().next();
        Object what = gestures.get(kind);
        Eyes.Look meant = eyes.recall(seen);
        long begun = SystemClock.uptimeMillis();
        boolean last = !fingers.allowed();
        for (boolean again = false; !attempt(kind, what, meant, again, last); again = true) {
            if (last) {
                throw notTaken(begun);
            }
            // Nobody has received it. But by now something else may lie there, so everything is looked at anew.
            pulse.awaitNews(PAUSE_MILLIS);
            last = SystemClock.uptimeMillis() - begun > TRYING_MILLIS;
        }
    }

    /**
     * Makes sure that everything is as it was seen, and tries.
     *
     * @param again it was tried before, and things may have moved since
     * @param last it is not tried again, so an app may be told directly what a finger could not tell it
     * @return false if nothing has happened because no finger was let through
     */
    private boolean attempt(String kind, Object what, Eyes.Look meant, boolean again, boolean last)
            throws Refused, JSONException, InterruptedException {
        boolean anew = again;
        if (!kind.equals("open") && !kind.equals("press")) {
            // First of all, because everything that follows has to be true at the moment of the touch.
            long arrived = arrival.await();
            anew |= meant != null && meant.at < arrived;
        }
        if (glass.isTakenOver()) {
            throw new Refused(Refused.TAKEN_OVER, "somebody is using the phone");
        }
        Windows.Scene scene = windows.now();
        // Opening another app and going home touch nothing in the app that is in front. They are the ways out.
        boolean leaves = kind.equals("open") || (kind.equals("press") && what.equals("home"));
        if (!leaves) {
            for (String owner : scene.owners()) {
                keepOff(owner);
            }
            keepOff(scene.task); // A bank that shows a page of the browser is still a bank.
        }
        pulse.acting(scene);
        try {
            switch (kind) {
                case "open":
                    String owner = ((JSONObject) what).getString("package");
                    keepOff(owner);
                    boolean afresh = ((JSONObject) what).optBoolean("afresh");
                    if (afresh) {
                        pulse.awaitAnotherWindow();
                    }
                    apps.open(owner, afresh);
                    return true;
                case "press":
                    press((String) what, scene, meant);
                    return true;
                default:
                    return touch(kind, what, scene, same(scene, meant), anew, last);
            }
        } finally {
            pulse.acted();
        }
    }

    private void keepOff(String owner) throws Refused {
        if (outOfBounds.contains(owner)) {
            throw new Refused(Refused.OUT_OF_BOUNDS, owner);
        }
    }

    /** The look that a gesture is meant for, if the same windows are still there. */
    private static Eyes.Look same(Windows.Scene scene, Eyes.Look look) throws Refused {
        if (look == null || look.scene.generation != scene.generation) {
            throw Refused.changed();
        }
        return look;
    }

    /** What is there now. */
    private Eyes.Look fresh(Eyes.Look look) throws Refused {
        Eyes.Look fresh = eyes.look();
        same(fresh.scene, look);
        return fresh;
    }

    private void press(String key, Windows.Scene scene, Eyes.Look meant) throws Refused {
        boolean done;
        switch (key) {
            case "home":
                done = ui.performGlobalAction(AccessibilityService.GLOBAL_ACTION_HOME);
                break;
            case "recents":
                done = ui.performGlobalAction(AccessibilityService.GLOBAL_ACTION_RECENTS);
                break;
            case "notifications":
                done = ui.performGlobalAction(AccessibilityService.GLOBAL_ACTION_NOTIFICATIONS);
                break;
            case "quick_settings":
                done = ui.performGlobalAction(AccessibilityService.GLOBAL_ACTION_QUICK_SETTINGS);
                break;
            case "volume_up":
                done = fingers.key(KeyEvent.KEYCODE_VOLUME_UP);
                break;
            case "volume_down":
                done = fingers.key(KeyEvent.KEYCODE_VOLUME_DOWN);
                break;
            case "play_pause":
                done = fingers.key(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);
                break;
            // These mean something else on another screen.
            case "back":
                same(scene, meant);
                done = ui.performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK);
                break;
            case "enter":
                same(scene, meant);
                done = pen.enter();
                break;
            case "backspace":
                same(scene, meant);
                done = fingers.key(KeyEvent.KEYCODE_DEL);
                break;
            default:
                throw new Refused(Refused.OTHER, "unknown key " + key);
        }
        if (!done) {
            throw new Refused(Refused.OTHER, "the phone does not take the key");
        }
    }

    private boolean touch(
            String kind, Object what, Windows.Scene scene, Eyes.Look look, boolean anew, boolean last)
            throws Refused, JSONException {
        switch (kind) {
            case "tap":
            case "double_tap":
            case "hold":
                return press(kind, target((JSONObject) what, look, false, anew), scene, last);
            case "write": {
                JSONObject write = (JSONObject) what;
                Target target =
                        write.isNull("target") ? null : target(write.getJSONObject("target"), look, false, anew);
                AccessibilityNodeInfo field = target == null || target.thing == null ? null : target.thing.node;
                Point place = target == null ? null : target.place;
                if (place != null && scene.at(place.x, place.y) != target.window(scene)) {
                    place = null; // The keyboard lies over it, for example.
                }
                pen.write(field, place, write.getString("text"), write.getBoolean("replace"));
                return true;
            }
            case "scroll": {
                JSONObject scroll = (JSONObject) what;
                Target target =
                        scroll.isNull("target") ? null : target(scroll.getJSONObject("target"), look, true, anew);
                Eyes.Look now = target != null && target.thing != null ? target.look : anew ? fresh(look) : look;
                return scroll(target, scroll.getString("direction"), scene, now, last);
            }
            case "swipe": {
                JSONObject swipe = (JSONObject) what;
                Point from = point(swipe.getJSONObject("from"));
                Point to = point(swipe.getJSONObject("to"));
                sameWindow(from, scene, look);
                if (anew) {
                    sameThing(from, look);
                }
                return fingers.draw(new Point[] {from, to}, Math.min(10_000, swipe.getLong("millis")), Fingers.End.FLY);
            }
            default:
                throw new Refused(Refused.OTHER, "unknown gesture " + kind);
        }
    }

    /** Where a finger goes, and what it is meant to touch, if that is known. */
    private static final class Target {
        final Point place;
        final Eyes.Thing thing;
        /** The look in which the thing was found. */
        final Eyes.Look look;

        Target(Point place, Eyes.Thing thing, Eyes.Look look) {
            this.place = place;
            this.thing = thing;
            this.look = look;
        }

        Windows.Window window(Windows.Scene scene) {
            return thing == null ? scene.at(place.x, place.y) : scene.byId(thing.window);
        }
    }

    private static Point point(JSONObject point) throws JSONException {
        return new Point(point.getInt("x"), point.getInt("y"));
    }

    private Target target(JSONObject target, Eyes.Look look, boolean asList, boolean anew)
            throws Refused, JSONException {
        if (target.has("point")) {
            Point place = point(target.getJSONObject("point"));
            sameWindow(place, windows.now(), look);
            if (anew) {
                sameThing(place, look);
            }
            return new Target(place, null, look);
        }
        int index = target.getInt("node");
        if (index < 0 || index >= look.things.size()) {
            throw Refused.gone();
        }
        if (anew || pulse.changedSince(look.at)) {
            // Something has moved since. Look again, and find the same thing in its new place.
            Eyes.Look fresh = fresh(look);
            index = Same.find(look, index, fresh, asList);
            if (index < 0) {
                throw Refused.gone();
            }
            return new Target(Same.free(fresh, index), fresh.things.get(index), fresh);
        }
        return new Target(Same.free(look, index), look.things.get(index), look);
    }

    /** At this place there is still the window that was seen there. */
    private static void sameWindow(Point place, Windows.Scene now, Eyes.Look look) throws Refused {
        Windows.Window before = look.scene.at(place.x, place.y);
        Windows.Window after = now.at(place.x, place.y);
        if (before == null || after == null || before.id != after.id) {
            throw Refused.changed();
        }
    }

    /** At this place there is still the thing that was seen there, or still nothing. */
    private void sameThing(Point place, Eyes.Look look) throws Refused {
        Eyes.Look fresh = fresh(look);
        int before = look.at(place.x, place.y);
        int now = fresh.at(place.x, place.y);
        if (now != (before < 0 ? -1 : Same.find(look, before, fresh, false))) {
            throw Refused.changed();
        }
    }

    private Refused notTaken(long begun) {
        if (!fingers.allowed()) {
            return new Refused(Refused.OTHER, "the phone does not let us touch the screen");
        }
        return pulse.changedSince(begun)
                ? Refused.changed()
                : new Refused(Refused.OTHER, "what lies at this place takes no touches, and it did not go away");
    }

    private boolean press(String kind, Target target, Windows.Scene scene, boolean last) {
        // The place may be null: other things lie over the whole of it.
        Point place = target.place;
        boolean reachable =
                place != null && fingers.allowed() && scene.at(place.x, place.y) == target.window(scene);
        if (reachable) {
            boolean done =
                    kind.equals("tap")
                            ? fingers.tap(place)
                            : kind.equals("hold") ? fingers.hold(place) : fingers.doubleTap(place);
            if (done || !last) {
                return done;
            }
        }
        if (target.thing == null) {
            return false;
        }
        // The keyboard lies over it, for example. The app can be told directly.
        int action =
                kind.equals("hold")
                        ? AccessibilityNodeInfo.ACTION_LONG_CLICK
                        : AccessibilityNodeInfo.ACTION_CLICK;
        for (AccessibilityNodeInfo at = target.thing.node; at != null; at = at.getParent()) {
            if (kind.equals("hold") ? at.isLongClickable() : at.isClickable()) {
                boolean done = at.performAction(action);
                if (done && kind.equals("double_tap")) {
                    at.performAction(action);
                }
                return done;
            }
        }
        return false;
    }

    private boolean scroll(
            Target target, String direction, Windows.Scene scene, Eyes.Look look, boolean last) {
        Eyes.Thing list = target == null ? null : Same.listAround(look, target.thing);
        if (list == null) {
            list = Same.largestList(look, target == null || target.thing != null ? null : target.place, direction);
        }
        Rect area = new Rect(list == null ? scene.screen : list.bounds);
        for (Windows.Window window : scene.windows) {
            if (window.kind == Windows.Kind.KEYBOARD && Rect.intersects(area, window.bounds)) {
                area.bottom = Math.max(area.top + 1, window.bounds.top);
            }
        }
        // Not from the very edge, where a finger means "back" or "home".
        area.inset(area.width() / 8, area.height() / 8);
        boolean vertical = direction.equals("up") || direction.equals("down");
        boolean onwards = direction.equals("down") || direction.equals("right");
        Point near =
                vertical ? new Point(area.centerX(), area.bottom) : new Point(area.right, area.centerY());
        Point far = vertical ? new Point(area.centerX(), area.top) : new Point(area.left, area.centerY());
        Point from = onwards ? near : far;
        Point to = onwards ? far : near;
        Windows.Window touched = scene.at(from.x, from.y);
        boolean reachable =
                fingers.allowed()
                        && touched != null
                        && (list == null ? touched.kind == Windows.Kind.MAIN : touched.id == list.window);
        Fingers.End end = vertical ? Fingers.End.STAY : Fingers.End.REST;
        if (reachable) {
            boolean done = fingers.draw(new Point[] {from, to}, 220, end);
            if (done || !last) {
                return done;
            }
        }
        return list != null && scrollByAction(list.node, direction, onwards);
    }

    private static boolean scrollByAction(AccessibilityNodeInfo node, String direction, boolean onwards) {
        AccessibilityAction exact =
                direction.equals("up")
                        ? AccessibilityAction.ACTION_SCROLL_UP
                        : direction.equals("down")
                                ? AccessibilityAction.ACTION_SCROLL_DOWN
                                : direction.equals("left")
                                        ? AccessibilityAction.ACTION_SCROLL_LEFT
                                        : AccessibilityAction.ACTION_SCROLL_RIGHT;
        List<AccessibilityAction> can = node.getActionList();
        if (can.contains(exact)) {
            return node.performAction(exact.getId());
        }
        return node.performAction(
                onwards
                        ? AccessibilityNodeInfo.ACTION_SCROLL_FORWARD
                        : AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD);
    }

    Pen pen() {
        return pen;
    }

}
