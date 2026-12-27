package dev.tactotum.helper;

import android.graphics.Rect;
import android.os.Build;
import android.os.SystemClock;
import android.text.InputType;
import android.view.accessibility.AccessibilityNodeInfo;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Future;

/** Reads what is on the screen. */
final class Eyes {
    /** More than this nobody can make sense of. */
    private static final int MOST_NODES = 1500;

    /** An app that hangs must not hold us up for longer. */
    private static final long PATIENCE_MILLIS = 6000;

    /** Gestures may refer to one of the last so many looks. */
    private static final int REMEMBERED = 12;

    /** One thing on the screen. */
    static final class Thing {
        final AccessibilityNodeInfo node;
        final int parent;
        final int window;
        final Rect bounds;
        final String text;
        final String description;
        final boolean secret;

        Thing(AccessibilityNodeInfo node, int parent, int window, Rect bounds, boolean secret) {
            this.node = node;
            this.parent = parent;
            this.window = window;
            this.bounds = bounds;
            this.secret = secret;
            CharSequence shown = node.getText();
            boolean empty = shown == null || secret || node.isShowingHintText();
            this.text = empty ? "" : shown.toString();
            this.description = describe(node);
        }

        private static String describe(AccessibilityNodeInfo node) {
            CharSequence description = node.getContentDescription();
            if (description == null && Build.VERSION.SDK_INT >= 28 && node.getText() == null) {
                description = node.getTooltipText();
            }
            return description == null ? "" : description.toString();
        }
    }

    /** What was seen at one moment. */
    static final class Look {
        final long number;
        final long at;
        final Windows.Scene scene;
        final List<Thing> things;
        /** The app forbids pictures of itself. */
        final boolean secret;
        /** Nothing can be seen in front yet. */
        final boolean blank;

        Look(
                long number,
                long at,
                Windows.Scene scene,
                List<Thing> things,
                boolean secret,
                boolean blank) {
            this.secret = secret;
            this.blank = blank;
            this.number = number;
            this.at = at;
            this.scene = scene;
            this.things = things;
        }

        /** The innermost thing at a place that does something when tapped, or the innermost at all, or -1. */
        int at(int x, int y) {
            Windows.Window touched = scene.at(x, y);
            int innermost = -1;
            int clickable = -1;
            for (int i = 0; touched != null && i < things.size(); i++) {
                Thing thing = things.get(i);
                if (thing.window == touched.id && thing.bounds.contains(x, y)) {
                    innermost = i; // What comes later lies further in or further in front.
                    if (isTappable(thing.node)) {
                        clickable = i;
                    }
                }
            }
            return clickable >= 0 ? clickable : innermost;
        }

        /** Whether one thing lies in the other, or is the same. */
        boolean isWithin(int inner, int outer) {
            for (int at = inner; at >= 0; at = things.get(at).parent) {
                if (at == outer) {
                    return true;
                }
            }
            return false;
        }
    }

    private final Automation automation;
    private final Windows windows;
    private final Secrecy secrecy = new Secrecy();
    private final Set<AccessibilityNodeInfo> secrets = new HashSet<>();
    private final Map<Long, Look> looks =
            new LinkedHashMap<Long, Look>() {
                @Override
                protected boolean removeEldestEntry(Map.Entry<Long, Look> eldest) {
                    return size() > REMEMBERED;
                }
            };
    private long number;
    private long generation;

    Eyes(Automation automation, Windows windows) {
        this.automation = automation;
        this.windows = windows;
    }

    static boolean isTappable(AccessibilityNodeInfo node) {
        return node.isClickable() || node.isCheckable() || node.isEditable();
    }

