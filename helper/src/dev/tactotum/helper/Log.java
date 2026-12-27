package dev.tactotum.helper;

import java.util.function.Consumer;

/**
 * Tells the laptop what happens here, over the connections that there are, and before there are any, through the output
 * of the process. Nothing goes into the log of the phone, where other programs could read it. Texts from the screen are
 * never logged, and nothing about codes.
 */
final class Log {
    private static volatile Consumer<String> listener;

    private Log() {}

    static void listen(Consumer<String> to) {
        listener = to;
    }

    private static void tell(String what) {
        Consumer<String> to = listener;
        if (to == null) {
            System.out.println(what);
        } else {
            to.accept(what);
        }
    }

    /** Something that may fail without harm. */
    interface Attempt {
        void run() throws Exception;
    }

    static void info(String what) {
        tell(what);
    }

    static void warn(String what, Throwable why) {
        StringBuilder where = new StringBuilder();
        StackTraceElement[] trace = why.getStackTrace();
        for (int i = 0; i < Math.min(8, trace.length); i++) {
            where.append(i == 0 ? " at " : " < ").append(trace[i].getClassName()).append('.');
            where.append(trace[i].getMethodName()).append(':').append(trace[i].getLineNumber());
        }
        tell(what + ": " + why + where);
    }

    /** Does something that is not needed everywhere, and tells if it did not work. */
    static boolean attempt(String what, Attempt attempt) {
        try {
            attempt.run();
            return true;
        } catch (Exception e) {
            warn("could not " + what, e);
            return false;
        }
    }
}
