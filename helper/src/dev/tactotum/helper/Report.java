package dev.tactotum.helper;

import android.os.IBinder;
import android.os.ParcelFileDescriptor;
import android.os.RemoteException;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.util.function.Consumer;

/** Reads what a service of the system reports about itself, as {@code dumpsys} does, but without starting a program. */
final class Report {
    private Report() {}

    /** Hands over each line of the report. Does nothing if there is none. */
    static void read(String service, Consumer<String> line, String... arguments) {
        try {
            IBinder binder =
                    (IBinder)
                            Hidden.call(
                                    Hidden.method(Hidden.type("android.os.ServiceManager"), "getService", String.class),
                                    null,
                                    service);
            ParcelFileDescriptor[] pipe = ParcelFileDescriptor.createPipe();
            try (BufferedReader report =
                    new BufferedReader(
                            new InputStreamReader(new ParcelFileDescriptor.AutoCloseInputStream(pipe[0])))) {
                binder.dumpAsync(pipe[1].getFileDescriptor(), arguments);
                pipe[1].close();
                for (String text = report.readLine(); text != null; text = report.readLine()) {
                    line.accept(text);
                }
            }
        } catch (IOException | RemoteException | RuntimeException e) {
            Log.warn("could not read the report of " + service, e);
        }
    }
}