    /** What is on the screen now. If a window comes or goes while we read, we read again. */
    synchronized Look look() {
        long start = SystemClock.uptimeMillis();
        Windows.Scene scene = windows.now();
        for (int attempt = 0; ; attempt++) {
            if (scene.generation != generation) {
                generation = scene.generation;
                secrets.clear();
            }
            Future<Boolean> secret = secrecy.of(scene.generation);
            long at = SystemClock.uptimeMillis();
            List<Thing> things = new ArrayList<>();
            for (Windows.Window window : scene.windows) {
                if (window.kind == Windows.Kind.MAIN) {
                    read(window, scene.screen, things, start + PATIENCE_MILLIS);
                }
            }
            Windows.Scene after = windows.now();
            if (after.generation == scene.generation || attempt == 2) {
                Look look = new Look(
                                ++number,
                                at,
                                after,
                                things,
                                isTrue(secret),
                                things.isEmpty() && windows.isBlank(after));
                synchronized (looks) {
                    looks.put(look.number, look);
                }
                return look;
            }
            scene = after;
        }
    }

    private static boolean isTrue(Future<Boolean> answer) {
        try {
            return answer.get();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return false;
        } catch (ExecutionException e) {
            Log.warn("could not find out whether the app forbids pictures", e);
            return false;
        }
    }

    /** A former look, or {@code null} if it is too long ago. */
    Look recall(long number) {
        synchronized (looks) {
            return looks.get(number);
        }
    }

    private void read(Windows.Window window, Rect screen, List<Thing> things, long until) {
        AccessibilityNodeInfo root = automation.root(window.info);
        Rect visible = new Rect(window.bounds);
        if (root != null && visible.intersect(screen)) {
            read(root, -1, window.id, visible, things, until, 0);
        }
    }

    private void read(
            AccessibilityNodeInfo node,
            int parent,
            int window,
            Rect visible,
            List<Thing> things,
            long until,
            int depth) {
        if (things.size() >= MOST_NODES || depth > 100 || !node.isVisibleToUser()) {
            return;
        }
        Rect bounds = new Rect();
        node.getBoundsInScreen(bounds);
        boolean seen = bounds.intersect(visible);
        int self = parent;
        if (seen) {
            Thing thing = new Thing(node, parent, window, bounds, isSecret(node));
            if (saysSomething(thing)) {
                self = things.size();
                things.add(thing);
            }
        }
        Rect within = seen && node.isScrollable() ? bounds : visible;
        int children = node.getChildCount();
        for (int i = 0; i < children && SystemClock.uptimeMillis() < until; i++) {
            AccessibilityNodeInfo child = automation.child(node, i);
            if (child != null) { // It may have gone while we were reading.
                read(child, self, window, within, things, until, depth + 1);
            }
        }
    }

    /** Boxes without a name in which nothing can be done are left out; what lies in them moves up. */
    private static boolean saysSomething(Thing thing) {
        AccessibilityNodeInfo node = thing.node;
        return !thing.text.isEmpty()
                || !thing.description.isEmpty()
                || node.getHintText() != null
                || node.getViewIdResourceName() != null
                || isTappable(node)
                || node.isLongClickable()
                || node.isScrollable()
                || node.isFocused();
    }

    /** Once a secret, always a secret: a field that shows what was typed no longer calls itself a password. */
    private boolean isSecret(AccessibilityNodeInfo node) {
        boolean secret = node.isPassword() || (node.isEditable() && isPasswordInput(node));
        if (secret) {
            secrets.add(node);
        }
        return secret || (!secrets.isEmpty() && secrets.contains(node));
    }

    private static boolean isPasswordInput(AccessibilityNodeInfo node) {
        int kind = node.getInputType() & InputType.TYPE_MASK_CLASS;
        int variation = node.getInputType() & InputType.TYPE_MASK_VARIATION;
        if (kind == InputType.TYPE_CLASS_NUMBER) {
            return variation == InputType.TYPE_NUMBER_VARIATION_PASSWORD;
        }
        if (kind != InputType.TYPE_CLASS_TEXT) {
            return false;
        }
        if (variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD) {
            // Many apps use this only to switch off suggestions, so the name has to agree.
            String name = String.valueOf(node.getViewIdResourceName()).toLowerCase(Locale.ROOT);
            return name.contains("pass") || name.contains("pwd") || name.contains("pin");
        }
        return variation == InputType.TYPE_TEXT_VARIATION_PASSWORD
                || variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD;
    }
}
