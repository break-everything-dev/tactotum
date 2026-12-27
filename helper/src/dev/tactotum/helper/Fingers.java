package dev.tactotum.helper;

import android.graphics.Point;
import android.hardware.input.InputManager;
import android.os.SystemClock;
import android.view.InputDevice;
import android.view.InputEvent;
import android.view.KeyCharacterMap;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.ViewConfiguration;
import java.lang.reflect.Method;

/** Touches the screen and presses keys as a person would, from the point of view of the apps. */
final class Fingers {
    private static final int ASYNC = 0;
    private static final int WAIT_FOR_RESULT = 1;
    private static final int WAIT_FOR_FINISH = 2;

    /** How often a real glass tells where the finger is. */
    private static final long STEP_MILLIS = 8;

    /** Android takes two taps for one if they come quicker than this. */
    private static final long BETWEEN_TAPS_MILLIS = 60;

    /** Apps judge how quick a finger is by the last 100 milliseconds. A finger that has rested for longer stands still. */
    private static final long STILL_MILLIS = 110;

    /** How a line ends. */
    enum End {
        /** The finger leaves while it moves, and what it has moved flies on for a while. */
        FLY,
        /** The finger rests before it leaves. Pages come to rest where they belong. */
        REST,
        /**
         * The finger is taken away, as Android does it when something else needs it. A list stays exactly where it is,
         * on every version, whatever an app thinks of the speed of a finger.
         */
        STAY
    }

    private final InputManager manager;
    private final Method inject = Hidden.method(InputManager.class, "injectInputEvent", InputEvent.class, int.class);
    private final boolean allowed;

    Fingers() {
        manager = Shell.get().getSystemService(InputManager.class);
        allowed = mayInject();
    }

    /** Some makers let us touch only after another switch in the developer options has been turned on. */
    boolean allowed() {
        return allowed;
    }

    private boolean mayInject() {
        try {
            // A key that means nothing to anybody.
            return key(KeyEvent.KEYCODE_UNKNOWN, 0);
        } catch (SecurityException e) {
            return false;
        }
    }

    private boolean send(InputEvent event, int mode) {
        return (Boolean) Hidden.call(inject, manager, event, mode);
    }

    private boolean touch(int action, long down, long now, float x, float y, int mode) {
        MotionEvent.PointerProperties finger = new MotionEvent.PointerProperties();
        finger.id = 0;
        finger.toolType = MotionEvent.TOOL_TYPE_FINGER;
        MotionEvent.PointerCoords place = new MotionEvent.PointerCoords();
        place.x = x;
        place.y = y;
        place.pressure = action == MotionEvent.ACTION_UP ? 0 : 1;
        place.size = 0.1f;
        MotionEvent event =
                MotionEvent.obtain(
                        down,
                        now,
                        action,
                        1,
                        new MotionEvent.PointerProperties[] {finger},
                        new MotionEvent.PointerCoords[] {place},
                        0,
                        0,
                        1,
                        1,
                        0,
                        0,
                        InputDevice.SOURCE_TOUCHSCREEN,
                        0);
        try {
            return send(event, mode);
        } finally {
            event.recycle();
        }
    }

    /** Returns false if the finger could not be put down. Then nothing has happened. */
    boolean tap(Point at) {
        return press(at, 0);
    }

    boolean hold(Point at) {
        return press(at, ViewConfiguration.getLongPressTimeout() + 150);
    }

    boolean doubleTap(Point at) {
        if (!press(at, 0)) {
            return false;
        }
        SystemClock.sleep(BETWEEN_TAPS_MILLIS); // This is the gesture itself, not a wait for something.
        press(at, 0); // If it does not arrive any more, the first one has done something already.
        return true;
    }

    /** One that did not arrive is taken away again. Otherwise Android may take the next one for a second finger. */
    private boolean putDown(Point at, long down) {
        if (touch(MotionEvent.ACTION_DOWN, down, down, at.x, at.y, WAIT_FOR_FINISH)) {
            return true;
        }
        touch(MotionEvent.ACTION_CANCEL, down, SystemClock.uptimeMillis(), at.x, at.y, WAIT_FOR_RESULT);
        return false;
    }

    private boolean press(Point at, long millis) {
        long down = SystemClock.uptimeMillis();
        if (!putDown(at, down)) {
            return false;
        }
        if (millis > 0) {
            SystemClock.sleep(millis);
        }
        touch(MotionEvent.ACTION_UP, down, SystemClock.uptimeMillis(), at.x, at.y, WAIT_FOR_FINISH);
        return true;
    }

    /**
     * Draws a line through some places. The finger moves evenly.
     */
    boolean draw(Point[] places, long millis, End end) {
        long down = SystemClock.uptimeMillis();
        Point first = places[0];
        if (!putDown(first, down)) {
            return false;
        }
        int legs = Math.max(1, places.length - 1);
        // The time counts from here: the app may have taken a while to notice the finger.
        long start = SystemClock.uptimeMillis();
        float x = first.x;
        float y = first.y;
        for (long now = start; now < start + millis; now = SystemClock.uptimeMillis()) {
            float way = Math.min(1f, (float) (now - start) / millis) * legs;
            int leg = Math.min(legs - 1, (int) way);
            Point from = places[leg];
            Point to = places[Math.min(places.length - 1, leg + 1)];
            x = from.x + (to.x - from.x) * (way - leg);
            y = from.y + (to.y - from.y) * (way - leg);
            touch(MotionEvent.ACTION_MOVE, down, now, x, y, ASYNC);
            SystemClock.sleep(STEP_MILLIS);
        }
        Point last = places[places.length - 1];
        touch(MotionEvent.ACTION_MOVE, down, SystemClock.uptimeMillis(), last.x, last.y, WAIT_FOR_RESULT);
        if (end == End.REST) {
            SystemClock.sleep(STILL_MILLIS);
            touch(MotionEvent.ACTION_MOVE, down, SystemClock.uptimeMillis(), last.x, last.y, WAIT_FOR_RESULT);
        }
        int leaving = end == End.STAY ? MotionEvent.ACTION_CANCEL : MotionEvent.ACTION_UP;
        touch(leaving, down, SystemClock.uptimeMillis(), last.x, last.y, WAIT_FOR_FINISH);
        return true;
    }

    boolean key(int code) {
        return key(code, 0);
    }

    private boolean key(int code, int meta) {
        long now = SystemClock.uptimeMillis();
        return send(event(now, KeyEvent.ACTION_DOWN, code, meta), WAIT_FOR_FINISH)
                & send(event(now, KeyEvent.ACTION_UP, code, meta), WAIT_FOR_FINISH);
    }

    private static KeyEvent event(long now, int action, int code, int meta) {
        return new KeyEvent(
                now, now, action, code, 0, meta, KeyCharacterMap.VIRTUAL_KEYBOARD, 0, 0, InputDevice.SOURCE_KEYBOARD);
    }

    /** Types on a made-up keyboard. Returns false, and types nothing, if it does not have one of the characters. */
    boolean type(char[] text) {
        KeyEvent[] events = KeyCharacterMap.load(KeyCharacterMap.VIRTUAL_KEYBOARD).getEvents(text);
        if (events == null) {
            return false;
        }
        for (KeyEvent event : events) {
            if (!send(event, WAIT_FOR_FINISH)) {
                return false;
            }
        }
        return true;
    }
}
