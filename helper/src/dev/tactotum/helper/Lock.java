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
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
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

    /** The code was entered once and the phone has stayed locked, but nothing tells that it was refused. */
    static final String UNCLEAR = "unclear";

    static final String PIN = "pin";
    static final String PASSWORD = "password";
    static final String PATTERN = "pattern";

    private static final long PATIENCE_MILLIS = 8000;

    /** If the phone has stayed locked for so long after it has shown that it refuses the code, the code was wrong. */
    private static final long VERDICT_MILLIS = 2000;

    private static final long ASK_AGAIN_MILLIS = 700;
    private static final long KEYS_MILLIS = 1500;
    private static final long WIPED_MILLIS = 2500;
    private static final long TYPING_MILLIS = 4000;
    private static final long ARRIVAL_MILLIS = 400;

    /** After this time, a character that has not arrived is not still on its way. */
    private static final long SURELY_MILLIS = 1500;

    private final State state;
    private final Eyes eyes;
    private final Fingers fingers;
    private final Object manager = Hidden.service("window", "android.view.IWindowManager");

    /** When a pattern was refused last. */
    private long refusedAt;

    /** When we opened the phone, or 0 if it was open before or has been locked since. */
    private volatile long openedAt;

    /** What the lock screen said when it refused a pattern. It says so until the next one is drawn. */
    private List<String> complaint;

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
        /** The key to confirm, if there is one. */
        Point enter;
        /** Where the digits are, if there are any. */
        final Point[] keys = new Point[10];
        /** The keyboard is not heard, so everything is done with a finger. */
        boolean byFinger;
        /** Everything that belongs there can be seen. */
        boolean complete;
        /** What the lock screen says to people, for example of a wrong code. */
        final List<String> messages = new ArrayList<>();
    }

    /**
     * Wakes the phone and opens it.
     *
     * @param kind the kind of code that we have, or {@code null}
     * @param code the code, which is wiped here
     */
    String open(String kind, byte[] code) {
        boolean wasClosed = !state.isAwake() || state.isCovered();
        String result = tryToOpen(kind, code);
        // One that is slow may still open after we have given up waiting.
        if (wasClosed && (result.equals(OPEN) || result.equals(WRONG_CODE) || result.equals(UNCLEAR))) {
            openedAt = SystemClock.uptimeMillis();
        }
        return result;
    }

    /** The phone is open because of us, and nobody has touched it since. Otherwise it is in somebody's hands. */
    boolean liesOpen() {
        return openedAt > 0 && !state.isTouchedSince(openedAt) && !state.isCovered();
    }

    private String tryToOpen(String kind, byte[] code) {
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
            Log.info("the lock screen wants a " + wanted + (entry.enter != null ? ", with" : ", without") + " a key to confirm");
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
            if (name.contains("message")) {
                entry.messages.add(node.getText() + "/" + node.getContentDescription());
            }
            if (name.endsWith("key_enter") && node.isEnabled()) {
                entry.enter = new Point(thing.bounds.centerX(), thing.bounds.centerY());
            }
            String digit = name.matches(".*key[0-9]$") ? name.substring(name.length() - 1) : thing.text;
            if (digit.matches("[0-9]") && entry.keys[digit.charAt(0) - '0'] == null) {
                entry.keys[digit.charAt(0) - '0'] = new Point(thing.bounds.centerX(), thing.bounds.centerY());
                digits++;
            }
        }
        if (PASSWORD.equals(entry.kind) && digits >= 10) {
            entry.kind = PIN;
        }
        entry.complete = !PIN.equals(entry.kind) || (digits >= 10 && entry.enter != null);
        return entry.kind == null ? null : entry;
    }

    private String enter(Entry entry, byte[] code) {
        if (entry.kind.equals(PATTERN)) {
            // Android wipes a refused pattern two seconds later, and with it whatever is being drawn at that moment.
            SystemClock.sleep(Math.max(0, refusedAt + WIPED_MILLIS - SystemClock.uptimeMillis()));
            fingers.draw(dots(entry.bounds, code), 60L * code.length, Fingers.End.FLY);
            return verdict(entry);
        }
        CharBuffer text = StandardCharsets.UTF_8.decode(ByteBuffer.wrap(code));
        char[] characters = new char[text.remaining()];
        text.get(characters);
        Arrays.fill(text.array(), '\0');
        try {
            // Some phones look at a PIN by themselves as soon as it is long enough. Then the key would press
            // something in the app behind, and typing again would be a second attempt.
            boolean byItself = entry.kind.equals(PIN) && entry.enter == null;
            if (!write(entry, characters, byItself)) {
                Log.info("the field did not take what was typed");
                return state.isCovered() ? NOT_REACHED : OPEN;
            }
            if (byItself && until(VERDICT_MILLIS, () -> !state.isCovered() || length(entry.node) == 0)) {
                return verdict(entry);
            }
            if (state.isCovered()) {
                if (entry.byFinger && entry.enter != null) {
                    fingers.tap(entry.enter);
                } else {
                    fingers.key(KeyEvent.KEYCODE_ENTER);
                }
            }
            return verdict(entry);
        } finally {
            Arrays.fill(characters, '\0');
        }
    }

    /**
     * Writes the code until all of it stands in the field. After a wrong code, some lock screens lose what is typed. As
     * long as nothing has been confirmed, trying again costs no attempt.
     *
     * @param once the phone looks at it by itself. So as soon as one character has arrived, nothing is repeated, and
     *     whatever has become of it is left to {@link #verdict}
     */
    private boolean write(Entry entry, char[] characters, boolean once) {
        return until(TYPING_MILLIS, () -> {
            boolean begun = begin(entry, characters, once ? SURELY_MILLIS : ARRIVAL_MILLIS);
            if (once) {
                return begun;
            }
            if (!begun) {
                fill(entry.node, characters); // Not every script can be typed.
            }
            if (arrives(entry, characters.length, ARRIVAL_MILLIS)) {
                return true;
            }
            erase(entry.node);
            return false;
        });
    }

    /**
     * Writes the code by keyboard or, if the first character does not arrive that way, with a finger on the digits.
     * Returns whether anything has arrived.
     */
    private boolean begin(Entry entry, char[] characters, long patience) {
        char[] first = {characters[0]};
        char[] rest = Arrays.copyOfRange(characters, 1, characters.length);
        try {
            if (fingers.type(first) && arrives(entry, 1, patience)) {
                fingers.type(rest);
                return true;
            }
            if (tap(entry, first) && arrives(entry, 1, patience)) {
                Log.info("the lock screen does not hear the keyboard, so its keys are tapped");
                entry.byFinger = true;
                tap(entry, rest);
                return true;
            }
            return false;
        } finally {
            Arrays.fill(first, '\0');
            Arrays.fill(rest, '\0');
        }
    }

    private boolean arrives(Entry entry, int count, long patience) {
        return until(patience, () -> length(entry.node) == count || !state.isCovered());
    }

    /** Taps on the digits. Does nothing if one of them is nowhere to be seen. */
    private boolean tap(Entry entry, char[] digits) {
        for (char digit : digits) {
            if (digit < '0' || digit > '9' || entry.keys[digit - '0'] == null) {
                return false;
            }
        }
        for (char digit : digits) {
            fingers.tap(entry.keys[digit - '0']);
        }
        return true;
    }

    /** Waits until the phone is open, or has shown that it has refused the code. */
    private String verdict(Entry entry) {
        long begun = SystemClock.uptimeMillis();
        String[] proof = {null};
        long[] since = {0};
        until(PATIENCE_MILLIS, () -> {
            if (!state.isCovered()) {
                return true;
            }
            long now = SystemClock.uptimeMillis();
            if (proof[0] == null) {
                proof[0] = refusal(entry);
                since[0] = now;
            }
            // A lock screen that is about to open may look like that for a moment, too.
            return proof[0] != null && now - since[0] > VERDICT_MILLIS;
        });
        boolean open = !state.isCovered();
        Log.info("after " + (SystemClock.uptimeMillis() - begun) + " ms: "
                + (open ? "open" : proof[0] == null ? "still locked, and nothing tells why" : proof[0]));
        if (open) {
            return OPEN;
        }
        if (proof[0] != null) {
            return WRONG_CODE;
        }
        if (!entry.kind.equals(PATTERN) && length(entry.node) > 0) {
            erase(entry.node); // It was never confirmed, so nobody has looked at it.
            return NOT_REACHED;
        }
        return UNCLEAR;
    }

    /** What shows that the phone has looked at the code and refused it, or {@code null}. */
    private String refusal(Entry entry) {
        if (!entry.kind.equals(PATTERN)) {
            return entry.node.refresh() && length(entry.node) == 0 ? "the field was emptied" : null;
        }
        if (entry.messages.equals(complaint)) {
            return null; // It speaks of the last one. That this goes away says nothing about ours.
        }
        // Looked at afresh, because a message without words is not there until it has some.
        Entry now = look();
        if (now == null || now.messages.equals(entry.messages)) {
            return null;
        }
        complaint = now.messages;
        refusedAt = SystemClock.uptimeMillis();
        return "the lock screen says something else than before";
    }

    private void erase(AccessibilityNodeInfo field) {
        for (int left = length(field); left > 0; left--) {
            fingers.key(KeyEvent.KEYCODE_DEL);
        }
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
        openedAt = 0;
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
