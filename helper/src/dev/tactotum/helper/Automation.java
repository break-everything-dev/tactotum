package dev.tactotum.helper;

import android.accessibilityservice.AccessibilityServiceInfo;
import android.app.UiAutomation;
import android.content.ComponentName;
import android.content.Intent;
import android.os.Build;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.SystemClock;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityWindowInfo;
import java.lang.reflect.Method;
import java.util.List;
import java.util.function.Supplier;

/** The one connection to what Android tells assistive technology, open for as long as we live. */
final class Automation {
    /** Leave the screen reader and other helpers of the owner running. */
    private static final int DONT_SUPPRESS_ACCESSIBILITY_SERVICES = 1;

    /**
     * Fetch what lies in a node together with it, in the order in which we walk, and do not let our next question
     * interrupt that. Three times quicker than the usual way, which interrupts itself.
     */
    private static final int AHEAD =
            Build.VERSION.SDK_INT >= 33
                    ? AccessibilityNodeInfo.FLAG_PREFETCH_DESCENDANTS_DEPTH_FIRST
                            | AccessibilityNodeInfo.FLAG_PREFETCH_UNINTERRUPTIBLE
                    : 0;

    private static final long CONNECT_MILLIS = 20_000;

    final UiAutomation ui;
    private final Runnable forget;
    private final Object tasks;
    private final Method focusedTask;

    private Automation(UiAutomation ui) {
        this.ui = ui;
        this.forget = forgetting(ui);
        boolean separate = Build.VERSION.SDK_INT >= 29;
        this.tasks =
                separate
                        ? Hidden.service("activity_task", "android.app.IActivityTaskManager")
                        : Hidden.service("activity", "android.app.IActivityManager");
        this.focusedTask =
                Hidden.method(
                        tasks.getClass(),
                        Build.VERSION.SDK_INT >= 31 ? "getFocusedRootTaskInfo" : "getFocusedStackInfo");
    }

    static Automation open(UiAutomation.OnAccessibilityEventListener listener) {
        HandlerThread thread = new HandlerThread("events");
        thread.start();
        Object connection =
                Hidden.make(Hidden.constructor(Hidden.type("android.app.UiAutomationConnection")));
        UiAutomation ui =
                (UiAutomation)
                        Hidden.make(
                                Hidden.constructor(
                                        UiAutomation.class,
                                        Looper.class,
                                        Hidden.type("android.app.IUiAutomationConnection")),
                                thread.getLooper(),
                                connection);
        connect(ui);
        ui.setOnAccessibilityEventListener(listener);
        AccessibilityServiceInfo info = ui.getServiceInfo();
        info.flags |=
                AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS
                        | AccessibilityServiceInfo.FLAG_REPORT_VIEW_IDS;
        // Boxes that only serve the layout would double the list and say nothing.
        info.flags &= ~AccessibilityServiceInfo.FLAG_INCLUDE_NOT_IMPORTANT_VIEWS;
        ui.setServiceInfo(info);
        return new Automation(ui);
    }

    private static void connect(UiAutomation ui) {
        for (int attempt = 0; ; attempt++) {
            try {
                if (Hidden.has(UiAutomation.class, "connectWithTimeout", int.class, long.class)) {
                    Hidden.call(
                            Hidden.method(UiAutomation.class, "connectWithTimeout", int.class, long.class),
                            ui,
                            DONT_SUPPRESS_ACCESSIBILITY_SERVICES,
                            CONNECT_MILLIS);
                } else {
                    Hidden.call(
                            Hidden.method(UiAutomation.class, "connect", int.class),
                            ui,
                            DONT_SUPPRESS_ACCESSIBILITY_SERVICES);
                }
                return;
            } catch (RuntimeException e) {
                // There is only one place for us, and the helper before us may still be leaving.
                if (attempt == 10) {
                    throw new IllegalStateException(
                            "another program for testing or automation is running on the phone", e);
                }
                Log.warn("trying again to connect", e);
                SystemClock.sleep(200);
            }
        }
    }

