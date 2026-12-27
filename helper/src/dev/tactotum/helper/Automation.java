package dev.tactotum.helper;

import android.accessibilityservice.AccessibilityServiceInfo;
import android.app.UiAutomation;
import android.content.ComponentName;
import android.os.Build;
import android.os.HandlerThread;
import android.os.Looper;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityWindowInfo;
import java.lang.reflect.Method;
import java.util.List;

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
        Hidden.call(
                Hidden.method(UiAutomation.class, "connect", int.class),
                ui,
                DONT_SUPPRESS_ACCESSIBILITY_SERVICES);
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
        if (Hidden.has(client, "clearCache", int.class)) {
            Method clear = Hidden.method(client, "clearCache", int.class);
            Method id = Hidden.method(UiAutomation.class, "getConnectionId");
            return () -> Hidden.call(clear, null, Hidden.call(id, ui));
        }
        Method instance = Hidden.method(client, "getInstance");
        Method clear = Hidden.method(client, "clearCache");
        return () -> Hidden.call(clear, Hidden.call(instance, null));
    }

    /** All windows that can be seen, the front one first. */
    List<AccessibilityWindowInfo> windows() {
        return ui.getWindows();
    }

    AccessibilityNodeInfo root(AccessibilityWindowInfo window) {
        return Build.VERSION.SDK_INT >= 33 ? window.getRoot(AHEAD) : window.getRoot();
    }

    AccessibilityNodeInfo child(AccessibilityNodeInfo node, int index) {
        return Build.VERSION.SDK_INT >= 33 ? node.getChild(index, AHEAD) : node.getChild(index);
    }

    /** The part of an app that is in front, or is about to be. */
    ComponentName topActivity() {
        try {
            Object task = Hidden.call(focusedTask, tasks);
            return task == null ? null : (ComponentName) Hidden.read(task, "topActivity");
        } catch (RuntimeException e) {
            Log.warn("could not ask for the app in front", e);
            return null;
        }
    }
}
