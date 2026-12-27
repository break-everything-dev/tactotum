package dev.tactotum.helper;

import android.content.ComponentName;
import android.os.SystemClock;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityRecord;
import java.lang.reflect.Method;
import java.util.HashMap;
import java.util.Map;

/** Notices when something changes on the screen, and when it has stopped changing. */
final class Pulse {
    /** What counts as a change. Focus, clicks and announcements do not: what they lead to does. */
    private static final int CHANGES =
            AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED
                    | AccessibilityEvent.TYPE_WINDOWS_CHANGED
                    | AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED
                    | AccessibilityEvent.TYPE_VIEW_SCROLLED
                    | AccessibilityEvent.TYPE_VIEW_TEXT_CHANGED;

    /** Something that has changed this often, over at least this time, is a clock, a film or an advertisement. */
    private static final int TICKS = 8;

    private static final long TICKING_MILLIS = 800;

    private static final class Ticker {
        long since;
        int times;
    }

    /** Is never in front. */
    private static final ComponentName NO_PAGE = new ComponentName("", "");

    private final Windows windows;
    private final Method source =
            Hidden.method(AccessibilityRecord.class, "getSourceNodeId");
    private final Map<Long, Ticker> tickers = new HashMap<>();
    private long changed = SystemClock.uptimeMillis();
    private long acted;
    private ComponentName topWhenActed;
    private long generationWhenActed;

    Pulse(Windows windows) {
        this.windows = windows;
    }

    /** Android says that something has happened. */
    void hear(AccessibilityEvent event) {
        int type = event.getEventType();
        if ((type & CHANGES) == 0 || windows.isBystander(event.getPackageName())) {
            return;
        }
        long now = SystemClock.uptimeMillis();
        synchronized (this) {
            if (type == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED
                    || type == AccessibilityEvent.TYPE_WINDOWS_CHANGED) {
                tickers.clear();
            } else if (isTicking(event, now)) {
                return;
            }
            changed = now;
            notifyAll();
        }
    }

    private boolean isTicking(AccessibilityEvent event, long now) {
        long key = (Long) Hidden.call(source, event) * 31 + event.getWindowId();
        Ticker ticker = tickers.get(key);
        if (ticker == null) {
            ticker = new Ticker();
            ticker.since = now;
            tickers.put(key, ticker);
        }
        ticker.times++;
        return ticker.times > TICKS && now - ticker.since > TICKING_MILLIS;
    }

    /** We are about to do something. What follows from it is waited for. */
    void acting(Windows.Scene scene) {
        synchronized (this) {
            tickers.clear();
            topWhenActed = scene.top;
            generationWhenActed = scene.generation;
        }
    }

    /** The page that comes may be the same as the one that goes, but it has a window of its own. */
    synchronized void awaitAnotherWindow() {
        topWhenActed = NO_PAGE;
    }

    /** We have done something. */
    synchronized void acted() {
        acted = SystemClock.uptimeMillis();
        notifyAll();
    }

    /** Waits a moment, or until something changes. */
    synchronized void awaitNews(long millis) throws InterruptedException {
        long before = changed;
        long end = SystemClock.uptimeMillis() + millis;
        for (long now = SystemClock.uptimeMillis(); changed == before && now < end; now = SystemClock.uptimeMillis()) {
            wait(end - now);
        }
    }

    /** Waits until there has been no news for so long, counted from now, but not for ever. */
    synchronized void awaitSilence(long millis) throws InterruptedException {
        long begun = SystemClock.uptimeMillis();
        for (long now = begun; now < begun + 5 * millis; now = SystemClock.uptimeMillis()) {
            long rest = Math.max(begun, changed) + millis - now;
            if (rest <= 0) {
                return;
            }
            wait(rest);
        }
    }

    /** Something has changed after this time. */
    synchronized boolean changedSince(long time) {
        return changed >= time;
    }

    /**
     * Waits until nothing has changed for a while.
     *
     * @return whether it became quiet before the limit
     */
    boolean settle(long quiet, long limit) throws InterruptedException {
        long end = SystemClock.uptimeMillis() + limit;
        while (true) {
            synchronized (this) {
                while (true) {
                    long now = SystemClock.uptimeMillis();
                    long rest = Math.max(changed, acted) + quiet - now;
                    if (rest <= 0) {
                        break;
                    }
                    if (now >= end) {
                        return false;
                    }
                    wait(Math.min(rest, end - now));
                }
            }
            if (!isOpening()) {
                return true;
            }
            synchronized (this) {
                if (SystemClock.uptimeMillis() >= end) {
                    return false;
                }
                wait(50); // The window that we wait for announces itself; this is for those that do not.
            }
        }
    }

    /** An app has been put in front but does not show itself yet, which nothing tells us by itself. */
    private boolean isOpening() {
        ComponentName before;
        long generation;
        synchronized (this) {
            before = topWhenActed;
            generation = generationWhenActed;
        }
        Windows.Scene now = windows.now();
        if (windows.isBlank(now)) {
            return true;
        }
        if (before == null || before.equals(now.top)) {
            return false;
        }
        if (now.generation != generation) {
            synchronized (this) {
                topWhenActed = null; // It is there, and need not be asked for again.
            }
            return false;
        }
        return true;
    }
}
