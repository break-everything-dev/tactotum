package dev.tactotum.helper;

import android.app.Application;
import android.app.Instrumentation;
import android.content.AttributionSource;
import android.content.Context;
import android.content.ContextWrapper;
import android.content.pm.ApplicationInfo;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import java.lang.reflect.Constructor;

/**
 * The context in which we ask Android for things: that of the package that belongs to the user {@code shell}.
 *
 * <p>We are not an app, so nobody has made a context for us. A thread object for the system's own context is made by
 * hand; the services then look at the name of the package, which has to belong to our user.
 *
 * <p>This file follows {@code Workarounds.java} and {@code FakeContext.java} of scrcpy 5.2
 * (https://github.com/Genymobile/scrcpy), copyright (C) 2018 Genymobile, copyright (C) 2018-2026 Romain Vimont,
 * licensed under the Apache License, version 2.0: see {@code crates/device/assets/scrcpy/LICENSE}. Changed for
 * Tactotum: both were put together and written anew around {@link Hidden}, what we do not need was left out, a step that
 * fails does not end the program, and {@link #manager} was added.
 */
final class Shell extends ContextWrapper {
    static final String PACKAGE = "com.android.shell";

    private static Shell instance;

    private Shell(Context system) {
        super(system);
    }

    /** The context. The main looper must have been prepared. */
    static synchronized Shell get() {
        if (instance == null) {
            instance = make();
        }
        return instance;
    }

    private static Shell make() {
        Class<?> type = Hidden.type("android.app.ActivityThread");
        Object thread = Hidden.make(Hidden.constructor(type));
        Hidden.write(null, type, "sCurrentActivityThread", thread);
        Hidden.write(thread, type, "mSystemThread", true);
        if (Build.VERSION.SDK_INT >= 31) {
            // Some makers' versions ask the thread for its configuration while they answer simple questions.
            Log.attempt("prepare a configuration", () -> {
                Constructor<?> controller =
                        Hidden.constructor(
                                Hidden.type("android.app.ConfigurationController"),
                                Hidden.type("android.app.ActivityThreadInternal"));
                Hidden.write(thread, type, "mConfigurationController", Hidden.make(controller, thread));
            });
        }
        Shell shell = new Shell((Context) Hidden.call(Hidden.method(type, "getSystemContext"), thread));
        Log.attempt("introduce ourselves as an app", () -> {
            Object bound = Hidden.make(Hidden.constructor(Hidden.type("android.app.ActivityThread$AppBindData")));
            ApplicationInfo info = new ApplicationInfo();
            info.packageName = PACKAGE;
            Hidden.write(bound, bound.getClass(), "appInfo", info);
            Hidden.write(thread, type, "mBoundApplication", bound);
            Application app = Instrumentation.newApplication(Application.class, shell);
            Hidden.write(thread, type, "mInitialApplication", app);
        });
        return shell;
    }

    /**
     * A manager that introduces itself as our package. Those from {@link #getSystemService} keep the context that they
     * were made with and would name the wrong one.
     */
    <T> T manager(Class<T> type) {
        Object manager;
        try {
            manager =
                    Hidden.make(
                            Hidden.constructor(type, Context.class, Handler.class),
                            this,
                            new Handler(Looper.getMainLooper()));
        } catch (Hidden.Missing e) {
            manager = Hidden.make(Hidden.constructor(type, Context.class), this); // Android 16
        }
        return type.cast(manager);
    }

    @Override
    public String getPackageName() {
        return PACKAGE;
    }

    @Override
    public String getOpPackageName() {
        return PACKAGE;
    }

    @Override
    public AttributionSource getAttributionSource() {
        return new AttributionSource.Builder(Process.myUid()).setPackageName(PACKAGE).build();
    }

    @Override
    public int getDeviceId() {
        return 0;
    }

    @Override
    public Context getApplicationContext() {
        return this;
    }
}
