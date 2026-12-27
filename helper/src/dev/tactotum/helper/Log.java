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
        System.err.println(what + ": " + why);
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
