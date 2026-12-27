package dev.tactotum.helper;

/**
 * Tells the laptop what happens here.
 *
 * <p>Goes to the output of the process, which the laptop reads, and not into the log of the phone, where other
 * programs could read it. Texts from the screen are never logged.
 */
final class Log {
    private Log() {}

    /** Something that may fail without harm. */
    interface Attempt {
        void run() throws Exception;
    }

    static void info(String what) {
        System.out.println(what);
    }

    static void warn(String what, Throwable why) {
        StringBuilder where = new StringBuilder();
        StackTraceElement[] trace = why.getStackTrace();
        for (int i = 0; i < Math.min(8, trace.length); i++) {
            where.append(i == 0 ? " at " : " < ").append(trace[i].getClassName()).append('.');
            where.append(trace[i].getMethodName()).append(':').append(trace[i].getLineNumber());
        }
        System.err.println(what + ": " + why + where);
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
