package dev.tactotum.helper;

import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;

/**
 * Knows whether an app forbids pictures of itself. Nothing that we are told about a window says so, only the report of
 * the window manager does. It is asked once for each set of windows, while the list is being read.
 */
final class Secrecy {
    private final ExecutorService reader = Executors.newSingleThreadExecutor();
    private long generation = -1;
    private Future<Boolean> answer;

    /** Begins to find out, if the windows have changed. */
    synchronized Future<Boolean> of(long generation) {
        if (answer == null || this.generation != generation) {
            this.generation = generation;
            answer = reader.submit(Secrecy::ask);
        }
        return answer;
    }

    private static boolean ask() {
        boolean[] secret = {false};
        Report.read("window", line -> {
            int flags = line.indexOf(" fl=");
            secret[0] |= flags >= 0 && line.substring(flags).matches(".*\\bSECURE\\b.*");
        }, "visible");
        return secret[0];
    }
}
