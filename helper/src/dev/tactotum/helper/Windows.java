package dev.tactotum.helper;

import android.content.ComponentName;
import android.graphics.Point;
import android.graphics.Rect;
import android.hardware.display.DisplayManager;
import android.os.SystemClock;
import android.view.Display;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityWindowInfo;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** Knows which windows can be seen, and counts how often others have come to the front. */
final class Windows {
    /** What a window is to us. */
    enum Kind {
        /** An app, a dialogue, the open shade of notices: what a person would look at. */
        MAIN,
        /** The keyboard. */
        KEYBOARD,
        /**
         * Lies over the rest without being meant: the status bar, a notice that slides in, the volume, a small film.
         * It is not part of what we tell, but a finger must not land on it by accident.
         */
        ASIDE
    }

    /** One window. */
    static final class Window {
        final AccessibilityWindowInfo info;
        final int id;
        final Rect bounds = new Rect();
        final String owner;
        final Kind kind;
        final boolean active;

        Window(AccessibilityWindowInfo info, String owner, Rect screen) {
            this.info = info;
            this.id = info.getId();
            this.owner = owner;
            this.active = info.isActive() || info.isFocused();
            info.getBoundsInScreen(bounds);
            this.kind = kind(screen);
        }

        private Kind kind(Rect screen) {
            switch (info.getType()) {
                case AccessibilityWindowInfo.TYPE_INPUT_METHOD:
                    return Kind.KEYBOARD;
                case AccessibilityWindowInfo.TYPE_APPLICATION:
                    return info.isInPictureInPictureMode() ? Kind.ASIDE : Kind.MAIN;
                case AccessibilityWindowInfo.TYPE_SYSTEM:
                    long part = 100L * bounds.width() * bounds.height();
                    long whole = Math.max(1, (long) screen.width() * screen.height());
                    return active || part / whole >= 40 ? Kind.MAIN : Kind.ASIDE;
                default:
                    return Kind.ASIDE;
            }
        }
    }

    /** All windows at one moment. */
    static final class Scene {
        final long generation;
        /** The front one first. */
        final List<Window> windows;
        final ComponentName top;
        /** The app that was opened to get to the page in front, or nothing. */
        final String task;
        final Rect screen;
        final int rotation;

        Scene(long generation, List<Window> windows, Automation.Front front, Rect screen, int rotation) {
            this.generation = generation;
            this.windows = windows;
            this.top = front.page;
            this.task = front.task;
            this.screen = screen;
            this.rotation = rotation;
        }

        /** The window that a finger would touch there. */
        Window at(int x, int y) {
            for (Window window : windows) {
                if (window.bounds.contains(x, y)) {
                    return window;
                }
            }
            return null;
        }

        Window byId(int id) {
            for (Window window : windows) {
                if (window.id == id) {
                    return window;
                }
            }
            return null;
        }

        /** The window that takes what is typed. */
        Window front() {
            Window first = null;
            for (Window window : windows) {
                if (window.kind == Kind.MAIN) {
                    if (window.active) {
                        return window;
                    }
                    first = first == null ? window : first;
                }
            }
            return first;
        }

        /** The app in front. */
        String app() {
            Window front = front();
            if (front != null && !front.owner.isEmpty()) {
                return front.owner;
            }
            return top == null ? "" : top.getPackageName();
        }

        /** Whose windows can be seen, the front one first. */
        List<String> owners() {
            List<String> owners = new ArrayList<>();
            for (Window window : windows) {
                if (window.kind == Kind.MAIN && !window.owner.isEmpty() && !owners.contains(window.owner)) {
                    owners.add(window.owner);
                }
            }
            // A dialogue of the system hides the app beneath from us, but not from the owner.
            if (top != null && !owners.contains(top.getPackageName())) {
                owners.add(top.getPackageName());
            }
            return owners;
        }

        boolean keyboard() {
            for (Window window : windows) {
                if (window.kind == Kind.KEYBOARD) {
                    return true;
                }
            }
            return false;
        }
    }

    private final Automation automation;
    private final Display display;
    private final Map<Integer, String> owners = new HashMap<>();
    private long generation = 1;
    private volatile long changedAt;
    private List<Integer> signature = new ArrayList<>();
    private volatile Set<String> bystanders = new HashSet<>();

    Windows(Automation automation) {
        this.automation = automation;
        this.display = Shell.get().getSystemService(DisplayManager.class).getDisplay(Display.DEFAULT_DISPLAY);
    }

    /** When another window came to the front last. */
    long changedAt() {
        return changedAt;
    }

    Display display() {
        return display;
    }

    Rect screen() {
        Point size = new Point();
        display.getRealSize(size);
        return new Rect(0, 0, size.x, size.y);
    }

    /** Asks Android which windows there are now. */
    synchronized Scene now() {
        automation.forget();
        Rect screen = screen();
        int rotation = display.getRotation();
        List<Window> windows = new ArrayList<>();
        List<Integer> shown = new ArrayList<>();
        shown.add(rotation);
        Map<Integer, String> known = new HashMap<>();
        Set<String> aside = new HashSet<>();
        Set<String> main = new HashSet<>();
        for (AccessibilityWindowInfo info : automation.windows()) {
            Window window = new Window(info, owner(info), screen);
            if (!window.owner.isEmpty()) {
                known.put(window.id, window.owner);
            }
            windows.add(window);
            if (window.kind == Kind.MAIN) {
                shown.add(window.id);
                main.add(window.owner);
            } else {
                aside.add(window.owner);
            }
        }
        owners.clear();
        owners.putAll(known);
        if (!shown.equals(signature)) {
            signature = shown;
            generation++;
            changedAt = SystemClock.uptimeMillis();
        }
        aside.removeAll(main);
        bystanders = aside;
        return new Scene(generation, windows, automation.front(), screen, rotation);
    }

    /**
     * There is nothing to be seen in front: a window has come but holds nothing yet, or the one before it is on its way
     * out. An app that paints itself has a window with something visible in it, even if that says nothing.
     */
    boolean isBlank(Scene scene) {
        Window front = scene.front();
        if (front == null || front.owner.isEmpty()) {
            return true;
        }
        AccessibilityNodeInfo root = automation.root(front.info);
        return root == null || !root.isVisibleToUser();
    }

    /** What moves in this app concerns nobody at the moment: it only has a bar or the keyboard on the screen. */
    boolean isBystander(CharSequence owner) {
        return owner != null && bystanders.contains(owner.toString());
    }

    /** A window does not say whose it is, but what lies in it does. */
    private String owner(AccessibilityWindowInfo info) {
        String known = owners.get(info.getId());
        if (known != null) {
            return known;
        }
        AccessibilityNodeInfo root = info.getRoot();
        CharSequence owner = root == null ? null : root.getPackageName();
        return owner == null ? "" : owner.toString();
    }
}
