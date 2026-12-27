package dev.tactotum.helper;

import android.os.Looper;
import java.io.File;

/**
 * The helper on the phone: tells what is on the screen, and does what it is told.
 *
 * <p>Runs as the user {@code shell} through {@code app_process}, for as long as somebody is connected:
 *
 * <pre>CLASSPATH=/data/local/tmp/tactotum-1a2b.jar app_process / dev.tactotum.helper.Main NAME VERSION</pre>
 */
public final class Main {
    private Main() {}

    /**
     * Starts the helper.
     *
     * @param arguments the name of the socket, and the version that we are to call ourselves
     */
    public static void main(String[] arguments) {
        Thread.setDefaultUncaughtExceptionHandler(
                (thread, error) -> {
                    Log.warn("stumbled in " + thread.getName(), error);
                    error.printStackTrace();
                    System.exit(1);
                });
        // Everything has been read into memory, so nothing is left behind even if we are killed.
        String file = System.getenv("CLASSPATH");
        if (file != null && !new File(file).delete()) {
            Log.info("could not remove " + file);
        }
        Looper.prepareMainLooper();
        Server server = new Server(arguments[0], arguments[1]);
        server.start();
        Looper.loop();
    }
}