    void close() {
        Log.attempt("close the connection", () -> Hidden.get(ui, "disconnect"));
    }

    /** Forgets everything that was fetched, so that the next question is answered by the app itself. */
    void forget() {
        forget.run();
    }

    private static Runnable forgetting(UiAutomation ui) {
        if (Build.VERSION.SDK_INT >= 34) {
            return ui::clearCache;
        }
        Class<?> client = Hidden.type("android.view.accessibility.AccessibilityInteractionClient");
        Method instance = Hidden.method(client, "getInstance");
        if (Hidden.has(client, "clearCache", int.class)) { // Android 13
            Method clear = Hidden.method(client, "clearCache", int.class);
            Method id = Hidden.method(UiAutomation.class, "getConnectionId");
            return () -> Hidden.call(clear, Hidden.call(instance, null), Hidden.call(id, ui));
        }
        Method clear = Hidden.method(client, "clearCache");
        return () -> Hidden.call(clear, Hidden.call(instance, null));
    }

    /** All windows that can be seen, the front one first. */
    List<AccessibilityWindowInfo> windows() {
        for (int attempt = 0; ; attempt++) {
            try {
                return ui.getWindows();
            } catch (NullPointerException e) {
                // Android's own cache stumbles if an event empties it at the moment when it is read.
                if (attempt == 3) {
                    throw e;
                }
                Log.warn("asking for the windows again", e);
                forget();
            }
        }
    }

    AccessibilityNodeInfo root(AccessibilityWindowInfo window) {
        return orGone(() -> Build.VERSION.SDK_INT >= 33 ? window.getRoot(AHEAD) : window.getRoot());
    }

    AccessibilityNodeInfo child(AccessibilityNodeInfo node, int index) {
        return orGone(() -> Build.VERSION.SDK_INT >= 33 ? node.getChild(index, AHEAD) : node.getChild(index));
    }

    /** Android stumbles over itself now and then if a thing vanishes while it is asked for. Then it is gone. */
    private static AccessibilityNodeInfo orGone(Supplier<AccessibilityNodeInfo> question) {
        try {
            return question.get();
        } catch (NullPointerException e) {
            return null;
        }
    }

    /** What is in front, or is about to be. */
    static final class Front {
        /** The page, or {@code null}. */
        final ComponentName page;
        /** The app that was opened to get there, or nothing. The page may belong to another one. */
        final String task;

        Front(ComponentName page, String task) {
            this.page = page;
            this.task = task;
        }
    }

    Front front() {
        ComponentName page = null;
        String task = "";
        try {
            Object info = Hidden.call(focusedTask, tasks);
            if (info != null) {
                page = (ComponentName) Hidden.read(info, "topActivity");
                task = Build.VERSION.SDK_INT >= 31 ? opened(info) : openedLast(info);
            }
        } catch (RuntimeException e) {
            Log.warn("could not ask for the app in front", e);
        }
        return new Front(page, task);
    }

    /** What a task was made for does not change, while its lowest page may have been closed long ago. */
    private static String opened(Object task) {
        Intent base = (Intent) Hidden.read(task, "baseIntent");
        ComponentName first = base == null ? null : base.getComponent();
        if (first == null) {
            first = (ComponentName) Hidden.read(task, "baseActivity");
        }
        return first == null ? "" : first.getPackageName();
    }

    /** Up to Android 11 we are told of a pile of tasks, the front one last, and get the names of their first pages. */
    private static String openedLast(Object pile) {
        String[] names = (String[]) Hidden.read(pile, "taskNames");
        ComponentName first =
                names == null || names.length == 0 || names[names.length - 1] == null
                        ? null
                        : ComponentName.unflattenFromString(names[names.length - 1]);
        return first == null ? "" : first.getPackageName();
    }
}
