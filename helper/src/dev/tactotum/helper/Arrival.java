package dev.tactotum.helper;

import android.graphics.Rect;
import android.os.Build;
import android.os.SystemClock;
import android.view.accessibility.AccessibilityNodeInfo;
import java.lang.reflect.Method;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

/**
 * Knows when a page that has come stands where it belongs.
 *
 * <p>While it slides in, a finger lands where the page is at that moment, and so on something else than what we were
 * told
 * lies there. Up to Android 12 we are told of the places that things will have in the end, and from Android 13 on of
 * those on the way, and of the end a moment late.
 */
final class Arrival {
    /** Pages do not take longer. */
    private static final long LIMIT_MILLIS = 1000;

    /** Android tells of the end up to 35 ms late, and a slow phone a little later. */
    private static final long TOLD_MILLIS = 60;

    private static final long PAUSE_MILLIS = 40;

    /** Some phones say for ever that something moves. After so many times we do not ask any more. */
    private static final int DOUBTS = 3;

    private final Automation automation;
    private final Windows windows;
    private final Pulse pulse;
    private final Object manager = Hidden.service("window", "android.view.IWindowManager");
    private final Method standstill = standstill(manager.getClass());
    private final ExecutorService asking =
            Executors.newSingleThreadExecutor(task -> {
                Thread thread = new Thread(task, "standstill");
                thread.setDaemon(true);
                return thread;
            });
    private int doubts;

    /** The page that has arrived, and since when we know. */
    private long generation;

    private long since;

    Arrival(Automation automation, Windows windows, Pulse pulse) {
        this.automation = automation;
        this.windows = windows;
        this.pulse = pulse;
    }

    /** From Android 10 on, for its own tests: comes back when no window moves any more, or after five seconds. */
    private static Method standstill(Class<?> manager) {
        String name = "syncInputTransactions";
        if (Hidden.has(manager, name, boolean.class)) {
            return Hidden.method(manager, name, boolean.class);
        }
        return Hidden.has(manager, name) ? Hidden.method(manager, name) : null;
    }

    /** Waits until nothing has changed for a while and the page has arrived. Returns false if the limit came first. */
    boolean settle(long quiet, long limit) throws InterruptedException {
        long end = SystemClock.uptimeMillis() + limit;
        while (pulse.settle(quiet, Math.max(0, end - SystemClock.uptimeMillis()))) {
            if (hasArrived(windows.now())) {
                return true;
            }
            await();
        }
        return false;
    }

    private synchronized boolean hasArrived(Windows.Scene scene) {
        return scene.generation == generation;
    }

    /**
     * Waits until the page in front has arrived, once for every page.
     *
     * @return since when we know. What was seen before that may have been on its way.
     */
    synchronized long await() throws InterruptedException {
        for (Windows.Scene scene = windows.now(); !hasArrived(scene); scene = windows.now()) {
            long limit = windows.changedAt() + LIMIT_MILLIS;
            awaitStandstill(limit);
            if (Build.VERSION.SDK_INT >= 33) {
                pulse.awaitSilence(TOLD_MILLIS);
                while (sticksOut(windows.now()) && SystemClock.uptimeMillis() < limit) {
                    pulse.awaitNews(PAUSE_MILLIS);
                }
            }
            generation = scene.generation;
            since = SystemClock.uptimeMillis();
        }
        return since;
    }

    private void awaitStandstill(long limit) throws InterruptedException {
        if (standstill == null || doubts >= DOUBTS) {
            return;
        }
        // One that still waits was meant for the page before. The new question is answered after it.
        Object[] arguments = standstill.getParameterCount() == 0 ? new Object[0] : new Object[] {true};
        Future<?> answer = asking.submit(() -> Hidden.call(standstill, manager, arguments));
        try {
            answer.get(Math.max(PAUSE_MILLIS, limit - SystemClock.uptimeMillis()), TimeUnit.MILLISECONDS);
            doubts = 0;
        } catch (TimeoutException e) {
            doubts++;
            Log.info("the windows did not come to rest" + (doubts < DOUBTS ? "" : ", so we do not ask any more"));
        } catch (ExecutionException e) {
            doubts = DOUBTS;
            Log.warn("could not wait for the windows", e);
        }
    }

    /** The page in front reaches beyond the screen, so what we are told of it is from the way. */
    private boolean sticksOut(Windows.Scene scene) {
        Windows.Window front = scene.front();
        AccessibilityNodeInfo root = front == null ? null : automation.root(front.info);
        if (root == null) {
            return false;
        }
        Rect bounds = new Rect();
        root.getBoundsInScreen(bounds);
        return !scene.screen.contains(bounds);
    }
}
