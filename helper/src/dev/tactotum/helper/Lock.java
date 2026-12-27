package dev.tactotum.helper;

import android.graphics.Point;
import android.graphics.Rect;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.KeyEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import java.lang.reflect.Method;
import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Locale;

/** Wakes the phone, gets past the lock screen with a code that is tried once, and locks it again. */
final class Lock {
    /** How it went. The laptop knows these words. */
    static final String OPEN = "open";

    static final String WRONG_CODE = "wrong_code";
    static final String NO_CODE = "no_code";
    static final String OTHER_KIND = "other_kind";
    static final String WAIT_FIRST = "wait_first";
    static final String NOT_REACHED = "not_reached";

    static final String PIN = "pin";
    static final String PASSWORD = "password";
    static final String PATTERN = "pattern";

    private static final long PATIENCE_MILLIS = 8000;

    /** If the field is empty again and the phone has stayed locked for so long, the code was wrong. */
    private static final long VERDICT_MILLIS = 2000;

    private static final long ASK_AGAIN_MILLIS = 700;
    private static final long KEYS_MILLIS = 1500;
    private static final long TYPING_MILLIS = 4000;
    private static final long ARRIVAL_MILLIS = 400;

    private final State state;
    private final Eyes eyes;
    private final Fingers fingers;
    private final Object manager = Hidden.service("window", "android.view.IWindowManager");

    /** The kind that the phone wanted, if we got so far as to see it. */
    String wanted;

    Lock(State state, Eyes eyes, Fingers fingers) {
        this.state = state;
        this.eyes = eyes;
        this.fingers = fingers;
    }

    /** Where the code is entered. */
    private static final class Entry {
        String kind;
        AccessibilityNodeInfo node;
        Rect bounds;
        /** There is a key to confirm. */
        boolean enter;
        /** Everything that belongs there can be seen. */
        boolean complete;
    }

    /**
     * Wakes the phone and opens it.
     *
     * @param kind the kind of code that we have, or {@code null}
     * @param code the code, which is wiped here
     */
    String open(String kind, byte[] code) {
        try {
            wanted = null;
            if (!wake()) {
                return NOT_REACHED;
            }
            if (!state.isCovered()) {
                return OPEN;
            }
            Entry entry = awaitEntry();
            if (entry == null) {
                return state.isCovered() ? NOT_REACHED : OPEN;
            }
            wanted = entry.kind;
            Log.info("the lock screen wants a " + wanted + (entry.enter ? ", with" : ", without") + " a key to confirm");
            if (kind == null) {
                return NO_CODE;
            }
            // A PIN can be typed where a password is wanted: some phones ask for both in the same field.
            boolean fits = kind.equals(entry.kind) || (kind.equals(PIN) && entry.kind.equals(PASSWORD));
            if (!fits) {
                return OTHER_KIND;
            }
            if (!entry.node.isEnabled()) {
                return WAIT_FIRST;
            }
            return enter(entry, code);
        } finally {
            Arrays.fill(code, (byte) 0);
        }
    }

    private boolean wake() {
        if (!state.isAwake()) {
            fingers.key(KeyEvent.KEYCODE_WAKEUP);
        }
        return until(PATIENCE_MILLIS, state::isAwake);
    }

    /** Asks the lock screen to go, and waits until it has gone or shows where the code is entered. */
    private Entry awaitEntry() {
        Entry[] found = new Entry[1];
        long[] asked = {0};
        long[] seen = {0};
        until(PATIENCE_MILLIS, () -> {
            if (!state.isCovered()) {
                return true;
            }
            found[0] = look();
            long now = SystemClock.uptimeMillis();
            if (found[0] != null) {
                // The keys come a moment after the field, and whether there is one to confirm matters. Not every maker
                // calls them what we know.
                seen[0] = seen[0] == 0 ? now : seen[0];
                return found[0].complete || now - seen[0] > KEYS_MILLIS;
            }
            // While the phone is still waking up, it forgets what it was asked.
            if (now - asked[0] > ASK_AGAIN_MILLIS) {
                asked[0] = now;
                dismiss();
            }
            return false;
        });
        return found[0];
    }

    private void dismiss() {
        Method dismiss =
                Hidden.method(
                        manager.getClass(),
                        "dismissKeyguard",
                        Hidden.type("com.android.internal.policy.IKeyguardDismissCallback"),
                        CharSequence.class);
        Hidden.call(dismiss, manager, null, null);
    }

    /** Looks for the place where the code is entered. Makers change the looks of it, but hardly the names. */
    private Entry look() {
        Entry entry = new Entry();
        int digits = 0;
        for (Eyes.Thing thing : eyes.look().things) {
            AccessibilityNodeInfo node = thing.node;
            String name = String.valueOf(node.getViewIdResourceName()).toLowerCase(Locale.ROOT);
            String type = String.valueOf(node.getClassName()).toLowerCase(Locale.ROOT);
            if (name.contains("lockpattern") || type.contains("lockpattern") || name.endsWith("patternview")) {
                entry.kind = PATTERN;
                entry.node = node;
                entry.bounds = thing.bounds;
            } else if (entry.kind == null && (thing.secret || name.endsWith("pinentry"))) {
                entry.kind = name.contains("pin") ? PIN : PASSWORD;
                entry.node = node;
                entry.bounds = thing.bounds;
            }
            entry.enter |= name.endsWith("key_enter") && node.isEnabled();
            digits += thing.text.matches("[0-9]") || name.matches(".*key[0-9]$") ? 1 : 0;
        }
        if (PASSWORD.equals(entry.kind) && digits >= 10) {
            entry.kind = PIN;
        }
        entry.complete = !PIN.equals(entry.kind) || (digits >= 10 && entry.enter);
        return entry.kind == null ? null : entry;
    }

