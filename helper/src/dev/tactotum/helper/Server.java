package dev.tactotum.helper;

import android.net.Credentials;
import android.net.LocalServerSocket;
import android.net.LocalSocket;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONObject;

/** Waits for the laptop, and ends everything when it has gone for good. */
final class Server {
    /** A cable that wobbles comes back within this time. */
    private static final long GRACE_MILLIS = 20_000;

    private final String name;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final List<Client> clients = new ArrayList<>();
    private final Runnable leave = this::end;
    private final Body body;
    private LocalServerSocket door;

    Server(String name, String version) {
        this.name = name;
        this.body = new Body(version, this::spread);
    }

    void start() {
        try {
            door = new LocalServerSocket(name);
        } catch (IOException e) {
            throw new IllegalStateException("cannot listen", e);
        }
        main.postDelayed(leave, GRACE_MILLIS);
        Thread thread = new Thread(this::welcome, "door");
        thread.start();
        System.out.println("ready"); // For whoever has started us.
        Log.listen(line -> spread("{\"log\":" + JSONObject.quote(line) + "}"));
    }

    private void welcome() {
        while (true) {
            LocalSocket socket;
            try {
                socket = door.accept();
            } catch (IOException e) {
                return; // The door has been closed for good.
            }
            try {
                Credentials peer = socket.getPeerCredentials();
                // Apps on the phone can reach this socket too. ADB comes as shell, or as root on some phones.
                if (peer.getUid() != Process.SHELL_UID && peer.getUid() != Process.ROOT_UID) {
                    socket.close();
                    continue;
                }
                Client client = new Client(socket, body, this::left);
                synchronized (clients) {
                    clients.add(client);
                }
                main.removeCallbacks(leave);
                client.start();
            } catch (IOException e) {
                Log.warn("could not let somebody in", e);
            }
        }
    }

    private void left(Client client) {
        synchronized (clients) {
            clients.remove(client);
            if (clients.isEmpty()) {
                main.removeCallbacks(leave);
                main.postDelayed(leave, GRACE_MILLIS);
            }
        }
    }

    /** Tells everybody. */
    private void spread(String news) {
        List<Client> all;
        synchronized (clients) {
            all = new ArrayList<>(clients);
        }
        for (Client client : all) {
            client.tell(news);
        }
    }

    private void end() {
        synchronized (clients) {
            if (!clients.isEmpty()) {
                return; // Somebody has come back at the last moment.
            }
            try {
                door.close(); // Whoever comes now has to start another helper.
            } catch (IOException e) {
                Log.warn("could not close the door", e);
            }
        }
        body.close();
        Log.info("good-bye");
        System.exit(0);
    }

}
