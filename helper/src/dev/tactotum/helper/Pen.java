package dev.tactotum.helper;

import android.graphics.Point;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.KeyEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction;

/** Writes into fields, in any script. */
final class Pen {
    /** How long a field may take to get the cursor after it was tapped. */
    private static final long PATIENCE_MILLIS = 3000;

    private final Automation automation;
    private final Fingers fingers;
    private final Clipboard clipboard = new Clipboard();

    Pen(Automation automation, Fingers fingers) {
        this.automation = automation;
        this.fingers = fingers;
    }

    /** The field that has the cursor, or {@code null}. */
    AccessibilityNodeInfo focused() {
        automation.forget();
        AccessibilityNodeInfo focused = automation.ui.findFocus(AccessibilityNodeInfo.FOCUS_INPUT);
        return focused != null && focused.isEditable() ? focused : null;
    }

    /**
     * Writes a text.
     *
     * @param field the field, or whatever has to be tapped to get to it, or {@code null} for the one with the cursor
     * @param place where to tap if it is not a field
     */
    void write(AccessibilityNodeInfo field, Point place, String text, boolean replace) throws Refused {
        AccessibilityNodeInfo target = field;
        if (target == null || !target.isEditable()) {
            target = place == null ? focused() : tapToFocus(place);
        }
        if (target == null) {
            throw new Refused(Refused.OTHER, "there is no field to write into");
        }
        if (!target.isFocused()) {
            target.performAction(AccessibilityNodeInfo.ACTION_FOCUS);
        }
        String before = contents(target);
        boolean secret = target.isPassword();
        String wanted = replace || before.isEmpty() ? text : before + text;
        // What was in a secret field cannot be read, so it cannot be added to in this way.
        boolean wholeIsKnown = replace || !secret;
        if (wholeIsKnown && setText(target, wanted) && arrived(target, before, wanted, secret)) {
            return;
        }
        if (!target.isFocused() && place != null) {
            AccessibilityNodeInfo focused = tapToFocus(place);
            target = focused == null ? target : focused;
        }
        if (paste(target, text, replace) && arrived(target, before, wanted, secret)) {
            return;
        }
        if (replace) {
            select(target, contents(target).length());
        }
        if (text.isEmpty() ? fingers.key(KeyEvent.KEYCODE_DEL) : fingers.type(text.toCharArray())) {
            return;
        }
        throw new Refused(Refused.OTHER, "the field does not take the text");
    }

    private AccessibilityNodeInfo tapToFocus(Point place) {
        fingers.tap(place);
        long end = SystemClock.uptimeMillis() + PATIENCE_MILLIS;
        while (SystemClock.uptimeMillis() < end) {
            AccessibilityNodeInfo focused = focused();
            if (focused != null) {
                return focused;
            }
            SystemClock.sleep(30); // Android does not tell reliably when the cursor arrives.
        }
        return null;
    }

    private static String contents(AccessibilityNodeInfo field) {
        CharSequence text = field.getText();
        return text == null || field.isShowingHintText() ? "" : text.toString();
    }

    private static boolean setText(AccessibilityNodeInfo field, String text) {
        Bundle arguments = new Bundle();
        arguments.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text);
        return field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, arguments);
    }

    private static void select(AccessibilityNodeInfo field, int length) {
        Bundle all = new Bundle();
        all.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, 0);
        all.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, length);
        field.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, all);
    }

    private boolean paste(AccessibilityNodeInfo field, String text, boolean replace) {
        if (text.isEmpty()) {
            return false;
        }
        if (replace) {
            select(field, contents(field).length());
        }
        try {
            return clipboard.with(text, () -> field.performAction(AccessibilityNodeInfo.ACTION_PASTE));
        } catch (RuntimeException e) {
            Log.warn("could not use the clipboard", e);
            return false;
        }
    }

    /** Some fields say yes and do nothing. Others put blanks or brackets into what they are given. */
    private static boolean arrived(AccessibilityNodeInfo field, String before, String wanted, boolean secret) {
        if (secret || !field.refresh()) {
            return true; // It cannot be seen, or the app has gone on, which it does when it is content.
        }
        String now = contents(field);
        return now.equals(wanted) || !now.equals(before) || before.equals(wanted);
    }

    /** What the lower right key of the keyboard does: go, search, send, next line. */
    boolean enter() {
        AccessibilityNodeInfo field = focused();
        if (Build.VERSION.SDK_INT >= 30
                && field != null
                && !field.isMultiLine()
                && field.getActionList().contains(AccessibilityAction.ACTION_IME_ENTER)
                && field.performAction(AccessibilityAction.ACTION_IME_ENTER.getId())) {
            return true;
        }
        return fingers.key(KeyEvent.KEYCODE_ENTER);
    }
}