    private String enter(Entry entry, byte[] code) {
        if (entry.kind.equals(PATTERN)) {
            fingers.draw(dots(entry.bounds, code), 60L * code.length, Fingers.End.FLY);
            return verdict(null);
        }
        CharBuffer text = StandardCharsets.UTF_8.decode(ByteBuffer.wrap(code));
        char[] characters = new char[text.remaining()];
        text.get(characters);
        Arrays.fill(text.array(), '\0');
        try {
            // Some phones look at a PIN by themselves as soon as it is long enough. Then the key would press
            // something in the app behind, and typing again would be a second attempt.
            boolean byItself = entry.kind.equals(PIN) && !entry.enter;
            if (!write(entry.node, characters, byItself)) {
                Log.info("the field did not take what was typed");
                return state.isCovered() ? NOT_REACHED : OPEN;
            }
            if (byItself && until(VERDICT_MILLIS, () -> !state.isCovered() || length(entry.node) == 0)) {
                return verdict(entry.node);
            }
            if (state.isCovered()) {
                fingers.key(KeyEvent.KEYCODE_ENTER);
            }
            return verdict(entry.node);
        } finally {
            Arrays.fill(characters, '\0');
        }
    }

    /**
     * Types the code until all of it stands in the field. For a while after a wrong code the lock screen loses what is
     * typed. As long as nothing has been confirmed, trying again costs no attempt.
     *
     * @param once the phone looks at it by itself, so it is typed once and whatever has become of it is left to {@link
     *     #verdict}
     */
    private boolean write(AccessibilityNodeInfo field, char[] characters, boolean once) {
        return until(TYPING_MILLIS, () -> {
            boolean typed = fingers.type(characters) || fill(field, characters);
            if (once) {
                return typed;
            }
            if (typed && until(ARRIVAL_MILLIS, () -> length(field) == characters.length || !state.isCovered())) {
                return true;
            }
            for (int left = length(field); left > 0; left--) {
                fingers.key(KeyEvent.KEYCODE_DEL);
            }
            return false;
        });
    }

    /** Waits until the phone is open, or has made clear that it will not open. */
    private String verdict(AccessibilityNodeInfo field) {
        long begun = SystemClock.uptimeMillis();
        long[] emptySince = {0};
        until(PATIENCE_MILLIS, () -> {
            if (!state.isCovered()) {
                return true;
            }
            long now = SystemClock.uptimeMillis();
            boolean judged = field == null || length(field) == 0;
            emptySince[0] = judged ? (emptySince[0] == 0 ? now : emptySince[0]) : 0;
            return judged && now - emptySince[0] > VERDICT_MILLIS;
        });
        Log.info(
                "after " + (SystemClock.uptimeMillis() - begun) + " ms: awake " + state.isAwake()
                        + ", covered " + state.isCovered() + ", locked " + state.isLocked());
        if (!state.isCovered()) {
            return OPEN;
        }
        Log.info("it stays locked, and the field is empty: " + (field == null || length(field) == 0));
        // The code still stands there, so nobody has looked at it.
        return emptySince[0] == 0 ? NOT_REACHED : WRONG_CODE;
    }

    /** How many characters are in a field. What they are is not asked. */
    private static int length(AccessibilityNodeInfo field) {
        if (!field.refresh() || field.isShowingHintText()) {
            return 0;
        }
        return field.getText() == null ? 0 : field.getText().length();
    }

    private static boolean fill(AccessibilityNodeInfo field, char[] text) {
        Bundle arguments = new Bundle();
        arguments.putCharSequence(
                AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, CharBuffer.wrap(text).toString());
        return field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, arguments);
    }

    /** The middle of each dot, three in a row. */
    static Point[] dots(Rect grid, byte[] pattern) {
        Point[] places = new Point[pattern.length];
        for (int i = 0; i < pattern.length; i++) {
            int dot = pattern[i] - '1';
            places[i] =
                    new Point(
                            grid.left + grid.width() * (2 * (dot % 3) + 1) / 6,
                            grid.top + grid.height() * (2 * (dot / 3) + 1) / 6);
        }
        return places;
    }

    /** Turns the screen off and locks the phone, whatever its owner has set as the time until it locks by itself. */
    boolean close() {
        Log.attempt(
                "lock at once",
                () -> Hidden.call(Hidden.method(manager.getClass(), "lockNow", Bundle.class), manager, (Object) null));
        fingers.key(KeyEvent.KEYCODE_SLEEP);
        // The lock follows the dark a moment later.
        return until(PATIENCE_MILLIS, () -> !state.isAwake() && (state.isLocked() || !state.hasCode()));
    }

    private interface Condition {
        boolean holds();
    }

    /** Android has no way to tell us about these, so they are asked for, quickly at first. */
    private static boolean until(long limit, Condition condition) {
        long end = SystemClock.uptimeMillis() + limit;
        for (long pause = 10; !condition.holds(); pause = Math.min(80, pause * 2)) {
            if (SystemClock.uptimeMillis() > end) {
                return false;
            }
            SystemClock.sleep(pause);
        }
        return true;
    }
}
